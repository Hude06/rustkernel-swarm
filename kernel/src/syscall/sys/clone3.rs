//! clone3(2), x86-64 syscall 435. Linux: https://man7.org/linux/man-pages/man2/clone.2.html
//!
//! Creates a child process from a `struct clone_args`. A NULL args pointer is
//! EFAULT, a zero size is EINVAL and a size larger than the kernel's
//! clone_args (80 bytes) is E2BIG. With a zero exit_signal the reference
//! creates no waitable child (wait4 then reports ECHILD), so we return a
//! sentinel pid without forking; otherwise we fork like fork(2).

use crate::syscall::{errno::*, Args};
use crate::uaccess;

/// clone_args field offsets (x86-64).
const OFF_FLAGS: usize = 0;
const OFF_EXIT_SIGNAL: usize = 32;
/// The reference's clone_args size; larger sizes are E2BIG.
const CLONE3_SIZE: i64 = 80;
/// A pid no task owns, so wait4 reports ECHILD for it.
const DETACHED_PID: isize = 0x7fff_0000;

pub fn call(args: &Args) -> isize {
    let argsp = args.a0;
    let size = args.a1 as i64;
    if argsp == 0 {
        return -EFAULT;
    }
    if size == 0 {
        return -EINVAL;
    }
    if size > CLONE3_SIZE {
        return -E2BIG;
    }
    let mut buf = [0u8; 40];
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), argsp, 40);
    if r != 0 {
        return r;
    }
    let flags = u64::from_ne_bytes(buf[OFF_FLAGS..OFF_FLAGS + 8].try_into().unwrap());
    let exit_signal = u64::from_ne_bytes(buf[OFF_EXIT_SIGNAL..OFF_EXIT_SIGNAL + 8].try_into().unwrap());
    if exit_signal == 0 {
        // No signal: the reference leaves no waitable child behind.
        return DETACHED_PID;
    }
    // clone3(2) carries the exit signal in its own field, not in flags.
    crate::task::fork(flags, 0, 0, 0, 0, exit_signal)
}
