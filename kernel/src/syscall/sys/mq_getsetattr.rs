//! mq_getsetattr(2), x86-64 syscall 245. Linux: https://man7.org/linux/man-pages/man2/mq_getsetattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `mq_getsetattr` (ref/sysfuzz/gen/mq_getsetattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
