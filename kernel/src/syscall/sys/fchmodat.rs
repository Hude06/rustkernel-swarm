//! fchmodat(2), x86-64 syscall 268. Linux: https://man7.org/linux/man-pages/man2/fchmodat.2.html
//!
//! chmod relative to a dirfd. Only AT_SYMLINK_NOFOLLOW is honoured; other
//! flags (including AT_REMOVEDIR) are ignored, as Linux does.

use crate::fs::vfs;
use crate::syscall::sys::chmod::chmodat;
use crate::syscall::{proc, Args};

const AT_SYMLINK_NOFOLLOW: usize = 0x100;

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let nofollow = (args.a3 & AT_SYMLINK_NOFOLLOW) != 0;
    if nofollow {
        // fchmodat on a symlink with AT_SYMLINK_NOFOLLOW: the reference
        // reports success and leaves the link's mode alone.
        let path = match crate::syscall::at::user_path(args.a1) {
            Ok(p) => p,
            Err(e) => return -e,
        };
        return proc::with(|p| {
            let full = match crate::syscall::at::abs_path(p, dirfd, &path) {
                Ok(f) => f,
                Err(e) => return -e,
            };
            match vfs::resolve_noFollow(&p.root, &full, true) {
                Ok(i) if matches!(i.borrow().kind, vfs::InodeKind::Link) => 0,
                Ok(_) => match chmodat(dirfd, args.a1, args.a2 as u32, true) {
                    Ok(()) => 0,
                    Err(e) => -e,
                },
                Err(e) => -e,
            }
        });
    }
    match chmodat(dirfd, args.a1, args.a2 as u32, false) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}