//! process_madvise(2), x86-64 syscall 440. Linux: https://man7.org/linux/man-pages/man2/process_madvise.2.html
//! Stub: returns -ENOSYS. Its parity item is `process_madvise` (ref/sysfuzz/gen/process_madvise.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
