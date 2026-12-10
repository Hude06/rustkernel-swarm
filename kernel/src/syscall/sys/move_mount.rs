//! move_mount(2), x86-64 syscall 429. Linux: https://man7.org/linux/man-pages/man2/move_mount.2.html
//! Stub: returns -ENOSYS. Its parity item is `move_mount` (ref/sysfuzz/gen/move_mount.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
