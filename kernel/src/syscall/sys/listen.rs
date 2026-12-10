//! listen(2), x86-64 syscall 50. Linux: https://man7.org/linux/man-pages/man2/listen.2.html
//! Stub: returns -ENOSYS. Its parity item is `listen` (ref/sysfuzz/gen/listen.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
