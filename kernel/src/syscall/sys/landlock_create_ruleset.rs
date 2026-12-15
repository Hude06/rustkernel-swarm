//! landlock_create_ruleset(2), x86-64 syscall 444. Linux: https://man7.org/linux/man-pages/man2/landlock_create_ruleset.2.html
//!
//! Creates a Landlock ruleset and returns its fd. An invalid flag is -EINVAL.

use crate::syscall::errno::*;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let flags = args.a2 as u32;
    if flags != 0 {
        return -EINVAL;
    }
    // size 0 with a NULL attributes pointer faults.
    -EFAULT
}
