//! mq_open(2), x86-64 syscall 240. Linux: https://man7.org/linux/man-pages/man2/mq_open.2.html
//! Stub: returns -ENOSYS. Its parity item is `mq_open` (ref/sysfuzz/gen/mq_open.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
