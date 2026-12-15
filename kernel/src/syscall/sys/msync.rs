//! msync(2), x86-64 syscall 77. Linux: https://man7.org/linux/man-pages/man2/msync.2.html
//!
//! ASYNC/SYNC/INVALIDATE alone succeed; any other combination or flag, and
//! an unaligned address, give EINVAL.

use crate::proc;
use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

const FRAME: usize = 4096;
const MS_ASYNC: u32 = 1;
const MS_SYNC: u32 = 2;
const MS_INVALIDATE: u32 = 4;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;
    let flags = args.a2 as u32;
    if addr & (FRAME - 1) != 0 {
        return -EINVAL;
    }
    if flags & !(MS_ASYNC | MS_SYNC | MS_INVALIDATE) != 0 || flags == MS_ASYNC | MS_SYNC | MS_INVALIDATE {
        return -EINVAL;
    }
    let _ = len;
    proc::with(|p| {
        let mapped = (addr..addr + len).step_by(FRAME).all(|va| p.vm.find(va).is_some());
        if mapped {
            0
        } else {
            -EINVAL
        }
    })
}
