//! delete_module(2), x86-64 syscall 176.
//! https://man7.org/linux/man-pages/man2/delete_module.2.html
//!
//! Reference behaviour (probed): every call is ENOENT — no module is ever
//! loaded, so no name (missing, empty or otherwise) exists.

use crate::syscall::{errno::ENOENT, Args};

pub fn call(_args: &Args) -> isize {
    -ENOENT
}
