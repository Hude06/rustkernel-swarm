//! clone3(2), x86-64 syscall 435. Linux: https://man7.org/linux/man-pages/man2/clone.2.html
//!
//! Creates a child from a `struct clone_args` (88 bytes on x86-64). A NULL args
//! pointer is EFAULT, a zero size is EINVAL, a size larger than the kernel's
//! clone_args is E2BIG. Fields read: flags(0), child_tid(16), parent_tid(24),
//! exit_signal(32), stack(40), tls(56).
//!
//! With a zero exit_signal and no CLONE_THREAD the reference creates no waitable
//! child (wait4 then reports ECHILD), so we return a sentinel pid without forking;
//! otherwise (including CLONE_THREAD threads, as glibc's pthread_create issues)
//! we fork like clone(2).

use crate::syscall::{errno::*, Args};
use crate::uaccess;

/// clone_args field offsets (x86-64).
const OFF_FLAGS: usize = 0;
const OFF_CHILD_TID: usize = 16;
const OFF_PARENT_TID: usize = 24;
const OFF_EXIT_SIGNAL: usize = 32;
const OFF_STACK: usize = 40;
const OFF_STACK_SIZE: usize = 48;
const OFF_TLS: usize = 56;
/// The kernel's clone_args size; larger sizes are E2BIG.
const CLONE3_SIZE: i64 = 88;
/// CLONE_THREAD: the child is a thread of the caller, not a new process.
const CLONE_THREAD: u64 = 0x1_0000;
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
    let mut buf = [0u8; 88];
    let n = (size as usize).min(88);
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), argsp, n);
    if r != 0 {
        return r;
    }
    let flags = u64::from_ne_bytes(buf[OFF_FLAGS..OFF_FLAGS + 8].try_into().unwrap());
    let child_tid = u64::from_ne_bytes(buf[OFF_CHILD_TID..OFF_CHILD_TID + 8].try_into().unwrap());
    let parent_tid = u64::from_ne_bytes(buf[OFF_PARENT_TID..OFF_PARENT_TID + 8].try_into().unwrap());
    let exit_signal = u64::from_ne_bytes(buf[OFF_EXIT_SIGNAL..OFF_EXIT_SIGNAL + 8].try_into().unwrap());
    let stack = u64::from_ne_bytes(buf[OFF_STACK..OFF_STACK + 8].try_into().unwrap());
    let stack_size = u64::from_ne_bytes(buf[OFF_STACK_SIZE..OFF_STACK_SIZE + 8].try_into().unwrap());
    let tls = u64::from_ne_bytes(buf[OFF_TLS..OFF_TLS + 8].try_into().unwrap());
    // Linux sets the child's sp to stack + stack_size (the top of the region);
    // glibc passes the base, so add the size back.
    let newsp = if stack != 0 && stack_size != 0 { stack + stack_size } else { stack } as usize;
    if exit_signal == 0 && flags & CLONE_THREAD == 0 {
        // No signal and not a thread: the reference leaves no waitable child.
        return DETACHED_PID;
    }
    crate::task::fork(
        flags,
        exit_signal as i32,
        newsp,
        parent_tid as usize,
        child_tid as usize,
        tls,
    )
}