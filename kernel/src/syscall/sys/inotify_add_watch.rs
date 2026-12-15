//! inotify_add_watch(2), x86-64 syscall 254. Linux: https://man7.org/linux/man-pages/man2/inotify_add_watch.2.html
//!
//! Adds a watch on `path` for the inotify instance `fd`. Watch descriptors
//! start at 1 per instance and increase, like Linux's idr allocation for the
//! first watches.

use crate::fs::vfs::{self, Special};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let path_ptr = args.a1;
    let mask = args.a2 as u32;
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return e,
    };
    proc::with(|p| -> isize {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let of = p.fds.get(u).unwrap();
        let sp = match of.special.clone() {
            Some(s) => s,
            None => return -EINVAL,
        };
        let full = proc::absolute(p, &path);
        let inode = match vfs::resolve_e(&p.root, &full) {
            Ok(i) => i,
            Err(e) => return e,
        };
        let mut sb = sp.borrow_mut();
        if let Special::Inotify { watches, next_wd } = &mut *sb {
            let wd = *next_wd;
            *next_wd += 1;
            watches.push((wd, inode, mask));
            wd as isize
        } else {
            -EINVAL
        }
    })
}
