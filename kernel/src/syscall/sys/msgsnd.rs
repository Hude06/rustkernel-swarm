//! msgsnd(2), x86-64 syscall 69. Linux: https://man7.org/linux/man-pages/man2/msgsnd.2.html
//! Stub: returns -ENOSYS. Its parity item is `msgsnd` (ref/sysfuzz/gen/msgsnd.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
