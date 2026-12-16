//! Memory management: physical frame allocation, page tables / address
//! spaces, and the kernel heap.
//!
//! `init` builds the frame allocator from the loader's memory map and must run
//! before anything allocates. `selftest` exercises the whole subsystem and is
//! called from `kmain` so the serial console proves it works.

extern crate alloc;

pub mod frame;
mod heap;
pub mod pagetable;
pub mod vma;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use crate::boot::BootInfo;
use crate::mm::frame::Region;
use crate::mm::pagetable::{AddressSpace, PageFlags};

/// Base of the high-half direct map: virtual 0xffff8000_00000000 + phys maps
/// the first 4 GiB (set up in `crate::boot` as PML4[256]). The identity map
/// (PML4[0]) is shadowed by user mappings while a user CR3 is live, so every
/// dereference of a physical address must go through here instead.
pub const DIRECT_MAP_BASE: usize = 0xffff_8000_0000_0000;

/// Virtual address of physical address `p` in the direct map.
#[inline]
pub const fn phys_to_virt(p: usize) -> usize {
    DIRECT_MAP_BASE + p
}

/// Build the frame allocator from `info`, reserving the kernel image and the
/// loader structures `BootInfo` borrows. `start_info_paddr` is the PVH
/// start_info address `kmain` received.
pub fn init(start_info_paddr: u64, info: &BootInfo) {
    let mut regions = [Region(0, 0); frame::MAX_RESERVED];
    let n = frame::reserved_regions(info, start_info_paddr, &mut regions);
    unsafe {
        frame::frames().init(info, &regions[..n]);
    }
}

/// Exercise the frame allocator, the heap and a fresh user address space,
/// printing one line per check. Returns the number of checks that passed.
pub fn selftest() -> usize {
    let mut pass = 0;

    // --- frame allocator -------------------------------------------------
    let total = frame::frames().total_frames();
    let free0 = frame::frames().free_frames();
    crate::println!("rustkernel: mm: {} frames, {} free", total, free0);
    let frames_ok = match (frame::alloc_frame(), frame::alloc_frame()) {
        (Some(a), Some(b)) if a != b => {
            frame::dealloc_frame(a);
            frame::dealloc_frame(b);
            frame::frames().free_frames() == free0
        }
        (Some(a), None) => {
            frame::dealloc_frame(a);
            frame::frames().free_frames() == free0
        }
        _ => false,
    };
    if frames_ok {
        pass += 1;
    }
    crate::println!("rustkernel: mm: frame alloc/dealloc {}", if frames_ok { "ok" } else { "FAIL" });

    // --- kernel heap -----------------------------------------------------
    let heap_ok = core::hint::black_box({
        let mut n = Box::new(0u64);
        *n += 42;
        let mut v = Vec::new();
        v.extend_from_slice(&[1u32, 2, 3]);
        let mut m: BTreeMap<&str, i32> = BTreeMap::new();
        m.insert("a", 1);
        m.insert("b", 2);
        *n == 42 && v.len() == 3 && v[2] == 3 && m.get(&"b") == Some(&2)
    });
    if heap_ok {
        pass += 1;
    }
    crate::println!("rustkernel: mm: heap Box/Vec/BTreeMap {}", if heap_ok { "ok" } else { "FAIL" });

    // --- user address space ----------------------------------------------
    const MAGIC_VA: usize = 0x0040_0000; // 4 MiB: inside the identity map, past the kernel image
    let mut aspace_ok = false;
    if let Some(f) = frame::alloc_frame() {
        if let Ok(mut user) = AddressSpace::new_user() {
            if user.map_page(MAGIC_VA, f, PageFlags::READ_WRITE).is_ok() {
                let flags_ok = PageFlags::READ_WRITE.contains(PageFlags::WRITE)
                    && PageFlags::READ_WRITE.contains(PageFlags::USER)
                    && !PageFlags::READ_WRITE.contains(PageFlags::NO_EXECUTE);
                let fresh_pml4 = user.pml4() != AddressSpace::kernel().pml4();
                user.activate();
                crate::serial::write_byte(b'A');
                let bap = crate::BANNER.as_ptr() as u64;
                crate::serial::write_bytes(b"BAP=");
                for shift in (0..64).step_by(4).rev() {
                    crate::serial::write_byte(b"0123456789abcdef"[(((bap >> shift) & 0xf) as usize)]);
                }
                crate::serial::write_byte(b'\n');
                let dmv = crate::mm::phys_to_virt(bap as usize);
                let v_dm = unsafe { core::ptr::read_volatile(dmv as *const u8) };
                crate::serial::write_bytes(b"DM=");
                crate::serial::write_byte(b'0' + v_dm);
                crate::serial::write_byte(b'\n');
                // Walk the identity chain via the working direct map.
                let pml4a = user.pml4().addr();
                let p0 = unsafe { core::ptr::read_volatile(crate::mm::phys_to_virt(pml4a) as *const u64) };
                let d0 = unsafe { core::ptr::read_volatile(crate::mm::phys_to_virt((p0 & 0xffff_f000) as usize) as *const u64) };
                let pdd = unsafe { core::ptr::read_volatile(crate::mm::phys_to_virt((d0 & 0xffff_f000) as usize) as *const u64) };
                crate::serial::write_bytes(b"IDW=");
                for v in [p0, d0, pdd] {
                    for shift in (0..64).step_by(4).rev() {
                        crate::serial::write_byte(b"0123456789abcdef"[(((v >> shift) & 0xf) as usize)]);
                    }
                    crate::serial::write_byte(b' ');
                }
                crate::serial::write_byte(b'\n');
                let kernel_text = unsafe { core::ptr::read_volatile(bap as *const u8) };
                crate::serial::write_byte(b'B');
                let wrote = unsafe {
                    core::ptr::write_volatile(MAGIC_VA as *mut u32, 0xdead_beefu32);
                    core::ptr::read_volatile(MAGIC_VA as *const u32)
                };
                crate::serial::write_byte(b'C');
                let translated = user.translate(MAGIC_VA) == Some(f);
                crate::serial::write_byte(b'D');
                let unmapped_ok = user.unmap_page(MAGIC_VA).is_ok() && user.translate(MAGIC_VA).is_none();
                AddressSpace::kernel().activate();
                crate::serial::write_byte(b'E');
                aspace_ok = kernel_text == b'r'
                    && wrote == 0xdead_beef
                    && translated
                    && unmapped_ok
                    && flags_ok
                    && fresh_pml4;
            }
        }
        frame::dealloc_frame(f);
    }
    if aspace_ok {
        pass += 1;
    }
    crate::println!("rustkernel: mm: user address space map/read/unmap/isolate {}", if aspace_ok { "ok" } else { "FAIL" });

    // --- VMAs and demand paging (prints its own line) -------------------
    vma::selftest();

    pass
}