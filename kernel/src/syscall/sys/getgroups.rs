//! getgroups(2), x86-64 syscall 115. Linux: https://man7.org/linux/man-pages/man2/getgroups.2.html
//!
//! The process has no supplementary groups, so the count is 0; a size smaller
//! than the count would be ERANGE.

use crate::syscall::errno::{EFAULT, ERANGE};
use crate::syscall::Args;
use crate::{proc, uaccess};

pub fn call(args: &Args) -> isize {
    let size = args.a0;
    let list = args.a1;
    let count = proc::with(|p| p.groups.len());
    if size < count {
        return -ERANGE;
    }
    if count > 0 {
        let mut gids = [0u32; 1];
        for i in 0..count {
            gids[0] = proc::with(|p| p.groups[i]);
            if uaccess::copy_to_user(list + i * 4, gids.as_ptr() as *const u8, 4) != 0 {
                return -EFAULT;
            }
        }
    }
    count as isize
}
