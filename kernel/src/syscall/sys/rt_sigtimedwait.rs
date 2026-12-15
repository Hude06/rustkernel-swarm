//! rt_sigtimedwait(2), x86-64 syscall 128. Linux: https://man7.org/linux/man-pages/man2/rt_sigtimedwait.2.html
//!
//! Waits for a signal in `uset`, dequeues the lowest such pending signal and
//! fills `info` with a siginfo (si_signo, si_code, si_pid = the sender's tid).
//! A NULL timeout blocks until a signal arrives; a non-NULL timeout with
//! nothing pending is EAGAIN (no real-time clock in this kernel). A NULL set
//! is -EFAULT.

use crate::signal::bit;
use crate::syscall::errno::{EAGAIN, EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let (set, info, tmo, sigsetsize) = (args.a0 as usize, args.a1 as usize, args.a2, args.a3 as usize);
    // Linux validates sigsetsize; 0 (or a non-multiple of 8) is EINVAL.
    if sigsetsize == 0 || sigsetsize % 8 != 0 {
        return -EINVAL;
    }
    let mut buf = [0u8; 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), set, 8) != 0 {
        return -EFAULT;
    }
    let uset = u64::from_le_bytes(buf);
    // A non-NULL timeout bounds the wait (no timer yet: a bounded spin); a
    // NULL timeout blocks until a signal arrives.
    let timed = tmo != 0;
    let mut spins = 0u32;
    loop {
        // Take the lowest signal that is pending in `uset`, regardless of the
        // block mask: that is what sigwaitinfo/rt_sigtimedwait are for (the
        // signal is blocked so it is not delivered to a handler, and this call
        // consumes it synchronously).
        let take = crate::proc::with(|p| {
            let cand = p.sig.pending & uset;
            if cand == 0 {
                None
            } else {
                let sig = cand.trailing_zeros() as usize + 1;
                p.sig.pending &= !bit(sig);
                Some((sig, p.sig.codes[sig - 1]))
            }
        });
        if let Some((sig, code)) = take {
            if info != 0 {
                // x86-64 siginfo: ssi_signo@0, ssi_errno@4, ssi_code@8,
                // _sifields at 16: si_pid@16, si_uid@20. 128 bytes.
                let mut si = [0u8; 128];
                si[0..4].copy_from_slice(&(sig as i32).to_le_bytes());
                si[8..12].copy_from_slice(&code.to_le_bytes());
                si[16..20].copy_from_slice(&(crate::task::current_tid() as i32).to_le_bytes());
                si[20..24].copy_from_slice(&0i32.to_le_bytes()); // sender uid
                if uaccess::copy_to_user(info, si.as_ptr(), si.len()) != 0 {
                    return -EFAULT;
                }
            }
            return sig as isize;
        }
        // Nothing pending: yield to other tasks and re-check (a NULL-timeout
        // wait blocks like this forever if no signal ever comes).
        spins += 1;
        if timed && spins > 100_000 {
            return -EAGAIN;
        }
        crate::task::yield_now();
    }
}
