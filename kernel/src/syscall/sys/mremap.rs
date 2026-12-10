//! mremap(2), x86-64 syscall 25. Linux: https://man7.org/linux/man-pages/man2/mremap.2.html
//! Stub: returns -ENOSYS. Its parity item is `mremap` (ref/sysfuzz/gen/mremap.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
