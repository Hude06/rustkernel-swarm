//! mmap(2), x86-64 syscall 9. Linux: https://man7.org/linux/man-pages/man2/mmap.2.html
//! Stub: returns -ENOSYS. Its parity item is `mmap` (ref/sysfuzz/gen/mmap.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
