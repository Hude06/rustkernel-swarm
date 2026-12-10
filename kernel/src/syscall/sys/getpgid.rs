//! getpgid(2), x86-64 syscall 121. Linux: https://man7.org/linux/man-pages/man2/getpgid.2.html
//! Stub: returns -ENOSYS. Its parity item is `getpgid` (ref/sysfuzz/gen/getpgid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
