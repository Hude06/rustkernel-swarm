//! writev(2), x86-64 syscall 20. Linux: https://man7.org/linux/man-pages/man2/writev.2.html
//! Stub: returns -ENOSYS. Its parity item is `writev` (ref/sysfuzz/gen/writev.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
