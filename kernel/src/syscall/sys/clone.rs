//! clone(2), x86-64 syscall 56. Linux: https://man7.org/linux/man-pages/man2/clone.2.html
//!
//! x86-64 argument order: flags, newsp, parent_tid, child_tid, tls. Process
//! creation (fork-like clones, as glibc's fork() issues) and threads
//! (CLONE_VM|CLONE_THREAD, as glibc's pthread_create issues) are supported.

use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u64;
    crate::task::fork(flags, (flags & 0xff) as i32, args.a1, args.a2, args.a3, args.a4 as u64)
}
