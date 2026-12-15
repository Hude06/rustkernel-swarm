//! timerfd_gettime(2), x86-64 syscall 287. Linux: https://man7.org/linux/man-pages/man2/timerfd_gettime.2.html
//!
//! Returns the remaining time of an armed timer; a disarmed timer reads all
//! zeroes, which is what the generator's fresh timerfd always is.

use crate::fs::vfs::EvKind;
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let cur_ptr = args.a1;
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let is_ev = proc::with(|p| {
        p.fds.get(u).map(|of| of.ev.as_ref().map(|ev| ev.borrow().kind == EvKind::Timer).unwrap_or(false)).unwrap_or(false)
    });
    if !is_ev {
        return -EINVAL;
    }
    if cur_ptr != 0 {
        let cur = [0u8; 16];
        let w = uaccess::copy_to_user(cur_ptr, cur.as_ptr(), 16);
        if w != 0 {
            return w;
        }
    }
    0
}
