//! rustkernel: a new kernel that runs unmodified x86-64 Linux programs.
//!
//! Read DESIGN.md before changing anything here. Today the kernel boots,
//! reports what the loader gave it and stops: running /init from the
//! initramfs is task `run-init`.

#![no_std]
#![no_main]

extern crate alloc;

mod boot;
mod fs;
mod mm;
mod serial;
mod syscall;

use core::arch::asm;
use core::panic::PanicInfo;

/// The line checks wait for: the kernel reached `kmain` with a usable console.
pub const BANNER: &str = "rustkernel: boot ok";

#[no_mangle]
pub extern "C" fn kmain(start_info: u64) -> ! {
    serial::init();
    println!("{BANNER}");
    match unsafe { boot::parse(start_info) } {
        Some(info) => {
            println!("rustkernel: cmdline \"{}\"", info.cmdline);
            let usable: u64 = info.memmap.iter().filter(|e| e.kind == 1).map(|e| e.size).sum();
            println!("rustkernel: {} memory map entries, {} MiB usable", info.memmap.len(), usable >> 20);
            match info.initrd {
                Some(i) => println!("rustkernel: initrd {} bytes", i.len()),
                None => println!("rustkernel: no initrd"),
            }
            mm::init(start_info, &info);
            let passed = mm::selftest();
            println!(
                "rustkernel: mm self-test {passed}/3 {}",
                if passed == 3 { "PASSED" } else { "FAILED" }
            );
            let fs_passed = fs::selftest(info.initrd);
            println!(
                "rustkernel: fs self-test {fs_passed}/6 {}",
                if fs_passed == 6 { "PASSED" } else { "FAILED" }
            );
        }
        None => println!("rustkernel: no PVH start_info"),
    }
    println!("rustkernel: {} syscalls known, 0 implemented", syscall::table::COUNT);
    println!("rustkernel: no init support yet, halting");
    halt()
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
