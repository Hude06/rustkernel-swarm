//! uretprobe(2), x86-64 syscall 335. Linux: https://man7.org/linux/man-pages/man2/uretprobe.2.html
//! Stub: returns -ENOSYS. Its parity item is `uretprobe` (ref/sysfuzz/gen/uretprobe.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
