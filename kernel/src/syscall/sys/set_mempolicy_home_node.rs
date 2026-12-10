//! set_mempolicy_home_node(2), x86-64 syscall 450. Linux: https://man7.org/linux/man-pages/man2/set_mempolicy_home_node.2.html
//! Stub: returns -ENOSYS. Its parity item is `set_mempolicy_home_node` (ref/sysfuzz/gen/set_mempolicy_home_node.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
