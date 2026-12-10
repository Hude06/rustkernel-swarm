//! mseal(2), x86-64 syscall 462. Linux: https://man7.org/linux/man-pages/man2/mseal.2.html
//! Stub: returns -ENOSYS. Its parity item is `mseal` (ref/sysfuzz/gen/mseal.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
