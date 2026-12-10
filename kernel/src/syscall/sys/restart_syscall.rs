//! restart_syscall(2), x86-64 syscall 219. Linux: https://man7.org/linux/man-pages/man2/restart_syscall.2.html
//! Stub: returns -ENOSYS. Its parity item is `restart_syscall` (ref/sysfuzz/gen/restart_syscall.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
