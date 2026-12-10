//! signalfd(2), x86-64 syscall 282. Linux: https://man7.org/linux/man-pages/man2/signalfd.2.html
//! Stub: returns -ENOSYS. Its parity item is `signalfd` (ref/sysfuzz/gen/signalfd.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
