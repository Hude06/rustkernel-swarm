//! unlink(2), x86-64 syscall 87. Linux: https://man7.org/linux/man-pages/man2/unlink.2.html
//! Stub: returns -ENOSYS. Its parity item is `unlink` (ref/sysfuzz/gen/unlink.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
