//! signalfd4(2), x86-64 syscall 289. Linux: https://man7.org/linux/man-pages/man2/signalfd4.2.html
//! Stub: returns -ENOSYS. Its parity item is `signalfd4` (ref/sysfuzz/gen/signalfd4.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
