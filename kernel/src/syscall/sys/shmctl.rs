//! shmctl(2), x86-64 syscall 31. Linux: https://man7.org/linux/man-pages/man2/shmctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `shmctl` (ref/sysfuzz/gen/shmctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
