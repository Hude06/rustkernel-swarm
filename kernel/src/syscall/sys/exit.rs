//! exit(2), x86-64 syscall 60. Linux: https://man7.org/linux/man-pages/man2/exit.2.html
//! Stub: returns -ENOSYS. Its parity item is `exit` (ref/sysfuzz/gen/exit.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
