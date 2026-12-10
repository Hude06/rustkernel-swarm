//! truncate(2), x86-64 syscall 76. Linux: https://man7.org/linux/man-pages/man2/truncate.2.html
//! Stub: returns -ENOSYS. Its parity item is `truncate` (ref/sysfuzz/gen/truncate.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
