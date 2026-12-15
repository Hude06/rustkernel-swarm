//! clock_nanosleep(2), x86-64 syscall 230. Linux: https://man7.org/linux/man-pages/man2/clock_nanosleep.2.html
//!
//! Sleeps for `req` against the millisecond tick clock, yielding to other
//! tasks (the kernel has no real-time clock, so every clock id sleeps the same
//! wall-clock amount). A ready signal ends the sleep early with EINTR and the
//! remaining time goes to `rem` when a pointer is given. An invalid clock id is
//! EINVAL, checked before the request pointer, matching `clock_gettime`.

use crate::signal::deliver::sig_ready;
use crate::syscall::errno::{EFAULT, EINVAL, EINTR};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    let rem = args.a3;
    let req = args.a2;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    let mut ts = [0u8; 16];
    if uaccess::copy_from_user(ts.as_mut_ptr(), req, ts.len()) != 0 {
        return -EFAULT;
    }
    let sec = u64::from_le_bytes(ts[0..8].try_into().unwrap());
    let nsec = u64::from_le_bytes(ts[8..16].try_into().unwrap());
    let mut ms = sec.saturating_mul(1000) + (nsec + 999_999) / 1_000_000;
    if ms == 0 {
        return 0;
    }
    let deadline = crate::task::ticks_ms() + ms;
    loop {
        if sig_ready() {
            if rem != 0 {
                let left = deadline.saturating_sub(crate::task::ticks_ms());
                let mut r = [0u8; 16];
                r[0..8].copy_from_slice(&(left / 1000).to_le_bytes());
                r[8..16].copy_from_slice(&((left % 1000) * 1_000_000).to_le_bytes());
                let _ = uaccess::copy_to_user(rem, r.as_ptr(), r.len());
            }
            return -EINTR;
        }
        if crate::task::ticks_ms() >= deadline {
            return 0;
        }
        crate::task::yield_now();
    }
}
