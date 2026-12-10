//! sethostname(2), x86-64 syscall 170. Linux: https://man7.org/linux/man-pages/man2/sethostname.2.html
//! Stub: returns -ENOSYS. Its parity item is `sethostname` (ref/sysfuzz/gen/sethostname.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
