//! mlockall(2), x86-64 syscall 151. Linux: https://man7.org/linux/man-pages/man2/mlockall.2.html
//! Stub: returns -ENOSYS. Its parity item is `mlockall` (ref/sysfuzz/gen/mlockall.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
