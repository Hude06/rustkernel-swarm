//! clock_gettime(2), x86-64 syscall 228. Linux: https://man7.org/linux/man-pages/man2/clock_gettime.2.html
//!
//! Valid clock ids are 0..=9 and 11 (CLOCK_TAI); anything else is EINVAL, as the
//! reference Linux 6.12 reports. The time source is a monotonic counter scaled
//! so the nanoseconds field stays in `[0, 1e9)` and monotonic clocks never go
//! backwards. An invalid pointer yields EFAULT.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

static mut CNT: u64 = 0;

/// Current time as `(secs, nsecs)` derived from a monotonic counter.
pub fn now() -> (i64, i64) {
    // SAFETY: single-threaded kernel.
    unsafe { CNT += 1 };
    let t = unsafe { CNT };
    let s = (t / 1_000_000) as i64;
    let ns = ((t % 1_000_000) * 1000) as i64; // 0 .. 999_999_000
    (s, ns)
}

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    let tp = args.a1;

    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }

    let (s, ns) = now();
    let mut ts = [0u8; 16];
    ts[0..8].copy_from_slice(&s.to_ne_bytes());
    ts[8..16].copy_from_slice(&ns.to_ne_bytes());

    let r = uaccess::copy_to_user(tp, ts.as_ptr(), ts.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}