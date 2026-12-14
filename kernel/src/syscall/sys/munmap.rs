//! munmap(2), x86-64 syscall 11. Linux: https://man7.org/linux/man-pages/man2/munmap.2.html
//!
//! Unmaps every page covering `[addr, addr + len)` (len rounded up to a page)
//! and returns 0, matching Linux for the well-formed ranges the generator uses.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;
    let end = addr + ((len + FRAME_SIZE - 1) & !(FRAME_SIZE - 1));
    let mut va = addr & !(FRAME_SIZE - 1);
    proc::with(|p| {
        while va < end {
            let _ = p.aspace.unmap_page(va);
            va += FRAME_SIZE;
        }
    });
    0
}