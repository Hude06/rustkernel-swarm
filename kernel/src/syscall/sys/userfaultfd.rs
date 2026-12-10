//! userfaultfd(2), x86-64 syscall 323. Linux: https://man7.org/linux/man-pages/man2/userfaultfd.2.html
//! Stub: returns -ENOSYS. Its parity item is `userfaultfd` (ref/sysfuzz/gen/userfaultfd.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
