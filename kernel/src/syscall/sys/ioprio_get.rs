//! ioprio_get(2), x86-64 syscall 252. Linux: https://man7.org/linux/man-pages/man2/ioprio_get.2.html
//! Stub: returns -ENOSYS. Its parity item is `ioprio_get` (ref/sysfuzz/gen/ioprio_get.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
