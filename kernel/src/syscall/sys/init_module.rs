//! init_module(2), x86-64 syscall 175. Linux: https://man7.org/linux/man-pages/man2/init_module.2.html
//! Stub: returns -ENOSYS. Its parity item is `init_module` (ref/sysfuzz/gen/init_module.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
