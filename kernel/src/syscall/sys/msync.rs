//! msync(2), x86-64 syscall 277. Linux: https://man7.org/linux/man-pages/man2/msync.2.html
//!
//! Order (mm/msync.c): an unaligned start -> EINVAL; flags outside
//! MS_ASYNC/MS_SYNC/MS_INVALIDATE, or both MS_ASYNC and MS_SYNC set -> EINVAL;
//! a range that is not fully mapped -> ENOMEM. The mapping is already
//! coherent, so a valid call returns 0.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::{EINVAL, ENOMEM};
use crate::syscall::Args;

const MS_ASYNC: u32 = 1;
const MS_SYNC: u32 = 2;
const MS_INVALIDATE: u32 = 4;
const TASK_SIZE: usize = 0x0000_7fff_ffff_f000;

pub fn call(args: &Args) -> isize {
    let (start, len, flags) = (args.a0, args.a1, args.a2 as u32);
    if start & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    if flags & !(MS_ASYNC | MS_SYNC | MS_INVALIDATE) != 0 {
        return -EINVAL;
    }
    if flags & (MS_ASYNC | MS_SYNC) == MS_ASYNC | MS_SYNC {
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