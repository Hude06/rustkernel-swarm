//! copy_file_range(2), x86-64 syscall 326. Linux: https://man7.org/linux/man-pages/man2/copy_file_range.2.html
//! Stub: returns -ENOSYS. Its parity item is `copy_file_range` (ref/sysfuzz/gen/copy_file_range.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
