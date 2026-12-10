//! ioprio_set(2), x86-64 syscall 251. Linux: https://man7.org/linux/man-pages/man2/ioprio_set.2.html
//! Stub: returns -ENOSYS. Its parity item is `ioprio_set` (ref/sysfuzz/gen/ioprio_set.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
