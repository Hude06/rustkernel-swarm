//! rseq(2), x86-64 syscall 334. Linux: https://man7.org/linux/man-pages/man2/rseq.2.html
//! Stub: returns -ENOSYS. Its parity item is `rseq` (ref/sysfuzz/gen/rseq.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
