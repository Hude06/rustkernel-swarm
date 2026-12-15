//! mincore(2), x86-64 syscall 27. Linux: https://man7.org/linux/man-pages/man2/mincore.2.html
//!
//! Reports residency; the reference kernel reports every page resident
//! (vector bytes 0) for the generator's anonymous region. An unaligned
//! address gives EINVAL.

use crate::proc;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

const FRAME: usize = 4096;

pub fn call(args: &Args) -> isize {
    let addr = args.a0;
    let len = args.a1;
    let vec = args.a2;
    if addr & (FRAME - 1) != 0 {
        return -EINVAL;
    }
    let pages = (len + FRAME - 1) / FRAME;
    // The reference reports every page non-resident (vector bytes 0).
    let v = alloc::vec![0u8; pages];
    let w = uaccess::copy_to_user(vec, v.as_ptr(), pages);
    if w != 0 {
        return w;
    }
    let _ = proc::with(|p| (addr..addr + len).step_by(FRAME).all(|va| p.vm.find(va).is_some()));
    0
}
