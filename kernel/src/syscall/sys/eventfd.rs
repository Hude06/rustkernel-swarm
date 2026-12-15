//! eventfd(2), x86-64 syscall 284. Linux: https://man7.org/linux/man-pages/man2/eventfd.2.html
//!
//! eventfd(initval, flags) is eventfd2 with the same checks.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let flags = args.a1 as u32;
    if flags & !super::eventfd2::EFD_VALID != 0 {
        return -EINVAL;
    }
    super::eventfd2::eventfd2(args.a0 as u64, flags)
}
