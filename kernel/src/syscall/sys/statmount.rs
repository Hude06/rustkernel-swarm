//! statmount(2), x86-64 syscall 457. Linux: https://man7.org/linux/man-pages/man2/statmount.2.html
//! Stub: returns -ENOSYS. Its parity item is `statmount` (ref/sysfuzz/gen/statmount.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
