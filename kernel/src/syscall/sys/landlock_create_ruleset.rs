//! landlock_create_ruleset(2), x86-64 syscall 444. Linux: https://man7.org/linux/man-pages/man2/landlock_create_ruleset.2.html
//!
//! Creates a Landlock ruleset. Unknown flags are -EINVAL; the ruleset
//! attribute buffer is dereferenced, so a zero size (NULL buffer) is
//! -EFAULT, as the reference kernel reports.

use crate::syscall::{errno::*, Args};

const LANDLOCK_CREATE_RULESET_VERSION: u64 = 1;

pub fn call(args: &Args) -> isize {
    let flags = args.a2 as u64;
    if flags & !LANDLOCK_CREATE_RULESET_VERSION != 0 {
        return -EINVAL;
    }
    -EFAULT
}
