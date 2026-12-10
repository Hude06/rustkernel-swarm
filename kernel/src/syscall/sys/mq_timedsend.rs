//! mq_timedsend(2), x86-64 syscall 242. Linux: https://man7.org/linux/man-pages/man2/mq_timedsend.2.html
//! Stub: returns -ENOSYS. Its parity item is `mq_timedsend` (ref/sysfuzz/gen/mq_timedsend.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
