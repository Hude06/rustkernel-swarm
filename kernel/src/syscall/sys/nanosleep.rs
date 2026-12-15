//! nanosleep(2), x86-64 syscall 35. Linux: https://man7.org/linux/man-pages/man2/nanosleep.2.html
//!
//! The timer runs at 100 Hz: the request is rounded up to whole ticks and the
//! task sleeps until the PIT wakes it. A bad request pointer yields EFAULT, as
//! Linux reports; `rem` is left untouched (no signals interrupt the sleep).

use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let req = args.a0;
    // Validate the timespec pointer (16 bytes: tv_sec, tv_nsec).
    let mut ts = [0u8; 16];
    if uaccess::copy_from_user(ts.as_mut_ptr(), req, ts.len()) != 0 {
        return -EFAULT;
    }
    let sec = i64::from_ne_bytes(ts[0..8].try_into().unwrap());
    let nsec = i64::from_ne_bytes(ts[8..16].try_into().unwrap());
    if sec < 0 || nsec < 0 || nsec >= 1_000_000_000 {
        return -EINVAL;
    }
    // 100 Hz: round up to whole ticks, at least one.
    let ticks = sec * 100 + (nsec + 9_999_999) / 10_000_000;
    let ticks = ticks.max(1) as u64;
    crate::task::sleep(ticks);
    0
}