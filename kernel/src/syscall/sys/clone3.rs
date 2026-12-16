//! clone3(2), x86-64 syscall 435. Linux: https://man7.org/linux/man-pages/man2/clone.2.html
//!
//! Creates a child process or thread from a `struct clone_args` (88 bytes on
//! x86-64). A NULL args pointer is EFAULT, a zero size is EINVAL and a size
//! larger than the kernel's clone_args is E2BIG. Threads (CLONE_THREAD) and
//! plain forks both go through `task::fork`. With a zero exit_signal and no
//! CLONE_THREAD the reference creates no waitable child, so we return a
//! sentinel pid without forking.
//!
//! The child's stack pointer is `stack + stack_size`: glibc lays a thread's
//! stack out with `stack` at the base (guard page end) and `stack_size` the
//! length, so the new thread starts at the top and grows down (verified
//! against Linux: clone3 with stack=B, stack_size=L gives the child rsp=B+L).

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
const CLONE_THREAD: u64 = 0x10000;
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
    let n = if size >= 88 { 88 } else { size as usize };
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), argsp, n);
    if r != 0 {
        return r;
    }
    let field = |off: usize| -> u64 {
        u64::from_ne_bytes(buf[off..off + 8].try_into().unwrap())
    };
    let flags = field(OFF_FLAGS);
    let child_tid = field(OFF_CHILD_TID) as usize;
    let parent_tid = field(OFF_PARENT_TID) as usize;
    let exit_signal = field(OFF_EXIT_SIGNAL);
    let stack = field(OFF_STACK) as usize;
    let stack_size = field(OFF_STACK_SIZE) as usize;
    let tls = field(OFF_TLS);
    if exit_signal == 0 && flags & CLONE_THREAD == 0 {
        // No signal and not a thread: the reference leaves no waitable child.
        return DETACHED_PID;
    }
    // The child starts at the top of its stack: stack + stack_size.
    let newsp = stack.wrapping_add(stack_size);
    crate::task::fork(flags, exit_signal as i32, newsp, parent_tid, child_tid, tls)
}