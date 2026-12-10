//! fsconfig(2), x86-64 syscall 431. Linux: https://man7.org/linux/man-pages/man2/fsconfig.2.html
//! Stub: returns -ENOSYS. Its parity item is `fsconfig` (ref/sysfuzz/gen/fsconfig.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
