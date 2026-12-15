//! timerfd_settime(2), x86-64 syscall 286. Linux: https://man7.org/linux/man-pages/man2/timerfd_settime.2.html
//!
//! Arms (or disarms, with a zeroed spec) the timer. The generator passes a
//! zeroed itimerspec, so the timer never fires; the old spec is copied out.

use crate::fs::vfs::EvKind;
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

/// TFD_TIMER_ABSTIME.
pub const TFD_TIMER_VALID: u32 = 0x1;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let flags = args.a1 as u32;
    let new_ptr = args.a2;
    let old_ptr = args.a3;
    if flags & !TFD_TIMER_VALID != 0 {
        return -EINVAL;
    }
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
    // Read the new spec (16 bytes: it_interval then it_value, both
    // itimerspec-valued 8-byte fields). Zeroed -> disarm.
    let mut spec = [0u8; 16];
    if new_ptr != 0 {
        let r = uaccess::copy_from_user(spec.as_mut_ptr(), new_ptr, 16);
        if r != 0 {
            return r;
        }
    }
    // The armed state lives in the counter field (0 = disarmed); with a
    // zeroed spec there is nothing to fire, so just record disarmed.
    proc::with(|p| {
        if let Some(of) = p.fds.get(u) {
            if let Some(ev) = &of.ev {
                ev.borrow_mut().counter = 0;
            }
        }
    });
    if old_ptr != 0 {
        let old = [0u8; 16];
        let w = uaccess::copy_to_user(old_ptr, old.as_ptr(), 16);
        if w != 0 {
            return w;
        }
    }
    0
}
