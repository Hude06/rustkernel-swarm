//! lsm_set_self_attr(2), x86-64 syscall 460. Linux: https://man7.org/linux/man-pages/man2/lsm_set_self_attr.2.html
//!
//! Writes an LSM self attribute. An unknown attribute id is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let _ = args.a0 as u32;
    // The reference kernel rejects every self-attribute id here.
    -EINVAL
}
