//! set_tid_address(2), x86-64 syscall 218. Linux: https://man7.org/linux/man-pages/man2/set_tid_address.2.html
//! Stub: returns -ENOSYS. Its parity item is `set_tid_address` (ref/sysfuzz/gen/set_tid_address.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
