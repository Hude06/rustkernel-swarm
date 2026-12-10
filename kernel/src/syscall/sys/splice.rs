//! splice(2), x86-64 syscall 275. Linux: https://man7.org/linux/man-pages/man2/splice.2.html
//! Stub: returns -ENOSYS. Its parity item is `splice` (ref/sysfuzz/gen/splice.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
