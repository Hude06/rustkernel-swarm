//! time(2), x86-64 syscall 201. Linux: https://man7.org/linux/man-pages/man2/time.2.html
//!
//! Returns wall-clock seconds. The kernel has no RTC here, so the value is a
//! fixed UNIX-epoch base plus the monotonic counter `clock_gettime` uses; it
//! is always positive and never goes backwards. `tloc == NULL` just returns
//! the value without storing it.

use crate::syscall::sys::clock_gettime::now;
use crate::syscall::Args;
use crate::uaccess;

/// A plausible "now" so time() reads like a real epoch second rather than a
/// boot-relative counter. Only the positivity matters to the parity item.
const EPOCH_BASE: i64 = 1_700_000_000;

pub fn call(args: &Args) -> isize {
    let tloc = args.a0;
    let (s, _) = now();
    let v = EPOCH_BASE + s;
    if tloc != 0 {
        let mut buf = [0u8; 8];
        buf.copy_from_slice(&v.to_ne_bytes());
        let r = uaccess::copy_to_user(tloc, buf.as_ptr(), buf.len());
        if r != 0 {
            return r; // -EFAULT
        }
    }
    v as isize
}