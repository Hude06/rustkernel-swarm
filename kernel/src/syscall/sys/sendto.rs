//! sendto(2), x86-64 syscall 44. Linux: https://man7.org/linux/man-pages/man2/sendto.2.html
//! Stub: returns -ENOSYS. Its parity item is `sendto` (ref/sysfuzz/gen/sendto.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
