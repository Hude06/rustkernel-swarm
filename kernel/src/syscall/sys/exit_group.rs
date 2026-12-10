//! exit_group(2), x86-64 syscall 231. Linux: https://man7.org/linux/man-pages/man2/exit_group.2.html
//! Stub: returns -ENOSYS. Its parity item is `exit_group` (ref/sysfuzz/gen/exit_group.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
