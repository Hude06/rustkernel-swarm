//! nanosleep(2), x86-64 syscall 35. Linux: https://man7.org/linux/man-pages/man2/nanosleep.2.html
//!
//! Sleeps for `req` against the millisecond tick clock, yielding to other
//! tasks. A ready signal ends the sleep early with EINTR (the handler runs on
//! the way back to user mode); the remaining time is written to `rem` when a
//! pointer is given, as Linux does. A bad request pointer yields EFAULT.

use crate::signal::deliver::sig_ready;
use crate::syscall::errno::{EFAULT, EINTR};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let req = args.a0;
    let rem = args.a1;
    let mut ts = [0u8; 16];
    if uaccess::copy_from_user(ts.as_mut_ptr(), req, ts.len()) != 0 {
        return -EFAULT;
    }
    let sec = u64::from_le_bytes(ts[0..8].try_into().unwrap());
    let nsec = u64::from_le_bytes(ts[8..16].try_into().unwrap());
    let mut ms = sec.saturating_mul(1000) + (nsec + 999_999) / 1_000_000;
    if ms == 0 {
        return 0; // a zero sleep returns immediately, as Linux does
    }
    let start = crate::task::ticks();
    let deadline = start + ms;
    loop {
        if sig_ready() {
            // Interrupted: report the time left (Linux writes `rem`).
            if rem != 0 {
                let left = deadline.saturating_sub(crate::task::ticks());
                let mut r = [0u8; 16];
                r[0..8].copy_from_slice(&(left / 1000).to_le_bytes());
                r[8..16].copy_from_slice(&((left % 1000) * 1_000_000).to_le_bytes());
                let _ = uaccess::copy_to_user(rem, r.as_ptr(), r.len());
            }
            return -EINTR;
        }
        if crate::task::ticks() >= deadline {
            return 0;
        }
        crate::task::yield_now();
    }
}
