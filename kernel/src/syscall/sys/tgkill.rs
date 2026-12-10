//! tgkill(2), x86-64 syscall 234. Linux: https://man7.org/linux/man-pages/man2/tgkill.2.html
//! Stub: returns -ENOSYS. Its parity item is `tgkill` (ref/sysfuzz/gen/tgkill.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
