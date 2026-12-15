//! gettimeofday(2), x86-64 syscall 96. Linux: https://man7.org/linux/man-pages/man2/gettimeofday.2.html
//!
//! Fills `tv` with the kernel time source and returns 0. The `tz` argument is
//! ignored, as Linux does on x86-64. An invalid `tv` pointer yields EFAULT.

use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (s, ns) = crate::syscall::sys::clock_gettime::now();
    let mut ts = [0u8; 16];
    ts[0..8].copy_from_slice(&s.to_ne_bytes());
    ts[8..16].copy_from_slice(&ns.to_ne_bytes());
    let r = uaccess::copy_to_user(args.a0, ts.as_ptr(), ts.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}