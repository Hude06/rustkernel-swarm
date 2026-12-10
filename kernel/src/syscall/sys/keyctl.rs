//! keyctl(2), x86-64 syscall 250. Linux: https://man7.org/linux/man-pages/man2/keyctl.2.html
//! Stub: returns -ENOSYS. Its parity item is `keyctl` (ref/sysfuzz/gen/keyctl.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
