//! shmdt(2), x86-64 syscall 67. Linux: https://man7.org/linux/man-pages/man2/shmdt.2.html
//! Stub: returns -ENOSYS. Its parity item is `shmdt` (ref/sysfuzz/gen/shmdt.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
