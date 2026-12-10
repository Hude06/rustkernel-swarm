//! name_to_handle_at(2), x86-64 syscall 303. Linux: https://man7.org/linux/man-pages/man2/name_to_handle_at.2.html
//! Stub: returns -ENOSYS. Its parity item is `name_to_handle_at` (ref/sysfuzz/gen/name_to_handle_at.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
