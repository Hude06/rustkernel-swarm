//! syslog(2), x86-64 syscall 103. Linux: https://man7.org/linux/man-pages/man2/syslog.2.html
//! Stub: returns -ENOSYS. Its parity item is `syslog` (ref/sysfuzz/gen/syslog.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
