//! getpgrp(2), x86-64 syscall 111. Linux: https://man7.org/linux/man-pages/man2/getpgrp.2.html
//! Stub: returns -ENOSYS. Its parity item is `getpgrp` (ref/sysfuzz/gen/getpgrp.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
