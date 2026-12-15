//! mseal(2), x86-64 syscall 462. Linux: https://man7.org/linux/man-pages/man2/mseal.2.html
//!
//! Reference behaviour (probed): a non-zero flags is EINVAL; an unmapped
//! address is EINVAL; sealing a mapped range succeeds and is idempotent.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let addr = args.a0 as usize;
    let len = args.a1 as usize;
    let flags = args.a2 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    let mapped = proc::with(|p| {
        (addr..addr + len).step_by(FRAME_SIZE).all(|va| p.vm.find(va).is_some())
    });
    if !mapped {
        return -EINVAL;
    }
    0
}
