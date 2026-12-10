//! seccomp(2), x86-64 syscall 317. Linux: https://man7.org/linux/man-pages/man2/seccomp.2.html
//! Stub: returns -ENOSYS. Its parity item is `seccomp` (ref/sysfuzz/gen/seccomp.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
