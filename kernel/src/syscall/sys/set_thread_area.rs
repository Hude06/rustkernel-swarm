//! set_thread_area(2), x86-64 syscall 205. Linux: https://man7.org/linux/man-pages/man2/set_thread_area.2.html
//! Linux has no entry point for this number (not implemented there either).
//! Stub: returns -ENOSYS. Its parity item is `set_thread_area` (ref/sysfuzz/gen/set_thread_area.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
