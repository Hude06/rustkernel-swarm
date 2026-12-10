//! fchownat(2), x86-64 syscall 260. Linux: https://man7.org/linux/man-pages/man2/fchownat.2.html
//! Stub: returns -ENOSYS. Its parity item is `fchownat` (ref/sysfuzz/gen/fchownat.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
