//! fremovexattr(2), x86-64 syscall 199. Linux: https://man7.org/linux/man-pages/man2/fremovexattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `fremovexattr` (ref/sysfuzz/gen/fremovexattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
