//! ioctl(2), x86-64 syscall 16. Linux: https://man7.org/linux/man-pages/man2/ioctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `ioctl` (ref/sysfuzz/gen/ioctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
