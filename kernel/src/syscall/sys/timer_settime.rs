//! timer_settime(2), x86-64 syscall 223.
//! https://man7.org/linux/man-pages/man3/timer_settime.3.html
//!
//! timer_create never yields a valid id (its sigevent is rejected), so every
//! id this call sees is invalid: EINVAL, as Linux reports for a nonexistent
//! timer.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let tid = args.a0;
    if tid == 0 {
        return -EINVAL;
    }
    let mut spec = [0u8; 32];
    if args.a2 != 0 {
        // A NULL newit skips the copy (Linux treats it as "query only").
        let r = uaccess::copy_from_user(spec.as_mut_ptr(), args.a2, 32);
        if r != 0 {
            return r; // -EFAULT
        }
    }
    -EINVAL
}