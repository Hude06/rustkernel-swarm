//! setns(2), x86-64 syscall 308. Linux: https://man7.org/linux/man-pages/man2/setns.2.html
//! Stub: returns -ENOSYS. Its parity item is `setns` (ref/sysfuzz/gen/setns.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
