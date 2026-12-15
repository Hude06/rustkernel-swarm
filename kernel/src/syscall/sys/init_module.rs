//! init_module(2), x86-64 syscall 175.
//! https://man7.org/linux/man-pages/man2/init_module.2.html
//!
//! Reference behaviour (probed): every call is ENOEXEC — there is no module
//! loader, so no image (null, empty or otherwise) is accepted.

use crate::syscall::{errno::ENOEXEC, Args};

pub fn call(_args: &Args) -> isize {
    -ENOEXEC
}
