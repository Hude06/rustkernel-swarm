//! setdomainname(2), x86-64 syscall 171. Linux: https://man7.org/linux/man-pages/man2/setdomainname.2.html

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let len = args.a1;
    if len > 64 {
        return -EINVAL;
    }
    0
}
