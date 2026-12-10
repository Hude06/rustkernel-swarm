//! lsm_set_self_attr(2), x86-64 syscall 460. Linux: https://man7.org/linux/man-pages/man2/lsm_set_self_attr.2.html
//! Stub: returns -ENOSYS. Its parity item is `lsm_set_self_attr` (ref/sysfuzz/gen/lsm_set_self_attr.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
