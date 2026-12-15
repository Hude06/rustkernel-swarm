//! rt_sigtimedwait(2), x86-64 syscall 128. Linux: https://man7.org/linux/man-pages/man2/rt_sigtimedwait.2.html
//!
//! Waits for a signal from `set` (blocked or not), consumes it, fills
//! `info` and returns its number. A NULL timeout waits forever; non-NULL
//! with nothing pending is EAGAIN (no real timeout in this kernel).

use crate::signal::bit;
use crate::syscall::errno::{EAGAIN, EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (set, infop, tmo, size) = (args.a0, args.a1, args.a2, args.a3);
    if size == 0 || size % 8 != 0 {
        return -EINVAL;
    }
    let mut buf = [0u8; 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), set, 8) != 0 {
        return -EFAULT;
    }
    let m = u64::from_le_bytes(buf);
    loop {
        let sig = crate::proc::with(|p| {
            let ready = p.sig.pending & m;
            if ready == 0 {
                None
            } else {
                let s = ready.trailing_zeros() as usize + 1;
                p.sig.pending &= !bit(s);
                Some((s, p.sig.codes[s - 1]))
            }
        });
        if let Some((s, code)) = sig {
            if infop != 0 {
                let mut si = [0u8; 128];
                si[0..4].copy_from_slice(&(s as i32).to_le_bytes());
                si[8..12].copy_from_slice(&code.to_le_bytes());
                if uaccess::copy_to_user(infop, si.as_ptr(), si.len()) != 0 {
                    return -EFAULT;
                }
            }
            return s as isize;
        }
        if tmo != 0 {
            return -EAGAIN;
        }
        crate::task::yield_now();
    }
}
