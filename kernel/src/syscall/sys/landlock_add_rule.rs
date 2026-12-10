//! landlock_add_rule(2), x86-64 syscall 445. Linux: https://man7.org/linux/man-pages/man2/landlock_add_rule.2.html
//! Stub: returns -ENOSYS. Its parity item is `landlock_add_rule` (ref/sysfuzz/gen/landlock_add_rule.c, if listed).

use crate::syscall::{errno::ENOSYS, Args};

pub fn call(_args: &Args) -> isize {
    -ENOSYS
}
