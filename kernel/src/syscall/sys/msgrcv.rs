//! msgrcv(2), x86-64 syscall 70. Linux: https://man7.org/linux/man-pages/man2/msgrcv.2.html
//! Stub: returns -ENOSYS. Its parity item is `msgrcv` (ref/sysfuzz/gen/msgrcv.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
