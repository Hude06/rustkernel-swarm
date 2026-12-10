//! getdents64(2), x86-64 syscall 217. Linux: https://man7.org/linux/man-pages/man2/getdents64.2.html
//! Stub: returns -ENOSYS. Its parity item is `getdents64` (ref/sysfuzz/gen/getdents64.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
