//! migrate_pages(2), x86-64 syscall 256. Linux: https://man7.org/linux/man-pages/man2/migrate_pages.2.html
//! Stub: returns -ENOSYS. Its parity item is `migrate_pages` (ref/sysfuzz/gen/migrate_pages.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
