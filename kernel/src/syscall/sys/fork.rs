//! fork(2), x86-64 syscall 57. Linux: https://man7.org/linux/man-pages/man2/fork.2.html
//! Stub: returns -ENOSYS. Its parity item is `fork` (ref/sysfuzz/gen/fork.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
