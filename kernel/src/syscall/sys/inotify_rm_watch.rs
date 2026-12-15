//! inotify_rm_watch(2), x86-64 syscall 255. Linux: https://man7.org/linux/man-pages/man2/inotify_rm_watch.2.html

use crate::fs::vfs::EvKind;
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let wd = args.a1 as i32;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let r = proc::with(|p| {
        let of = p.fds.get(u)?;
        let ev = of.ev.as_ref()?;
        if ev.borrow().kind != EvKind::Inotify {
            return Some(-EINVAL);
        }
        let mut e = ev.borrow_mut();
        match e.wds.iter().position(|&w| w == wd) {
            Some(i) => {
                e.wds.remove(i);
                Some(0)
            }
            None => Some(-EINVAL),
        }
    });
    match r {
        Some(v) => v,
        None => -EBADF,
    }
}
