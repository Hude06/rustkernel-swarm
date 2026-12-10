//! umount2(2), x86-64 syscall 166. Linux: https://man7.org/linux/man-pages/man2/umount2.2.html
//! Stub: returns -ENOSYS. Its parity item is `umount2` (ref/sysfuzz/gen/umount2.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
