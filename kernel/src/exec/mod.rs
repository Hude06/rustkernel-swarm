//! exec: the ELF64 loader and the initial user stack.
//!
//! `load` takes a static, non-PIE ELF64 executable (the bytes of a file from
//! the root file system) and maps it into a fresh user address space: every
//! `PT_LOAD` segment at its virtual address, permissions from `p_flags`, the
//! part past `p_filesz` (bss) zeroed. It then builds the initial stack Linux
//! builds -- `argc`, `argv`, `envp`, `auxv` -- 16-byte aligned, with
//! `AT_PAGESZ`, `AT_PHDR`, `AT_PHENT`, `AT_PHNUM`, `AT_ENTRY`, `AT_RANDOM`
//! (16 bytes) and `AT_NULL`. `unsafe` stays here and in `mm`; callers get a
//! safe `Loaded { entry, rsp }`.

<<<<<<< HEAD
extern crate alloc;

use alloc::vec::Vec;

use crate::mm::frame::FRAME_SIZE;
use crate::mm::vma::{VmaSpace, PROT_EXEC, PROT_READ, PROT_WRITE};
=======
use crate::mm::frame::{alloc_frame, dealloc_frame, FRAME_SIZE};
use crate::mm::pagetable::{AddressSpace, PageFlags};
use crate::mm::phys_to_virt;
>>>>>>> origin/main

// ELF64 header and program header fields we need.
const ELF_MAGIC: [u8; 4] = [0x7f, b'E', b'L', b'F'];
const ELFCLASS64: u8 = 2;
const ET_EXEC: u16 = 2;
const EM_X86_64: u16 = 0x3e;
const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_W: u32 = 2;

// Auxiliary vector types (Linux's enum).
const AT_NULL: u64 = 0;
const AT_PHDR: u64 = 3;
const AT_PHENT: u64 = 4;
const AT_PHNUM: u64 = 5;
const AT_PAGESZ: u64 = 6;
const AT_ENTRY: u64 = 9;
const AT_RANDOM: u64 = 25;
const AT_HWCAP: u64 = 16;
const AT_CLKTCK: u64 = 17;
const AT_UID: u64 = 11;
const AT_EUID: u64 = 12;
const AT_GID: u64 = 13;
const AT_EGID: u64 = 14;
const AT_SECURE: u64 = 23;
const AT_EXECFN: u64 = 31;
const AT_PLATFORM: u64 = 15;

/// Where the initial stack lives: high, far from the non-PIE load addresses
/// (0x40_0000) and from the mmap area below it.
pub const STACK_TOP: usize = 0x0000_7fff_f000_0000;
/// How far the stack may grow (Linux's default RLIMIT_STACK).
pub const STACK_SIZE: usize = 8 << 20;

/// Why `load` refused an executable.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoadError {
    /// Not an ELF64 big-endian-magic header.
    BadMagic,
    /// Not ELFCLASS64.
    BadClass,
    /// Not ET_EXEC (a static, non-PIE executable).
    NotExec,
    /// Not x86-64.
    BadMachine,
    /// The program header table is truncated or malformed.
    BadPhdr,
    /// A segment's address or size does not add up.
    BadSegment,
    /// The frame allocator ran out.
    OutOfMemory,
}

/// Where a loaded program starts running.
pub struct Loaded {
    /// The ELF entry point (RIP to jump to).
    pub entry: usize,
    /// The initial RSP: points at `argc`, 16-byte aligned.
    pub rsp: usize,
    /// The page-aligned end of the highest segment (where `brk` may start).
    pub image_end: usize,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}
fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// True when `data` starts like an ELF64 x86-64 executable we can load.
pub fn is_elf(data: &[u8]) -> bool {
    data.len() >= 4 && data[..4] == ELF_MAGIC
}

