//! rustkernel: a new kernel that runs unmodified x86-64 Linux programs.
//!
//! Read DESIGN.md before changing anything here. Today the kernel boots,
//! reports what the loader gave it and stops: running /init from the
//! initramfs is task `run-init`.

#![no_std]
#![no_main]

extern crate alloc;

mod arch;
mod aio;
mod boot;
mod exec;
mod fs;
mod ipc;
mod mm;
mod pci;
mod proc;
mod serial;
mod signal;
mod syscall;
mod task;
mod uaccess;
mod virtio;

use core::arch::asm;
use core::panic::PanicInfo;

/// The line checks wait for: the kernel reached `kmain` with a usable console.
pub const BANNER: &str = "rustkernel: boot ok";

#[no_mangle]
pub extern "C" fn kmain(start_info: u64) -> ! {
    serial::init();
    println!("{BANNER}");
    arch::init();
    arch::syscall::per_cpu_init();
    arch::timer::init();
    // The initramfs root, kept for running /init after the self-tests.
    let mut init_root: Option<fs::Root> = None;
    match unsafe { boot::parse(start_info) } {
        Some(info) => {
            println!("rustkernel: cmdline \"{}\"", info.cmdline);
            fault_on_request(info.cmdline);
            let usable: u64 = info.memmap.iter().filter(|e| e.kind == 1).map(|e| e.size).sum();
            println!("rustkernel: {} memory map entries, {} MiB usable", info.memmap.len(), usable >> 20);
            match info.initrd {
                Some(i) => println!("rustkernel: initrd {} bytes", i.len()),
                None => println!("rustkernel: no initrd"),
            }
            mm::init(start_info, &info);
            // The virtio-blk disk, if one is attached (milestone virtio-blk-ext2).
            if let Some(sectors) = virtio::init() {
                println!("rustkernel: virtio-blk disk, {} sectors", sectors);
            }
            // Bring up the APs once the PIT runs and the heap exists (the
            // TSC calibration counts PIT ticks; MADT parsing allocates).
            arch::smp::prepare(start_info);
            let t = arch::self_test();
            println!(
                "rustkernel: arch: GDT, TSS (tr {:#x}) and IDT loaded, cs {:#x}, int3 round trip {}: {}",
                t.tr,
                t.cs,
                t.breakpoints,
                if t.ok() { "ok" } else { "FAILED" }
            );
            let passed = mm::selftest();
            println!(
                "rustkernel: mm self-test {passed}/3 {}",
                if passed == 3 { "PASSED" } else { "FAILED" }
            );
            let uac = uaccess::selftest();
            println!(
                "rustkernel: uaccess self-test {uac}/4 {}",
                if uac == 4 { "PASSED" } else { "FAILED" }
            );
            let fs_passed = fs::selftest(info.initrd);
            println!(
                "rustkernel: fs self-test {fs_passed}/6 {}",
                if fs_passed == 6 { "PASSED" } else { "FAILED" }
            );
            let vfs_passed = fs::vfs::selftest();
            println!(
                "rustkernel: vfs self-test {vfs_passed}/8 {}",
                if vfs_passed == 8 { "PASSED" } else { "FAILED" }
            );
            if let Ok(Some(r)) = fs::unpack(info.initrd) {
                let exec_passed = exec::selftest(&r.node);
                println!(
                    "rustkernel: exec self-test {exec_passed}/3 {}",
                    if exec_passed == 3 { "PASSED" } else { "FAILED" }
                );
                init_root = Some(r);
            }
        }
        None => println!("rustkernel: no PVH start_info"),
    }
    println!("rustkernel: {} syscalls known, write/exit_group live", syscall::table::COUNT);
    // Run /init from the initramfs as pid 1. It never returns; the fallback
    // syscall self-test runs only when there is no /init to exec.
    if let Some(root) = init_root {
        // /init's files (VFS root, fds 0-2 on the console, cwd).
        let files = syscall::proc::init(&root.node);
        let data = fs::vfs::resolve(&files.root, "/init").map(|i| i.borrow().data.clone());
        drop(root);
        if let Some(data) = data {
            run_init(&data, files);
        }
    }
    // The syscall entry self-test drops to ring 3 and never returns.
    arch::syscall::selftest();
    halt()
}

/// Load `/init`'s bytes into a fresh user address space and run it as pid 1.
fn run_init(data: &[u8], files: syscall::proc::Proc) -> ! {
    let mut vm = match mm::vma::VmaSpace::new() {
        Ok(a) => a,
        Err(_) => halt(),
    };
    let loaded = match exec::load(&mut vm, data, None, &[b"/init"], &[b"HOME=/", b"TERM=linux"], b"/init") {
        Ok(l) => l,
        Err(e) => {
            println!("rustkernel: exec /init failed: {e:?}");
            halt()
        }
    };
    println!("rustkernel: running /init at {:x} rsp {:x}", loaded.entry, loaded.rsp);
    task::start_init(vm, &loaded, files)
}

/// `rk.fault=pf|ud|gp|df` on the command line raises that exception on purpose, to show the
/// exception handlers' report (vector, error code, RIP, CR2). Checks never pass it.
fn fault_on_request(cmdline: &str) {
    let Some(kind) = cmdline.split(' ').find_map(|w| w.strip_prefix("rk.fault=")) else { return };
    println!("rustkernel: raising {kind} on request (rk.fault)");
    // SAFETY: each arm faults on purpose; the handler reports and halts, so nothing after runs.
    unsafe {
        match kind {
            // Only the first 4 GiB are mapped (boot.rs), so this read page-faults.
            "pf" => _ = core::ptr::read_volatile(0x0000_4000_dead_b000 as *const u64),
            "ud" => asm!("ud2", options(nomem, nostack)),
            // A non-canonical address.
            "gp" => _ = core::ptr::read_volatile(0x8000_0000_0000_0000 as *const u64),
            // A frame pushed onto an unmapped stack faults while being delivered, so the CPU
            // raises #DF instead; IST 1's stack is mapped, so the handler can report.
            "df" => {
                let unmapped = 0x0000_dead_0000_0000u64;
                asm!("mov rsp, {unmapped}", "ud2", unmapped = in(reg) unmapped, options(nomem, nostack));
            }
            _ => println!("rustkernel: unknown rk.fault={kind}"),
        }
    }
}

/// Stop the machine. With QEMU's `isa-debug-exit` device QEMU exits; otherwise spin.
pub fn halt() -> ! {
    unsafe {
        serial::outb(0xf4, 0);
        loop {
            asm!("cli; hlt", options(nomem, nostack));
        }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("rustkernel: PANIC: {info}");
    halt()
}
