//! move_pages(2), x86-64 syscall 279. Linux: https://man7.org/linux/man-pages/man2/move_pages.2.html
//!
//! Reference behaviour (probed): a valid pid reports ENODEV (pages cannot be
//! moved on this VM) and leaves the status array untouched; any other pid is
//! ESRCH.

use crate::syscall::{errno::*, Args};
use crate::task;

fn pid_ok(pid: i64) -> bool {
    pid == task::current_pid() as i64 || pid == 0 || pid == -1
}

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    if !pid_ok(pid) {
        return -ESRCH;
    }
    -ENODEV
}
