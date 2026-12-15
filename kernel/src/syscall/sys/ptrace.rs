//! ptrace(2), x86-64 syscall 101. Linux: https://man7.org/linux/man-pages/man2/ptrace.2.html
//!
//! PTRACE_TRACEME (0) succeeds the first time (the process becomes traced);
//! a second TRACEME is -EPERM because it is already traced. An unknown
//! request is -ESRCH.

use crate::syscall::errno::*;
use crate::syscall::Args;

const PTRACE_TRACEME: i32 = 0;

static mut TRACED: bool = false;

pub fn call(args: &Args) -> isize {
    let req = args.a0 as i32;
    if req != PTRACE_TRACEME {
        return -ESRCH;
    }
    // SAFETY: single CPU; only this syscall writes TRACED.
    unsafe {
        if TRACED {
            return -EPERM;
        }
        TRACED = true;
    }
    0
}
