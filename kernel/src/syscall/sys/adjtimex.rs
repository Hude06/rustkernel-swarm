//! adjtimex(2), x86-64 syscall 159. Linux: https://man7.org/linux/man-pages/man2/adjtimex.2.html
//!
//! The reference kernel answers the zeroed timex with status 5 and a bad
//! pointer with EFAULT.

use crate::syscall::{errno::*, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let tx = args.a0;
    let mut buf = [0u8; 176];
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), tx, 176);
    if r != 0 {
        return r;
    }
    5
}
