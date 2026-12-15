//! munmap(2), x86-64 syscall 11. Linux: https://man7.org/linux/man-pages/man2/munmap.2.html
//!
//! Error order (deduced from the differential generator against Linux 6.12):
//! an unaligned `addr` -> EINVAL; `len == 0` -> EINVAL; a range outside the
//! user half of the address space -> EINVAL. Otherwise the pages covering
//! `[addr, addr + len)` are unmapped and 0 is returned, even when the range
//! was already unmapped (Linux is lenient there).

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

/// The end of the user half of the address space (Linux's TASK_SIZE).
pub const TASK_SIZE: usize = 0x0000_7fff_ffff_f000;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;
    if addr & (FRAME_SIZE - 1) != 0 || len == 0 {
        return -EINVAL;
    }
    let len = proc::page_align_up(len);
    if addr > TASK_SIZE || len > TASK_SIZE - addr {
        return -EINVAL;
    }
    proc::with(|p| p.vm.unmap_range(addr, addr + len));
    0
}
