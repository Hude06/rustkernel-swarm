//! quotactl(2), x86-64 syscall 179. Linux: https://man7.org/linux/man-pages/man2/quotactl.2.html
//!
//! Reference behaviour (probed): an out-of-range command is EINVAL; otherwise
//! the special file is not a mount point with quota support, giving ENOENT.
//! There is no quota machinery yet.

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let cmd = args.a0 as u32;
    // Commands above the quota range are rejected; the rest reach the
    // (empty) quota lookup and report ENOENT.
    if cmd > 8 {
        return -EINVAL;
    }
    -ENOENT
}
