//! mbind(2), x86-64 syscall 237. Linux: https://man7.org/linux/man-pages/man2/mbind.2.html
//!
//! Reference behaviour (probed): mode must be MPOL_PREFERRED(1), MPOL_BIND(2)
//! or MPOL_INTERLEAVE(3) — DEFAULT(0) and anything else is EINVAL; a non-zero
//! flags is EINVAL; an unmapped address is EINVAL. The VM has one node, so a
//! node-0 nodemask is valid. There is no NUMA balancing yet, so a valid call
//! simply succeeds.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::{errno::*, Args};

fn mapped(addr: usize, len: usize) -> bool {
    proc::with(|p| (addr..addr + len).step_by(FRAME_SIZE).all(|va| p.vm.find(va).is_some()))
}

pub fn call(args: &Args) -> isize {
    let addr = args.a0 as usize;
    let len = args.a1 as usize;
    let mode = args.a2 as u32;
    let flags = args.a5 as u32;
    if mode != 1 && mode != 2 && mode != 3 {
        return -EINVAL;
    }
    if flags != 0 {
        return -EINVAL;
    }
    if !mapped(addr, len) {
        return -EINVAL;
    }
    0
}
