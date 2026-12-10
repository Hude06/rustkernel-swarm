//! chroot(2), x86-64 syscall 161. Linux: https://man7.org/linux/man-pages/man2/chroot.2.html
//! Stub: returns -ENOSYS. Its parity item is `chroot` (ref/sysfuzz/gen/chroot.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
