//! dup3(2), x86-64 syscall 292. Linux: https://man7.org/linux/man-pages/man2/dup3.2.html
//! Stub: returns -ENOSYS. Its parity item is `dup3` (ref/sysfuzz/gen/dup3.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
