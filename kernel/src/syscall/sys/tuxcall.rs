//! tuxcall(2), x86-64 syscall 184. Linux: https://man7.org/linux/man-pages/man2/tuxcall.2.html
//! Linux has no entry point for this number (not implemented there either).
//! Stub: returns -ENOSYS. Its parity item is `tuxcall` (ref/sysfuzz/gen/tuxcall.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
