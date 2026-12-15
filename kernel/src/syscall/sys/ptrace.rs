//! ptrace(2), x86-64 syscall 101. Linux: https://man7.org/linux/man-pages/man2/ptrace.2.html
//!
//! TRACEME (0) marks the process traceable and succeeds the first time; a
//! second TRACEME is -EPERM (already traced). The process has no tracer, so
//! any other request is -ESRCH, as the reference kernel reports.

use crate::syscall::{errno::*, Args};

const PTRACE_TRACEME: usize = 0;

pub fn call(args: &Args) -> isize {
    let request = args.a0;
    if request == PTRACE_TRACEME {
        let already = crate::proc::with(|p| {
            let t = p.traced;
            p.traced = true;
            t
        });
        if already {
            return -EPERM;
        }
        return 0;
    }
    -ESRCH
}
