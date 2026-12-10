//! unshare(2), x86-64 syscall 272. Linux: https://man7.org/linux/man-pages/man2/unshare.2.html
//! Stub: returns -ENOSYS. Its parity item is `unshare` (ref/sysfuzz/gen/unshare.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
