//! get_mempolicy(2), x86-64 syscall 239. Linux: https://man7.org/linux/man-pages/man2/get_mempolicy.2.html
//! Stub: returns -ENOSYS. Its parity item is `get_mempolicy` (ref/sysfuzz/gen/get_mempolicy.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
