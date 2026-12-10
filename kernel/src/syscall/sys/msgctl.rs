//! msgctl(2), x86-64 syscall 71. Linux: https://man7.org/linux/man-pages/man2/msgctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `msgctl` (ref/sysfuzz/gen/msgctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
