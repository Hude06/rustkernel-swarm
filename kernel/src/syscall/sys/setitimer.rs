//! setitimer(2), x86-64 syscall 38. Linux: https://man7.org/linux/man-pages/man2/setitimer.2.html
//! Stub: returns -ENOSYS. Its parity item is `setitimer` (ref/sysfuzz/gen/setitimer.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
