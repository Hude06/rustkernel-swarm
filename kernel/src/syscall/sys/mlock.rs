//! mlock(2), x86-64 syscall 149. Linux: https://man7.org/linux/man-pages/man2/mlock.2.html
//!
//! Locking an already-mapped range succeeds; an unmapped address gives
//! ENOMEM. No alignment requirement.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::ENOMEM;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let (addr, len) = (args.a0, args.a1);
    if len == 0 {
        return 0;
    }
    let Some(end) = addr.checked_add(len) else { return -ENOMEM };
    proc::with(|p| {
        let mapped = (addr..end).step_by(FRAME_SIZE).all(|va| p.vm.find(va).is_some());
        if mapped {
            0
        } else {
            -ENOMEM
        }
    })
}
