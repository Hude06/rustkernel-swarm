//! pipe(2), x86-64 syscall 22. Linux: https://man7.org/linux/man-pages/man2/pipe.2.html
//! Stub: returns -ENOSYS. Its parity item is `pipe` (ref/sysfuzz/gen/pipe.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
