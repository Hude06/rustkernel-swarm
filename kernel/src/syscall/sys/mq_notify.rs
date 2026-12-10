//! mq_notify(2), x86-64 syscall 244. Linux: https://man7.org/linux/man-pages/man2/mq_notify.2.html
//! Stub: returns -ENOSYS. Its parity item is `mq_notify` (ref/sysfuzz/gen/mq_notify.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
