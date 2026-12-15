//! clone(2), x86-64 syscall 56. Linux: https://man7.org/linux/man-pages/man2/clone.2.html
//!
//! x86-64 argument order: flags, newsp, parent_tid, child_tid, tls. Only
//! process creation (fork-like clones, as glibc's fork() issues) is
//! supported; threads (CLONE_THREAD) are refused with EINVAL for now.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u64;
    // clone(2) carries the exit signal in the low flag bits.
    crate::task::fork(flags, args.a1, args.a2, args.a3, args.a4 as u64, flags & 0xff)
}
