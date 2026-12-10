//! prctl(2), x86-64 syscall 157. Linux: https://man7.org/linux/man-pages/man2/prctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `prctl` (ref/sysfuzz/gen/prctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
