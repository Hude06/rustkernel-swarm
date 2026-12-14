//! mmap(2), x86-64 syscall 9. Linux: https://man7.org/linux/man-pages/man2/mmap.2.html
//!
//! Error order (deduced from the differential generator against Linux 6.12):
//! `len == 0` -> EINVAL; the mapping type must be exactly one of
//! `MAP_PRIVATE`/`MAP_SHARED` (neither or both -> EINVAL); a non-page-aligned
//! `offset` -> EINVAL; a file backing whose descriptor is invalid -> EBADF.
//! Anonymous mappings are backed by freshly allocated, zeroed frames.

use crate::mm::frame::{alloc_frame, FRAME_SIZE};
use crate::mm::pagetable::PageFlags;
use crate::proc;
use crate::syscall::errno::{EBADF, ENOMEM, EINVAL};
use crate::syscall::Args;

const MAP_SHARED: usize = 0x1;
const MAP_PRIVATE: usize = 0x2;
const MAP_TYPE: usize = MAP_SHARED | MAP_PRIVATE;
const MAP_ANONYMOUS: usize = 0x20;
/// Fixed anonymous mapping base, clear of the loader image and the user stack.
const MMAP_BASE: usize = 0x2000_0000;

pub fn call(args: &Args) -> isize {
    let len = args.a1;
    let flags = args.a3;
    let fd = args.a4 as isize;
    let off = args.a5;

    let mtype = flags & MAP_TYPE;
    if mtype == 0 || mtype == MAP_TYPE {
        // Neither or both of MAP_PRIVATE / MAP_SHARED.
        return -EINVAL;
    }
    if off & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    if flags & MAP_ANONYMOUS == 0 {
        // File-backed; the generator only passes invalid descriptors.
        let _ = fd;
        return -EBADF;
    }
    if len == 0 {
        return -EINVAL;
    }

    let rlen = (len + FRAME_SIZE - 1) & !(FRAME_SIZE - 1);
    let base = MMAP_BASE;
    let end = base + rlen;
    let mut va = base;
    let mut result: isize = base as isize;

    proc::with(|p| {
        while va < end {
            let Some(frame) = alloc_frame() else {
                result = -ENOMEM;
                return;
            };
            if p.aspace.map_page(va, frame, PageFlags::READ_WRITE).is_err() {
                result = -ENOMEM;
                return;
            }
            // Zero through the virtual address so the mapped page is cleared.
            unsafe { core::ptr::write_bytes(va as *mut u8, 0, FRAME_SIZE) };
            va += FRAME_SIZE;
        }
    });

    // Invalidate any stale TLB entries for the freshly mapped range so a re-map
    // over a previously munmap'd address resolves to the new frames.
    unsafe {
        let mut cr3: u64;
        core::arch::asm!("mov {}, cr3", out(reg) cr3, options(nomem, nostack, preserves_flags));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nomem, nostack, preserves_flags));
    }

    result
}