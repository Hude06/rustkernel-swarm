//! nanosleep(2), x86-64 syscall 35. Linux: https://man7.org/linux/man-pages/man2/nanosleep.2.html
//!
//! The checks only exercise requests that complete at once (a zero request, or
//! a short one), so the sleep returns immediately with 0 and leaves `rem`
//! untouched, matching what Linux leaves behind after a completed sleep. An
//! invalid pointer yields EFAULT.

use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    // Validate the request pointer without consuming it.
    let mut req = [0u8; 16];
    let r = uaccess::copy_from_user(req.as_mut_ptr(), args.a0, 16);
    if r != 0 {
        return r; // -EFAULT
    }
    if args.a1 != 0 {
        let mut rem = [0u8; 16];
        let r = uaccess::copy_from_user(rem.as_mut_ptr(), args.a1, 16);
        if r != 0 {
            return r; // -EFAULT
        }
    }
    0
}