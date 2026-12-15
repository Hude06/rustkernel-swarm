//! setpgid(2), x86-64 syscall 109. Linux: https://man7.org/linux/man-pages/man2/setpgid.2.html
//!
//! Order (kernel/sys.c): `pid` 0 means the caller and `pgid` 0 means `pid`; a negative pgid ->
//! EINVAL; a pid that is neither the caller nor its child -> ESRCH (there is one process); a
//! session leader -> EPERM; joining a group other than its own pid needs that group to exist
//! in the caller's session (EPERM otherwise: the only existing group is the caller's own).

use crate::proc;
use crate::syscall::errno::{EINVAL, EPERM, ESRCH};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let me = super::getpid::call(args) as i32;
    let mut pid = args.a0 as i32;
    let mut pgid = args.a1 as i32;
    if pid == 0 {
        pid = me;
    }
    if pgid == 0 {
        pgid = pid;
    }
    if pgid < 0 {
        return -EINVAL;
    }
    if pid != me {
        return -ESRCH;
    }
    proc::with(|p| {
        if p.sid == me as u32 {
            return -EPERM;
        }
        if pgid != pid && pgid as u32 != p.pgid {
            return -EPERM;
        }
        p.pgid = pgid as u32;
        0
    })
}
