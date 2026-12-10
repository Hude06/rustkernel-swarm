//! get_robust_list(2), x86-64 syscall 274. Linux: https://man7.org/linux/man-pages/man2/get_robust_list.2.html
//! Stub: returns -ENOSYS. Its parity item is `get_robust_list` (ref/sysfuzz/gen/get_robust_list.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
