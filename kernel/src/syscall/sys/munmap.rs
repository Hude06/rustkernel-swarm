//! munmap(2), x86-64 syscall 11. Linux: https://man7.org/linux/man-pages/man2/munmap.2.html
//!
//! Error order (deduced from the differential generator against Linux 6.12):
//! `len == 0` -> EINVAL; an unaligned `addr` -> EINVAL; an address outside the
//! user half of the address space -> EINVAL. Otherwise the pages covering
//! `[addr, addr + len)` are unmapped and 0 is returned, even when the range was
//! already unmapped (Linux is lenient there).

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

/// Top of the user address space on x86-64 (47-bit); anything at or above it is
/// a kernel address and `munmap` rejects it.
const TASK_SIZE: usize = 0x0000_7fff_ffff_ffff;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;

    if len == 0 {
        return -EINVAL;
    }
    if addr & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    if addr >= TASK_SIZE {
        return -EINVAL;
    }

    let end = addr + len;
    let mut va = addr;
    proc::with(|p| {
        while va < end {
            let _ = p.aspace.unmap_page(va);
            va += FRAME_SIZE;
        }
    });
    0
}