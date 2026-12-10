//! swapon(2), x86-64 syscall 167. Linux: https://man7.org/linux/man-pages/man2/swapon.2.html
//! Stub: returns -ENOSYS. Its parity item is `swapon` (ref/sysfuzz/gen/swapon.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
