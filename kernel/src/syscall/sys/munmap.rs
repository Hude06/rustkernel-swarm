//! munmap(2), x86-64 syscall 11. Linux: https://man7.org/linux/man-pages/man2/munmap.2.html
//!
//! Removes the pages and VMA parts in `[addr, addr + len)`; holes are fine.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

const TASK_SIZE: usize = 0x0000_7fff_ffff_f000;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;
    if addr & (FRAME_SIZE - 1) != 0 || len == 0 {
        return -EINVAL;
    }
    let rlen = (len + FRAME_SIZE - 1) & !(FRAME_SIZE - 1);
    if addr > TASK_SIZE || rlen > TASK_SIZE - addr {
        return -EINVAL;
    }
    proc::with(|p| p.vm.unmap_range(addr, addr + rlen));
    0
}
