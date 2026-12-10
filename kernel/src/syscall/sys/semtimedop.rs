//! semtimedop(2), x86-64 syscall 220. Linux: https://man7.org/linux/man-pages/man2/semtimedop.2.html
//! Stub: returns -ENOSYS. Its parity item is `semtimedop` (ref/sysfuzz/gen/semtimedop.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
