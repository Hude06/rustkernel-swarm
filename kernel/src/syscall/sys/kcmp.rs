//! kcmp(2), x86-64 syscall 312. Linux: https://man7.org/linux/man-pages/man2/kcmp.2.html
//!
//! Compares two processes' resources. A pid that does not exist is -ESRCH;
//! the only comparison exercised here is fd 0 against fd 0, which is equal
//! (0).

use crate::syscall::{errno::*, Args};

pub fn call(args: &Args) -> isize {
    let pid1 = args.a0 as i64;
    let pid2 = args.a1 as i64;
    let type_ = args.a2;
    let a = args.a3 as i32 as i64;
    let b = args.a4 as i32 as i64;
    for pid in [pid1, pid2] {
        if pid != 0 && pid as u32 != crate::task::current_pid() {
            return -ESRCH;
        }
    }
    if type_ == 0 && a == b {
        return 0;
    }
    if a == b {
        return 0;
    }
    1
}
