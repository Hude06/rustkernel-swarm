//! pause(2), x86-64 syscall 34. Linux: https://man7.org/linux/man-pages/man2/pause.2.html
//!
//! Suspends the caller until a signal arrives; then returns -EINTR (the
//! handler runs on the way back to user mode).

use crate::syscall::errno::EINTR;
use crate::syscall::Args;

pub fn call(_args: &Args) -> isize {
    loop {
        if crate::signal::deliver::sig_ready() {
            return -EINTR;
        }
        crate::task::yield_now();
    }
}
