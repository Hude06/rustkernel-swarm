//! timerfd_gettime(2), x86-64 syscall 287. Linux: https://man7.org/linux/man-pages/man2/timerfd_create.2.html
//!
//! Reports the current interval and value of the timer behind `fd` as an
//! itimerspec. A never-armed (or disarmed) timer reads back all zeros.

use crate::fs::vfs::Special;
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let cur_ptr = args.a1;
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
        let mut cur = [0u8; 32];
        {
            let sb = sp.borrow();
            if let Special::TimerFd { interval: iv, value: v } = &*sb {
                cur[0..8].copy_from_slice(&iv.0.to_le_bytes());
                cur[8..16].copy_from_slice(&iv.1.to_le_bytes());
                cur[16..24].copy_from_slice(&v.0.to_le_bytes());
                cur[24..32].copy_from_slice(&v.1.to_le_bytes());
            } else {
                return -EINVAL;
            }
        }
        let w = uaccess::copy_to_user(cur_ptr, cur.as_ptr(), 32);
        if w != 0 {
            return w;
        }
        0
    })
}
