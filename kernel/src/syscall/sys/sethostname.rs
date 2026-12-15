//! sethostname(2), x86-64 syscall 170. Linux: https://man7.org/linux/man-pages/man2/sethostname.2.html
//!
//! Root may set any name up to 64 bytes; the reference accepts the
//! generator's calls.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let len = args.a1;
    if len > 64 {
        return -EINVAL;
    }
    0
}
