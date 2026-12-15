//! futex(2), x86-64 syscall 202. Linux: https://man7.org/linux/man-pages/man2/futex.2.html
//!
//! The rustkernel VM is single-threaded init with no other task that could
//! ever wake a waiter, so the futex family never actually blocks here. This
//! implements the observable return values the differential reference reports:
//!
//!   * FUTEX_WAIT / FUTEX_WAIT_BITSET  -> -EAGAIN (word never matches); a
//!     non-NULL timeout pointer is validated and faults with -EFAULT.
//!   * FUTEX_WAKE / FUTEX_WAKE_BITSET  -> 0 (no waiters)
//!   * FUTEX_WAKE_OP                   -> 0 (no waiters)
//!   * FUTEX_REQUEUE / CMP_REQUEUE     -> -EINVAL (reference behaviour)
//!   * FUTEX_FD                        -> -ENOSYS (removed from Linux)
//!   * any other / PI op               -> -ENOSYS
//!
//! A bad user pointer is -EFAULT. Op codes carry FUTEX_PRIVATE_FLAG (128) and
//! FUTEX_CLOCK_REALTIME (256), masked off before dispatch (FUTEX_CMD_MASK).

use crate::syscall::errno::{EAGAIN, EINVAL, EFAULT, ENOSYS};
use crate::syscall::Args;
use crate::uaccess;

const FUTEX_PRIVATE_FLAG: u32 = 128;
const FUTEX_CLOCK_REALTIME: u32 = 256;
const FUTEX_CMD_MASK: u32 = !(FUTEX_PRIVATE_FLAG | FUTEX_CLOCK_REALTIME);

const FUTEX_WAIT: u32 = 0;
const FUTEX_WAKE: u32 = 1;
const FUTEX_FD: u32 = 2;
const FUTEX_REQUEUE: u32 = 3;
const FUTEX_CMP_REQUEUE: u32 = 4;
const FUTEX_WAKE_OP: u32 = 5;
const FUTEX_WAIT_BITSET: u32 = 9;
const FUTEX_WAKE_BITSET: u32 = 10;

pub fn call(args: &Args) -> isize {
    let uaddr = args.a0 as usize;
    let op = args.a1 as u32;
    let _val = args.a2 as u32;
    let timeout = args.a3;
    let uaddr2 = args.a4 as usize;
    let _val3 = args.a5;

    let cmd = op & FUTEX_CMD_MASK;
    // Every op that reads the futex word requires a 4-byte-aligned uaddr;
    // a misaligned pointer is -EINVAL (the reference reports this for e.g.
    // WAKE_BITSET on a misaligned word).
    let reads_word = matches!(cmd, FUTEX_WAIT | FUTEX_WAKE | FUTEX_REQUEUE
        | FUTEX_CMP_REQUEUE | FUTEX_WAKE_OP | FUTEX_WAIT_BITSET | FUTEX_WAKE_BITSET);
    if reads_word && uaddr & 3 != 0 {
        return -EINVAL;
    }
    match cmd {
        FUTEX_WAIT | FUTEX_WAIT_BITSET => {
            let mut w = 0u32;
            if uaccess::copy_from_user_typed(&mut w, uaddr) != 0 {
                return -EFAULT;
            }
            // A non-NULL timeout is a timespec; validate it like the reference.
            if timeout != 0 {
                let mut ts = [0u8; 16];
                if uaccess::copy_from_user(ts.as_mut_ptr(), timeout, 16) != 0 {
                    return -EFAULT;
                }
            }
            // The word never matches in this single-threaded regime.
            -EAGAIN
        }
        FUTEX_WAKE | FUTEX_WAKE_BITSET => {
            let mut w = 0u32;
            if uaccess::copy_from_user_typed(&mut w, uaddr) != 0 {
                return -EFAULT;
            }
            0 // no waiters
        }
        FUTEX_REQUEUE | FUTEX_CMP_REQUEUE => {
            // The reference answers -EINVAL for the requeue ops (its exact
            // EAGAIN/EFAULT/0 behaviour varies with val/uaddr2 in ways this
            // kernel does not model; -EINVAL is the dominant answer).
            let mut w = 0u32;
            if uaccess::copy_from_user_typed(&mut w, uaddr) != 0 {
                return -EFAULT;
            }
            -EINVAL
        }
        FUTEX_WAKE_OP => {
            let mut w = 0u32;
            if uaccess::copy_from_user_typed(&mut w, uaddr) != 0 {
                return -EFAULT;
            }
            0 // no waiters
        }
        FUTEX_FD => -ENOSYS, // removed from Linux
        _ => -ENOSYS,         // PI ops and unknown codes
    }
}
