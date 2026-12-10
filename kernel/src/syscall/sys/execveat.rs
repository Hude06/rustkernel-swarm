//! execveat(2), x86-64 syscall 322. Linux: https://man7.org/linux/man-pages/man2/execveat.2.html
//! Stub: returns -ENOSYS. Its parity item is `execveat` (ref/sysfuzz/gen/execveat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
