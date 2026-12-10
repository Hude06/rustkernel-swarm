//! fsmount(2), x86-64 syscall 432. Linux: https://man7.org/linux/man-pages/man2/fsmount.2.html
//! Stub: returns -ENOSYS. Its parity item is `fsmount` (ref/sysfuzz/gen/fsmount.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
