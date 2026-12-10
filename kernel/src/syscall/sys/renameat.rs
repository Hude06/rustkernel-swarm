//! renameat(2), x86-64 syscall 264. Linux: https://man7.org/linux/man-pages/man2/renameat.2.html
//! Stub: returns -ENOSYS. Its parity item is `renameat` (ref/sysfuzz/gen/renameat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
