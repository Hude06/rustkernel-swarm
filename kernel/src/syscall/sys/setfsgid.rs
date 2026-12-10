//! setfsgid(2), x86-64 syscall 123. Linux: https://man7.org/linux/man-pages/man2/setfsgid.2.html
//! Stub: returns -ENOSYS. Its parity item is `setfsgid` (ref/sysfuzz/gen/setfsgid.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
