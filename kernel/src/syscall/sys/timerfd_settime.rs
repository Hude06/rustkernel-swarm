//! timerfd_settime(2), x86-64 syscall 286. Linux: https://man7.org/linux/man-pages/man2/timerfd_settime.2.html
//!
//! Arms the timer (no effect yet) and writes the zeroed old setting. An
//! invalid fd is EBADF.

use crate::syscall::errno::EBADF;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let _of = p.fds.get(u).unwrap();
        let old = [0u8; 16];
        let r = uaccess::copy_to_user(args.a3, old.as_ptr(), old.len());
        if r != 0 {
            return -r;
        }
        0
    })
}