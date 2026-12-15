//! sched_setscheduler(2), x86-64 syscall 144. Linux: https://man7.org/linux/man-pages/man2/sched_setscheduler.2.html
//!
//! SCHED_OTHER is accepted; the real-time policies need a priority in
//! 1..=99, so priority 0 is -EINVAL, as Linux reports. An unknown policy is
//! -EINVAL; a missing pid is -ESRCH.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    if let Err(e) = super::sched_common::check(args.a0 as i64) {
        return -e;
    }
    let policy = args.a1;
    let mut sp = [0u8; 4];
    if uaccess::copy_from_user(sp.as_mut_ptr(), args.a2 as usize, 4) != 0 {
        return -EFAULT;
    }
    let prio = i32::from_ne_bytes([sp[0], sp[1], sp[2], sp[3]]);
    match policy {
        0 => 0,
        1 | 2 => {
            if prio < 1 || prio > 99 {
                -EINVAL
            } else {
                0
            }
        }
        _ => -EINVAL,
    }
}
