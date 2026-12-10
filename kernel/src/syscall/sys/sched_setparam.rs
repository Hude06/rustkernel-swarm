//! sched_setparam(2), x86-64 syscall 142. Linux: https://man7.org/linux/man-pages/man2/sched_setparam.2.html
//! Stub: returns -ENOSYS. Its parity item is `sched_setparam` (ref/sysfuzz/gen/sched_setparam.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
