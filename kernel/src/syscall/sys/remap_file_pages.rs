//! remap_file_pages(2), x86-64 syscall 216. Linux: https://man7.org/linux/man-pages/man2/remap_file_pages.2.html
//! Stub: returns -ENOSYS. Its parity item is `remap_file_pages` (ref/sysfuzz/gen/remap_file_pages.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
