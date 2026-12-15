//! remap_file_pages(2), x86-64 syscall 216.
//! https://man7.org/linux/man-pages/man2/remap_file_pages.2.html
//!
//! Reference behaviour (probed): every call is EINVAL — an anonymous mapping
//! cannot be remapped, and so does an unmapped address.

use crate::syscall::{errno::EINVAL, Args};

pub fn call(_args: &Args) -> isize {
    -EINVAL
}
