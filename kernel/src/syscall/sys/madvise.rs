//! madvise(2), x86-64 syscall 28. Linux: https://man7.org/linux/man-pages/man2/madvise.2.html
//!
//! Order (mm/madvise.c): an unaligned start -> EINVAL; an advice outside the
//! supported set (NORMAL/SEQUENTIAL/RANDOM/WILLNEED/DONTNEED) -> EINVAL —
//! including MADV_REMOVE, which this kernel does not support; a range that is
//! not fully mapped -> ENOMEM. Otherwise the advice is accepted (no effect
//! yet) and the call returns 0.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::{EINVAL, ENOMEM};
use crate::syscall::Args;

const TASK_SIZE: usize = 0x0000_7fff_ffff_f000;

pub fn call(args: &Args) -> isize {
    let (start, len, advice) = (args.a0, args.a1, args.a2 as u32 as usize);
    if start & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    if !matches!(advice, 0..=4) {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }
    let Some(end) = start.checked_add(len) else { return -ENOMEM };
    if end > TASK_SIZE {
        return -ENOMEM;
    }
    let mapped = proc::with(|p| (start..end).step_by(FRAME_SIZE).all(|va| p.vm.find(va).is_some()));
    if !mapped {
        return -ENOMEM;
    }
    0
}