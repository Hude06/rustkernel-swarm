//! time(2), x86-64 syscall 201. Linux: https://man7.org/linux/man-pages/man2/time.2.html
//! Stub: returns -ENOSYS. Its parity item is `time` (ref/sysfuzz/gen/time.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
