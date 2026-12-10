//! msgget(2), x86-64 syscall 68. Linux: https://man7.org/linux/man-pages/man2/msgget.2.html
//! Stub: returns -ENOSYS. Its parity item is `msgget` (ref/sysfuzz/gen/msgget.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
