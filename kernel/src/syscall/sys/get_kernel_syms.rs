//! get_kernel_syms(2), x86-64 syscall 177. Linux: https://man7.org/linux/man-pages/man2/get_kernel_syms.2.html
//! Linux has no entry point for this number (not implemented there either).
//! Stub: returns -ENOSYS. Its parity item is `get_kernel_syms` (ref/sysfuzz/gen/get_kernel_syms.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
