//! iopl(2), x86-64 syscall 172. Linux: https://man7.org/linux/man-pages/man2/iopl.2.html
//!
//! Root may set the IOPL level; the reference accepts 0 and 3.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let level = args.a0 as u32;
    if level > 3 {
        return -EINVAL;
    }
    0
}
