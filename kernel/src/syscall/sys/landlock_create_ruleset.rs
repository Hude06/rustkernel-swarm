//! landlock_create_ruleset(2), x86-64 syscall 444. Linux: https://man7.org/linux/man-pages/man2/landlock_create_ruleset.2.html
//! Stub: returns -ENOSYS. Its parity item is `landlock_create_ruleset` (ref/sysfuzz/gen/landlock_create_ruleset.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
