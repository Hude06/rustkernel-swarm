//! ptrace(2), x86-64 syscall 101. Linux: https://man7.org/linux/man-pages/man2/ptrace.2.html
//! Stub: returns -ENOSYS. Its parity item is `ptrace` (ref/sysfuzz/gen/ptrace.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