/// Load `data` (a static, non-PIE ELF64) into `vm` (a fresh space) and build
/// the initial stack: `argv`, `envp` and the auxiliary vector, as Linux's
/// `create_elf_tables` lays them out. Every segment and the stack become VMAs,
/// so `fork` can copy them and the stack grows on demand.
pub fn load(vm: &mut VmaSpace, data: &[u8], argv: &[&[u8]], envp: &[&[u8]], execfn: &[u8]) -> Result<Loaded, LoadError> {
    if data.len() < 64 || data[..4] != ELF_MAGIC {
        return Err(LoadError::BadMagic);
    }
    if data[4] != ELFCLASS64 {
        return Err(LoadError::BadClass);
    }
    if u16_at(data, 16).ok_or(LoadError::NotExec)? != ET_EXEC {
        return Err(LoadError::NotExec);
    }
    if u16_at(data, 18).ok_or(LoadError::BadMachine)? != EM_X86_64 {
        return Err(LoadError::BadMachine);
    }
    let e_phoff = u64_at(data, 32).ok_or(LoadError::BadPhdr)? as usize;
    let e_phentsize = u16_at(data, 54).ok_or(LoadError::BadPhdr)? as usize;
    let e_phnum = u16_at(data, 56).ok_or(LoadError::BadPhdr)? as usize;
    let entry = u64_at(data, 24).ok_or(LoadError::BadPhdr)? as usize;
    if e_phnum == 0 || e_phentsize < 56 || e_phoff.checked_add(e_phnum * e_phentsize).map_or(true, |e| e > data.len()) {
        return Err(LoadError::BadPhdr);
    }

    // Map every PT_LOAD segment.
    let mut phdr_va = 0usize;
    let mut image_end = 0usize;
    for i in 0..e_phnum {
        let ph = e_phoff + i * e_phentsize;
        let p_type = u32_at(data, ph).ok_or(LoadError::BadPhdr)?;
        if p_type != PT_LOAD {
            continue;
        }
        let p_flags = u32_at(data, ph + 4).ok_or(LoadError::BadPhdr)?;
        let p_offset = u64_at(data, ph + 8).ok_or(LoadError::BadPhdr)? as usize;
        let p_vaddr = u64_at(data, ph + 16).ok_or(LoadError::BadPhdr)? as usize;
        let p_filesz = u64_at(data, ph + 32).ok_or(LoadError::BadPhdr)? as usize;
        let p_memsz = u64_at(data, ph + 40).ok_or(LoadError::BadPhdr)? as usize;
        if p_offset.checked_add(p_filesz).map_or(true, |e| e > data.len()) || p_memsz < p_filesz {
            return Err(LoadError::BadSegment);
        }
        if p_vaddr < 0x20_0000 || p_vaddr.checked_add(p_memsz).map_or(true, |e| e > STACK_TOP - STACK_SIZE) {
            return Err(LoadError::BadSegment);
        }
        // The program headers sit in the segment that maps file offset e_phoff.
        if e_phoff >= p_offset && e_phoff < p_offset + p_filesz {
            phdr_va = p_vaddr + (e_phoff - p_offset);
        }
        let mut prot = 0;
        if p_flags & 4 != 0 {
            prot |= PROT_READ;
        }
        if p_flags & PF_W != 0 {
            prot |= PROT_WRITE;
        }
        if p_flags & PF_X != 0 {
            prot |= PROT_EXEC;
        }
        let start = p_vaddr & !(FRAME_SIZE - 1);
        let end = (p_vaddr + p_memsz + FRAME_SIZE - 1) & !(FRAME_SIZE - 1);
<<<<<<< HEAD
        image_end = image_end.max(end);
        // Data goes in through the direct map, so read-only text is fine; a
        // page shared with the previous segment keeps its frame and contents.
        vm.map_populated(start, end - start, prot).map_err(|_| LoadError::OutOfMemory)?;
        if !vm.write_bytes(p_vaddr, &data[p_offset..p_offset + p_filesz]) {
=======
        let mut va = start;
        while va < end {
            let frame = alloc_frame().ok_or(LoadError::OutOfMemory)?;
            // Zero the frame first: the part past p_filesz (bss) must be zero,
            // and a fresh frame is not guaranteed to be.
            unsafe { core::ptr::write_bytes(phys_to_virt(frame.addr()) as *mut u8, 0, FRAME_SIZE) };
            let copy_from = p_offset + va.wrapping_sub(p_vaddr);
            if va + FRAME_SIZE <= p_vaddr + p_filesz && copy_from + FRAME_SIZE <= data.len() {
                unsafe {
                    core::ptr::copy_nonoverlapping(data[copy_from..].as_ptr(), phys_to_virt(frame.addr()) as *mut u8, FRAME_SIZE);
                }
            } else {
                // Partial or bss page: copy what exists, leave the rest zero.
                let have = (p_vaddr + p_filesz).saturating_sub(va).min(FRAME_SIZE);
                if have > 0 && copy_from + have <= data.len() {
                    unsafe {
                        core::ptr::copy_nonoverlapping(data[copy_from..].as_ptr(), phys_to_virt(frame.addr()) as *mut u8, have);
                    }
                }
            }
            if aspace.map_page(va, frame, flags).is_err() {
                dealloc_frame(frame);
                return Err(LoadError::OutOfMemory);
            }
            va += FRAME_SIZE;
        }
    }

    // Build the initial stack. Layout, from RSP upward:
    //   argc | argv[0] | NULL | envp NULL | auxv pairs ... AT_NULL |
    //   (padding) | AT_RANDOM's 16 bytes | argv0's NUL-terminated string.
    // The fixed-size region (96 bytes) starts 16-byte aligned, so RSP itself
    // needs no padding below it.
    let argv0_bytes = argv0.as_bytes();
    let mut sp = STACK_TOP;
    sp -= 16; // AT_RANDOM bytes live here
    let random_at = sp;
    sp -= argv0_bytes.len() + 1;
    let argv0_at = sp;
    sp &= !15;
    sp -= 160; // auxv (8 pairs = 128) + envp NULL + argv NULL + argv[0] + argc
    let rsp = sp;
    let auxv_at = rsp + 32;

    // Map the stack pages.
    let start = rsp & !(FRAME_SIZE - 1);
    let end = (STACK_TOP + FRAME_SIZE - 1) & !(FRAME_SIZE - 1);
    let mut va = start;
    while va < end {
        let frame = alloc_frame().ok_or(LoadError::OutOfMemory)?;
        unsafe { core::ptr::write_bytes(phys_to_virt(frame.addr()) as *mut u8, 0, FRAME_SIZE) };
        if aspace.map_page(va, frame, PageFlags::READ_WRITE).is_err() {
            dealloc_frame(frame);
>>>>>>> origin/main
            return Err(LoadError::OutOfMemory);
        }
    }
    // The stack VMA: STACK_SIZE below STACK_TOP, filled on demand.
    vm.map_anonymous(STACK_TOP - STACK_SIZE, STACK_SIZE, PROT_READ | PROT_WRITE).map_err(|_| LoadError::OutOfMemory)?;

    // Strings at the top: execfn, envp, argv, then 16 random bytes and the
    // platform string, as Linux does (exact addresses never matter).
    let mut sp = STACK_TOP - 8;
    let mut push_str = |vm: &mut VmaSpace, s: &[u8]| -> Result<usize, LoadError> {
        sp -= s.len() + 1;
        let mut v = Vec::with_capacity(s.len() + 1);
        v.extend_from_slice(s);
        v.push(0);
        if !vm.write_bytes(sp, &v) {
            return Err(LoadError::OutOfMemory);
        }
        Ok(sp)
    };
    let execfn_at = push_str(vm, execfn)?;
    let mut env_at = Vec::with_capacity(envp.len());
    for e in envp.iter().rev() {
        env_at.push(push_str(vm, e)?);
    }
    env_at.reverse();
    let mut arg_at = Vec::with_capacity(argv.len());
    for a in argv.iter().rev() {
        arg_at.push(push_str(vm, a)?);
    }
    arg_at.reverse();
    let platform_at = push_str(vm, b"x86_64")?;
    sp &= !15;
    sp -= 16;
    let random_at = sp;
    let mut rnd = [0u8; 16];
    {
        let lo: u32;
        let hi: u32;
        // SAFETY: rdtsc only reads the time-stamp counter.
        unsafe { core::arch::asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack, preserves_flags)) };
        let mut r = (((hi as u64) << 32) | lo as u64) ^ 0x9e37_79b9_7f4a_7c15;
        for i in 0..2 {
            r = r.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            rnd[i * 8..i * 8 + 8].copy_from_slice(&r.to_le_bytes());
        }
    }
    if !vm.write_bytes(random_at, &rnd) {
        return Err(LoadError::OutOfMemory);
    }

    let auxv: [(u64, u64); 16] = [
        (AT_PHDR, phdr_va as u64),
        (AT_PHENT, e_phentsize as u64),
        (AT_PHNUM, e_phnum as u64),
        (AT_PAGESZ, FRAME_SIZE as u64),
        (AT_ENTRY, entry as u64),
        (AT_HWCAP, 0x178b_fbff),
        (AT_CLKTCK, 100),
        (AT_UID, 0),
        (AT_EUID, 0),
        (AT_GID, 0),
        (AT_EGID, 0),
        (AT_SECURE, 0),
        (AT_RANDOM, random_at as u64),
        (AT_EXECFN, execfn_at as u64),
        (AT_PLATFORM, platform_at as u64),
        (AT_NULL, 0),
    ];
    // argc, argv..., NULL, envp..., NULL, auxv pairs.
    let words = 1 + argv.len() + 1 + envp.len() + 1 + auxv.len() * 2;
    sp -= words * 8;
    sp &= !15;
    let rsp = sp;
    let mut tbl: Vec<u8> = Vec::with_capacity(words * 8);
    let mut put = |v: u64| tbl.extend_from_slice(&v.to_le_bytes());
    put(argv.len() as u64);
    for a in &arg_at {
        put(*a as u64);
    }
    put(0);
    for e in &env_at {
        put(*e as u64);
    }
    put(0);
    for (t, v) in auxv {
        put(t);
        put(v);
    }
    if !vm.write_bytes(rsp, &tbl) {
        return Err(LoadError::OutOfMemory);
    }
    Ok(Loaded { entry, rsp, image_end })
}

