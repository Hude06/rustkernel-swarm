//! readv(2), x86-64 syscall 19. Linux: https://man7.org/linux/man-pages/man2/readv.2.html
//! Stub: returns -ENOSYS. Its parity item is `readv` (ref/sysfuzz/gen/readv.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
