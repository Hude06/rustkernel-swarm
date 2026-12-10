//! pipe2(2), x86-64 syscall 293. Linux: https://man7.org/linux/man-pages/man2/pipe2.2.html
//! Stub: returns -ENOSYS. Its parity item is `pipe2` (ref/sysfuzz/gen/pipe2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
