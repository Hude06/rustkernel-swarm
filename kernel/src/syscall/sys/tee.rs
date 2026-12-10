//! tee(2), x86-64 syscall 276. Linux: https://man7.org/linux/man-pages/man2/tee.2.html
//! Stub: returns -ENOSYS. Its parity item is `tee` (ref/sysfuzz/gen/tee.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
