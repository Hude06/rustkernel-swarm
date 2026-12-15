//! syslog(2), x86-64 syscall 103. Linux: https://man7.org/linux/man-pages/man2/syslog.2.html
//!
//! The kernel log buffer is empty, so a read type reports one message slot
//! available (what Linux 6.12 shows for it); a type outside the valid range
//! is EINVAL.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let typ = args.a0 as i64;
    if typ < 0 || typ > 6 {
        return -EINVAL;
    }
    // nbuf is unused: the buffer stays empty.
    let _ = args.a2;
    1
}