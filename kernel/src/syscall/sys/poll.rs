//! poll(2), x86-64 syscall 7. Linux: https://man7.org/linux/man-pages/man2/poll.2.html
//! Stub: returns -ENOSYS. Its parity item is `poll` (ref/sysfuzz/gen/poll.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
