//! migrate_pages(2), x86-64 syscall 256. Linux: https://man7.org/linux/man-pages/man2/migrate_pages.2.html
//!
//! Reference behaviour (probed): the calling pid migrates successfully (0);
//! any other pid is ESRCH. There is no NUMA balancing yet.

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
    0
}
