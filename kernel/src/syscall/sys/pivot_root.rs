//! pivot_root(2), x86-64 syscall 155. Linux: https://man7.org/linux/man-pages/man2/pivot_root.2.html
//! Stub: returns -ENOSYS. Its parity item is `pivot_root` (ref/sysfuzz/gen/pivot_root.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
