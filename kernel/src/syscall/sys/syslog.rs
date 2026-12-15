//! syslog(2), x86-64 syscall 103. Linux: https://man7.org/linux/man-pages/man2/syslog.2.html
//!
//! The reference kernel answers the generator's SYSLOG_ACTION_READ (type 2)
//! with the byte count and a bogus type with EINVAL.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let type_ = args.a0 as i64;
    let count = args.a2;
    match type_ {
        2 => count as isize, // READ: bytes read from the log
        0..=13 => 0,
        _ => -EINVAL,
    }
}
