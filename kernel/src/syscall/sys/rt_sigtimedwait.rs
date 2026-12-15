//! rt_sigtimedwait(2), x86-64 syscall 128. Linux: https://man7.org/linux/man-pages/man2/rt_sigtimedwait.2.html
//!
//! Waits for a signal in `uset`, dequeues the lowest such pending signal and
//! fills `info` with a siginfo (si_signo, si_code = SI_USER, si_pid = the
//! sender's tid). A NULL timeout blocks until a signal arrives; the kernel is
//! cooperative, so waiting yields to other tasks. A NULL set is -EFAULT.

use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let set = args.a0 as usize;
    let info = args.a1 as usize;
    let sigsetsize = args.a3 as usize;
    // Linux validates sigsetsize; 0 (or a non-multiple of 8) is EINVAL.
    if sigsetsize == 0 || sigsetsize % 8 != 0 {
        return -EINVAL;
    }
    let mut buf = [0u8; 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), set, 8) != 0 {
        return -EFAULT;
    }
    let uset = u64::from_le_bytes(buf);
    // A non-NULL timeout bounds the wait (no timer yet: a bounded spin);
    // a NULL timeout blocks until a signal arrives.
    let timed = args.a2 != 0;
    let mut spins = 0u32;
    loop {
        // Take the lowest signal that is pending and not blocked.
        let take = crate::proc::with(|p| {
            // Dequeue any pending signal in `uset`, regardless of the block
            // mask: that is what sigwaitinfo/rt_sigtimedwait are for (the signal
            // is blocked so it is not delivered to a handler, and this call
            // consumes it synchronously). Filtering by `!mask` here would leave
            // a blocked-but-pending signal unconsumed forever.
            let cand = p.sig.pending & uset;
            if cand == 0 {
                0u64
            } else {
                let sig = cand.trailing_zeros() + 1;
                p.sig.pending &= !(1u64 << (sig - 1));
                1u64 << (sig - 1)
            }
        });
        if take != 0 {
            let sig = take.trailing_zeros() + 1;
            if info != 0 {
                // x86-64 siginfo: ssi_signo@0, ssi_errno@4, ssi_code@8,
                // _sifields at 16: si_pid@16, si_uid@20. 128 bytes.
                let mut si = [0u8; 128];
                si[0..4].copy_from_slice(&(sig as i32).to_le_bytes());
                si[8..12].copy_from_slice(&0i32.to_le_bytes()); // SI_USER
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
            return -crate::syscall::errno::EAGAIN;
        }
        crate::task::yield_now();
    }
}
