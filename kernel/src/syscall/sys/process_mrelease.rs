//! process_mrelease(2), x86-64 syscall 448. Linux: https://man7.org/linux/man-pages/man2/process_mrelease.2.html
//! Stub: returns -ENOSYS. Its parity item is `process_mrelease` (ref/sysfuzz/gen/process_mrelease.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
