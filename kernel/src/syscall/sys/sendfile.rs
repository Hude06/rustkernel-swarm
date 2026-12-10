//! sendfile(2), x86-64 syscall 40. Linux: https://man7.org/linux/man-pages/man2/sendfile.2.html
//! Stub: returns -ENOSYS. Its parity item is `sendfile` (ref/sysfuzz/gen/sendfile.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
