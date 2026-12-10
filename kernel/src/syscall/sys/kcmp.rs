//! kcmp(2), x86-64 syscall 312. Linux: https://man7.org/linux/man-pages/man2/kcmp.2.html
//! Stub: returns -ENOSYS. Its parity item is `kcmp` (ref/sysfuzz/gen/kcmp.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
