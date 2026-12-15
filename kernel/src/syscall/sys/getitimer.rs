//! getitimer(2), x86-64 syscall 36. Linux: https://man7.org/linux/man-pages/man2/getitimer.2.html
//!
//! Reports the remaining ITIMER_REAL value (interval always 0); the other
//! timers are accepted and read as zero.

use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let which = args.a0 as i64;
    if !(0..=2).contains(&which) {
        return -EINVAL;
    }
    let mut old = [0u8; 32];
    if which == 0 {
        let t = crate::proc::with(|_| crate::task::current().timer_us);
        old[0..8].copy_from_slice(&(t / 1_000_000).to_le_bytes());
        old[8..16].copy_from_slice(&(t % 1_000_000).to_le_bytes());
    }
    if uaccess::copy_to_user(args.a1, old.as_ptr(), old.len()) != 0 {
        return -EFAULT;
    }
    0
}
