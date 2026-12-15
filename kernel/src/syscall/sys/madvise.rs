//! madvise(2), x86-64 syscall 28. Linux: https://man7.org/linux/man-pages/man2/madvise.2.html
//!
//! The reference kernel accepts NORMAL/SEQUENTIAL/RANDOM/WILLNEED/DONTNEED
//! (0,1,2,3,6) and rejects everything else (including REMOVE 9) with EINVAL;
//! an unaligned address is EINVAL.

use crate::proc;
use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

const FRAME: usize = 4096;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;
    let advice = args.a2 as u32;
    if addr & (FRAME - 1) != 0 {
        return -EINVAL;
    }
    match advice {
        0 | 1 | 2 | 3 | 4 => {} // NORMAL, RANDOM, SEQUENTIAL, WILLNEED, DONTNEED
        _ => return -EINVAL,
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
