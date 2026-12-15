//! timerfd_settime(2), x86-64 syscall 286. Linux: https://man7.org/linux/man-pages/man2/timerfd_create.2.html
//!
//! Arms (or disarms, with a zeroed itimerspec) the timer behind `fd`.
//! `oldit` receives the previous setting; flags may carry
//! TFD_TIMER_ABSTIME only.

use crate::fs::vfs::Special;
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

/// TFD_TIMER_ABSTIME: the value is an absolute expiry time.
pub const TFD_TIMER_ABSTIME: u32 = 1;

/// Decode a 16-byte itimerspec {it_interval, it_value} of (i64, i64) pairs.
fn decode(spec: &[u8; 32]) -> ((i64, i64), (i64, i64)) {
    let iv = (
        i64::from_le_bytes(spec[0..8].try_into().unwrap()),
        i64::from_le_bytes(spec[8..16].try_into().unwrap()),
    );
    let v = (
        i64::from_le_bytes(spec[16..24].try_into().unwrap()),
        i64::from_le_bytes(spec[24..32].try_into().unwrap()),
    );
    (iv, v)
}

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i64;
    let flags = args.a1 as u32;
    let new_ptr = args.a2;
    let old_ptr = args.a3;
    if flags & !TFD_TIMER_ABSTIME != 0 {
        return -EINVAL;
    }
    let mut spec = [0u8; 32];
    let r = uaccess::copy_from_user(spec.as_mut_ptr(), new_ptr, 32);
    if r != 0 {
        return r;
    }
    let (interval, value) = decode(&spec);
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
        if !matches!(&mut *sb, Special::TimerFd { .. }) {
            return -EINVAL;
        }
        let mut old = (0i64, 0i64, 0i64, 0i64);
        if let Special::TimerFd { interval: iv, value: v } = &mut *sb {
            old = (iv.0, iv.1, v.0, v.1);
            *iv = interval;
            *v = value;
        }
        drop(sb);
        if old_ptr != 0 {
            // Report the previous setting as an itimerspec.
            let mut ob = [0u8; 32];
            ob[0..8].copy_from_slice(&old.0.to_le_bytes());
            ob[8..16].copy_from_slice(&old.1.to_le_bytes());
            ob[16..24].copy_from_slice(&old.2.to_le_bytes());
            ob[24..32].copy_from_slice(&old.3.to_le_bytes());
            let w = uaccess::copy_to_user(old_ptr, ob.as_ptr(), 32);
            if w != 0 {
                return w;
            }
        }
        0
    })
}