/// Boot-time proof that the loader works: load the real `/init` from the
/// initramfs into a fresh address space and check the mappings and the
/// initial stack. Prints one line per check and returns how many passed (3).
pub fn selftest(root: &crate::fs::Node) -> usize {
    use crate::println;
    let mut pass = 0;
    let Some(data) = crate::fs::read_path(root, "/init") else {
        println!("rustkernel: exec: no /init to load");
        return pass;
    };
    let mut aspace = match VmaSpace::new() {
        Ok(a) => a,
        Err(_) => {
            println!("rustkernel: exec: no address space for self-test");
            return pass;
        }
    };
    let loaded = match load(&mut aspace, data, &[b"/init"], &[], b"/init") {
        Ok(l) => l,
        Err(e) => {
            println!("rustkernel: exec: load failed: {e:?}");
            return pass;
        }
    };
    aspace.space().activate();
    // 1. the entry point and the stack are mapped.
    let mapped_ok = aspace.space().translate(loaded.entry).is_some() && aspace.space().translate(loaded.rsp).is_some();
    if mapped_ok {
        pass += 1;
    }
    println!("rustkernel: exec: entry and stack mapped {}", if mapped_ok { "ok" } else { "FAIL" });
    // 2. the initial stack: argc 1, argv[0] -> "/init", envp NULL.
    let argc = unsafe { core::ptr::read_volatile(loaded.rsp as *const u64) };
    let argv0 = unsafe { core::ptr::read_volatile((loaded.rsp + 8) as *const u64) };
    let envp_null = unsafe { core::ptr::read_volatile((loaded.rsp + 24) as *const u64) };
    let s = unsafe { core::slice::from_raw_parts(argv0 as *const u8, 6) };
    let stack_ok = argc == 1 && envp_null == 0 && s == b"/init\0";
    if stack_ok {
        pass += 1;
    }
    println!("rustkernel: exec: initial stack (argc/argv/envp) {}", if stack_ok { "ok" } else { "FAIL" });
    // 3. auxv: AT_PAGESZ 4096, AT_ENTRY, terminated by AT_NULL.
    let mut seen_pagesz = false;
    let mut seen_entry = false;
    {
        let mut a = loaded.rsp + 32; // after argc, argv[0], NULL, envp NULL
        for _ in 0..16 {
            let t = unsafe { core::ptr::read_volatile(a as *const u64) };
            let v = unsafe { core::ptr::read_volatile((a + 8) as *const u64) };
            match t {
                AT_NULL => break,
                AT_PAGESZ if v == FRAME_SIZE as u64 => seen_pagesz = true,
                AT_ENTRY if v == loaded.entry as u64 => seen_entry = true,
                _ => {}
            }
            a += 16;
        }
    }
    let auxv_ok = seen_pagesz && seen_entry;
    if auxv_ok {
        pass += 1;
    }
    println!("rustkernel: exec: auxv (PAGESZ/ENTRY/NULL) {}", if auxv_ok { "ok" } else { "FAIL" });
    crate::mm::pagetable::AddressSpace::kernel().activate();
    drop(aspace);
    pass
}