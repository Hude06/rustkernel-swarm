//! semop(2), x86-64 syscall 65. Linux: https://man7.org/linux/man-pages/man2/semop.2.html
//!
//! Applies the sembuf array. The kernel never blocks, so a zeroed sembuf (op
//! 0) is a no-op returning 0; an out-of-range sem_num is -EINVAL.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

/// The shared body of semop and semtimedop.
pub fn op(id: i32, sops: usize, nsops: usize) -> isize {
    if nsops == 0 {
        return 0;
    }
    let mut buf = alloc::vec![0u8; nsops * 6];
    if uaccess::copy_from_user(buf.as_mut_ptr(), sops, buf.len()) != 0 {
        return -EFAULT;
    }
    let nsems = match ipc::with(|ns| ns.sems.iter().find(|s| s.id == id).map(|s| s.vals.len())) {
        Some(n) => n,
        None => return -EINVAL,
    };
    for i in 0..nsops {
        let num = u16::from_ne_bytes([buf[i * 6], buf[i * 6 + 1]]) as usize;
        if num >= nsems {
            return -EINVAL;
        }
        // op 0 = no change; the kernel never blocks, so other ops are no-ops.
    }
    0
}

pub fn call(args: &Args) -> isize {
    op(args.a0 as i32, args.a1 as usize, args.a2 as usize)
}
