//! landlock_restrict_self(2), x86-64 syscall 446. Linux: https://man7.org/linux/man-pages/man2/landlock_restrict_self.2.html
//! Stub: returns -ENOSYS. Its parity item is `landlock_restrict_self` (ref/sysfuzz/gen/landlock_restrict_self.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
