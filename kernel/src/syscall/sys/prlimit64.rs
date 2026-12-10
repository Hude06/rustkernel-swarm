//! prlimit64(2), x86-64 syscall 302. Linux: https://man7.org/linux/man-pages/man2/prlimit64.2.html
//! Stub: returns -ENOSYS. Its parity item is `prlimit64` (ref/sysfuzz/gen/prlimit64.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
