//! bpf(2), x86-64 syscall 321. Linux: https://man7.org/linux/man-pages/man2/bpf.2.html
//! Stub: returns -ENOSYS. Its parity item is `bpf` (ref/sysfuzz/gen/bpf.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
