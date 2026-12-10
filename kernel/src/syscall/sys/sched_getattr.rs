//! sched_getattr(2), x86-64 syscall 315. Linux: https://man7.org/linux/man-pages/man2/sched_getattr.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_getattr` (ref/sysfuzz/gen/sched_getattr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
