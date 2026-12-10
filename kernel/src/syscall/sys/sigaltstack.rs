//! sigaltstack(2), x86-64 syscall 131. Linux: https://man7.org/linux/man-pages/man2/sigaltstack.2.html
//! Stub: returns -ENOSYS. Its parity item is `sigaltstack` (ref/sysfuzz/gen/sigaltstack.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
