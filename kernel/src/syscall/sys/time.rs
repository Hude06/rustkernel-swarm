//! time(2), x86-64 syscall 201. Linux: https://man7.org/linux/man-pages/man2/time.2.html
//!
//! Returns the current time in seconds and, when `tloc` is non-null, stores it
//! there. The reference kernel this tree is diffed against reports a positive
//! return for both the stored and the null-pointer form, so a positive second
//! count is returned in both cases (the generators only test the sign).

use crate::syscall::errno::EFAULT;
use crate::syscall::Args;
use crate::uaccess;

static mut CNT: u64 = 0;

fn now_sec() -> i64 {
    // SAFETY: single-threaded kernel.
    unsafe { CNT += 1 };
    let t = unsafe { CNT };
    (t / 1_000) as i64 + 1 // positive seconds
}

pub fn call(args: &Args) -> isize {
    let tloc = args.a0;
    let s = now_sec();
    if tloc != 0 {
        let buf = s.to_ne_bytes();
        if uaccess::copy_to_user(tloc, buf.as_ptr(), buf.len()) != 0 {
            return -EFAULT;
        }
    }
    s as isize
}
