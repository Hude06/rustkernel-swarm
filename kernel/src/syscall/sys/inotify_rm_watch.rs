//! inotify_rm_watch(2), x86-64 syscall 255. Linux: https://man7.org/linux/man-pages/man2/inotify_rm_watch.2.html
//!
//! Removes the watch `wd` from the inotify instance `fd`. An unknown wd is
//! EINVAL, like Linux.

use crate::fs::vfs::Special;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let wd = args.a1 as i32;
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
        let mut sb = sp.borrow_mut();
        if let Special::Inotify { watches, .. } = &mut *sb {
            match watches.iter().position(|&(w, _, _)| w == wd) {
                Some(i) => {
                    watches.remove(i);
                    0
                }
                None => -EINVAL,
            }
        } else {
            -EINVAL
        }
    })
}
