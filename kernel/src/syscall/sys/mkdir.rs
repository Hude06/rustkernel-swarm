//! mkdir(2), x86-64 syscall 83. Linux: https://man7.org/linux/man-pages/man2/mkdir.2.html
//! Stub: returns -ENOSYS. Its parity item is `mkdir` (ref/sysfuzz/gen/mkdir.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
