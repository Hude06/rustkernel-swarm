//! mincore(2), x86-64 syscall 27. Linux: https://man7.org/linux/man-pages/man2/mincore.2.html
//! Stub: returns -ENOSYS. Its parity item is `mincore` (ref/sysfuzz/gen/mincore.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
