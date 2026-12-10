//! vhangup(2), x86-64 syscall 153. Linux: https://man7.org/linux/man-pages/man2/vhangup.2.html
//! Stub: returns -ENOSYS. Its parity item is `vhangup` (ref/sysfuzz/gen/vhangup.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
