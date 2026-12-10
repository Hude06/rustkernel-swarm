//! mprotect(2), x86-64 syscall 10. Linux: https://man7.org/linux/man-pages/man2/mprotect.2.html
//! Stub: returns -ENOSYS. Its parity item is `mprotect` (ref/sysfuzz/gen/mprotect.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
