//! flock(2), x86-64 syscall 73. Linux: https://man7.org/linux/man-pages/man2/flock.2.html
//!
//! The lock belongs to the open file description, so two fds on the same
//! file lock independently (the reference allows both). Re-locking the same
//! description just replaces the lock.

use crate::syscall::{errno::*, proc, Args};

const LOCK_SH: u32 = 1;
const LOCK_EX: u32 = 2;
const LOCK_NB: u32 = 4;
const LOCK_UN: u32 = 8;
/// LOCK_NB | LOCK_NBLK | LOCK_UN | LOCK_SH | LOCK_EX | LOCK_RW.
const LOCK_VALID: u32 = LOCK_NB | 0x10 | LOCK_UN | LOCK_SH | LOCK_EX | 0x4000;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let op = args.a1 as u32;
    if op & !LOCK_VALID != 0 {
        return -EINVAL;
    }
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    proc::with(|p| {
        let of = p.fds.get_mut(u).unwrap();
        if op & LOCK_UN != 0 {
            of.flock = 0;
            return 0;
        }
        of.flock = if op & LOCK_EX != 0 { LOCK_EX } else { LOCK_SH };
        0
    })
}
