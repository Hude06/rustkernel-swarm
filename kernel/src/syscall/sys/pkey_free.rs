//! pkey_free(2), x86-64 syscall 331. Linux: https://man7.org/linux/man-pages/man3/pkey_mprotect.3pkey.html
//!
//! Releases a protection key; an unallocated key is EINVAL.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    super::pkey_alloc::free_key(args.a0 as usize)
}
