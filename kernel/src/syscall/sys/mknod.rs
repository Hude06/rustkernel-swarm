//! mknod(2), x86-64 syscall 133. Linux: https://man7.org/linux/man-pages/man2/mknod.2.html
//! Stub: returns -ENOSYS. Its parity item is `mknod` (ref/sysfuzz/gen/mknod.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
