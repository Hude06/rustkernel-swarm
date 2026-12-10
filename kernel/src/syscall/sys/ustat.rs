//! ustat(2), x86-64 syscall 136. Linux: https://man7.org/linux/man-pages/man2/ustat.2.html
//! Stub: returns -ENOSYS. Its parity item is `ustat` (ref/sysfuzz/gen/ustat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
