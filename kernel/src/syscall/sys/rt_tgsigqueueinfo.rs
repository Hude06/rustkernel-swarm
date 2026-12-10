//! rt_tgsigqueueinfo(2), x86-64 syscall 297. Linux: https://man7.org/linux/man-pages/man2/rt_tgsigqueueinfo.2.html
//! Stub: returns -ENOSYS. Its parity item is `rt_tgsigqueueinfo` (ref/sysfuzz/gen/rt_tgsigqueueinfo.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
