//! renameat2(2), x86-64 syscall 316. Linux: https://man7.org/linux/man-pages/man2/renameat2.2.html
//! Stub: returns -ENOSYS. Its parity item is `renameat2` (ref/sysfuzz/gen/renameat2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
