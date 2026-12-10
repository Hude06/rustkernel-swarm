//! modify_ldt(2), x86-64 syscall 154. Linux: https://man7.org/linux/man-pages/man2/modify_ldt.2.html
//! Stub: returns -ENOSYS. Its parity item is `modify_ldt` (ref/sysfuzz/gen/modify_ldt.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
