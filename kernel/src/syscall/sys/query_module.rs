//! query_module(2), x86-64 syscall 178. Linux: https://man7.org/linux/man-pages/man2/query_module.2.html
//! Linux has no entry point for this number (not implemented there either).
//! Stub: returns -ENOSYS. Its parity item is `query_module` (ref/sysfuzz/gen/query_module.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
