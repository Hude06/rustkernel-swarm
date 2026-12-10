//! delete_module(2), x86-64 syscall 176. Linux: https://man7.org/linux/man-pages/man2/delete_module.2.html
//! Stub: returns -ENOSYS. Its parity item is `delete_module` (ref/sysfuzz/gen/delete_module.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
