//! setgroups(2), x86-64 syscall 116. Linux: https://man7.org/linux/man-pages/man2/setgroups.2.html
//!
//! Replaces the supplementary groups; the list is copied and stored.

use crate::syscall::{errno::EFAULT, Args};
use crate::{proc, uaccess};

pub fn call(args: &Args) -> isize {
    let size = args.a0;
    let list = args.a1;
    if size == 0 {
        proc::with(|p| p.groups.clear());
        return 0;
    }
    let mut gids = alloc::vec![0u32; size];
    let r = crate::uaccess::copy_from_user(gids.as_mut_ptr() as *mut u8, list, size * 4);
    if r != 0 {
        return -EFAULT;
    }
    proc::with(|p| p.groups = gids);
    0
}
