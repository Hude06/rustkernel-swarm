//! mq_unlink(2), x86-64 syscall 241. Linux: https://man7.org/linux/man-pages/man2/mq_unlink.2.html
//! Stub: returns -ENOSYS. Its parity item is `mq_unlink` (ref/sysfuzz/gen/mq_unlink.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
