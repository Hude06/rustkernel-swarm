//! newfstatat(2), x86-64 syscall 262. Linux: https://man7.org/linux/man-pages/man2/newfstatat.2.html
//! Stub: returns -ENOSYS. Its parity item is `newfstatat` (ref/sysfuzz/gen/newfstatat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
