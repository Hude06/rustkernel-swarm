//! chdir(2), x86-64 syscall 80. Linux: https://man7.org/linux/man-pages/man2/chdir.2.html
//! Stub: returns -ENOSYS. Its parity item is `chdir` (ref/sysfuzz/gen/chdir.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
