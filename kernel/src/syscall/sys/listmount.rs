//! listmount(2), x86-64 syscall 458. Linux: https://man7.org/linux/man-pages/man2/listmount.2.html
//! Stub: returns -ENOSYS. Its parity item is `listmount` (ref/sysfuzz/gen/listmount.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
