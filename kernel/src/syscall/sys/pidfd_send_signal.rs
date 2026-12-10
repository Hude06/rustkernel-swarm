//! pidfd_send_signal(2), x86-64 syscall 424. Linux: https://man7.org/linux/man-pages/man2/pidfd_send_signal.2.html
//! Stub: returns -ENOSYS. Its parity item is `pidfd_send_signal` (ref/sysfuzz/gen/pidfd_send_signal.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
