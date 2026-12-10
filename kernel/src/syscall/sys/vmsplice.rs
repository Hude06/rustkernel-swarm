//! vmsplice(2), x86-64 syscall 278. Linux: https://man7.org/linux/man-pages/man2/vmsplice.2.html
//! Stub: returns -ENOSYS. Its parity item is `vmsplice` (ref/sysfuzz/gen/vmsplice.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
