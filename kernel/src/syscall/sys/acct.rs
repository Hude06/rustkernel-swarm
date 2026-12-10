//! acct(2), x86-64 syscall 163. Linux: https://man7.org/linux/man-pages/man2/acct.2.html
//! Stub: returns -ENOSYS. Its parity item is `acct` (ref/sysfuzz/gen/acct.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
