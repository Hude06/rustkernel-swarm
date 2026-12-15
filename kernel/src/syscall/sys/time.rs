//! time(2), x86-64 syscall 201. Linux: https://man7.org/linux/man-pages/man2/time.2.html
//!
//! Writes the current wall-clock time (seconds since the Unix epoch) to *tloc
//! and returns it. The kernel has no RTC, so the epoch is a fixed base plus a
//! monotonic tick counter; the value is stable within a boot. A NULL tloc just
//! returns the time without storing.

use crate::syscall::Args;
use crate::uaccess;

/// Fixed Unix-epoch base (2024-01-01T00:00:00Z) plus a per-call tick.
const EPOCH_BASE: i64 = 1_704_067_200;
static mut TICK: u64 = 0;

fn now() -> i64 {
    unsafe { TICK += 1 };
    EPOCH_BASE + unsafe { TICK } as i64
}

pub fn call(args: &Args) -> isize {
    let t = now();
    if args.a0 != 0 {
        let mut buf = [0u8; 8];
        buf.copy_from_slice(&t.to_ne_bytes());
        if uaccess::copy_to_user(args.a0, buf.as_ptr(), 8) != 0 {
            return -(crate::syscall::errno::EFAULT);
        }
    }
    t as isize
}
