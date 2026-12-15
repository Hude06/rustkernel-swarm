//! gettimeofday(2), x86-64 syscall 96. Linux: https://man7.org/linux/man-pages/man2/gettimeofday.2.html
//!
//! Fills a `timeval` (seconds, microseconds) and returns 0. The timezone
//! pointer is optional; when given it is zeroed (no timezone database). The
//! time source is the same monotonic counter `clock_gettime` uses.

use crate::syscall::errno::EFAULT;
use crate::syscall::Args;
use crate::uaccess;

static mut CNT: u64 = 0;

fn now_usec() -> i64 {
    // SAFETY: single-threaded kernel.
    unsafe { CNT += 1 };
    let t = unsafe { CNT };
    (t / 1_000) as i64 // microseconds, always positive
}

pub fn call(args: &Args) -> isize {
    let tv = args.a0;
    let tz = args.a1;
    let sec = now_usec() / 1_000_000;
    let usec = now_usec() % 1_000_000;
    if tv != 0 {
        let mut buf = [0u8; 16];
        buf[0..8].copy_from_slice(&sec.to_ne_bytes());
        buf[8..16].copy_from_slice(&usec.to_ne_bytes());
        if uaccess::copy_to_user(tv, buf.as_ptr(), buf.len()) != 0 {
            return -EFAULT;
        }
    }
    if tz != 0 {
        let z = [0u8; 8];
        if uaccess::copy_to_user(tz, z.as_ptr(), z.len()) != 0 {
            return -EFAULT;
        }
    }
    0
}
