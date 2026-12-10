//! readahead(2), x86-64 syscall 187. Linux: https://man7.org/linux/man-pages/man2/readahead.2.html
//! Stub: returns -ENOSYS. Its parity item is `readahead` (ref/sysfuzz/gen/readahead.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
