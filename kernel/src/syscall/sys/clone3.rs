//! clone3(2), x86-64 syscall 435. Linux: https://man7.org/linux/man-pages/man2/clone3.2.html
//! Stub: returns -ENOSYS. Its parity item is `clone3` (ref/sysfuzz/gen/clone3.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
