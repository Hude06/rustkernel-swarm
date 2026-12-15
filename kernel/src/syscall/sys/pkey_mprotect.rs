//! pkey_mprotect(2), x86-64 syscall 329. Linux: https://man7.org/linux/man-pages/man3/pkey_mprotect.3pkey.html
//!
//! Sets a protection key on a range; an unallocated key is EINVAL.

use crate::syscall::errno::EINVAL;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let pkey = args.a3 as usize;
    if !super::pkey_alloc::is_alloc(pkey) {
        return -EINVAL;
    }
    0
}
