//! security(2), x86-64 syscall 185. Linux: https://man7.org/linux/man-pages/man2/security.2.html
//! Linux has no entry point for this number (not implemented there either).
//! Stub: returns -ENOSYS. Its parity item is `security` (ref/sysfuzz/gen/security.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
