//! lsm_set_self_attr(2), x86-64 syscall 460. Linux: https://man7.org/linux/man-pages/man2/lsm_set_self_attr.2.html
//!
//! Writes a task's LSM security attributes. The reference kernel has no
//! matching LSM attribute, so every query is -EINVAL.

use crate::syscall::{errno::*, Args};

pub fn call(_args: &Args) -> isize {
    -EINVAL
}
