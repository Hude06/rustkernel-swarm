//! setgid(2), x86-64 syscall 106. Linux: https://man7.org/linux/man-pages/man2/setgid.2.html
//!
//! `gid == -1` -> EINVAL. With CAP_SETGID (euid 0) the real, effective, saved and filesystem
//! gids all become `gid`; otherwise `gid` must be the real or saved gid (EPERM) and only the
//! effective and filesystem gids change.

use crate::proc;
use crate::syscall::errno::{EINVAL, EPERM};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let gid = args.a0 as u32;
    if gid == u32::MAX {
        return -EINVAL;
    }
    proc::with(|p| {
        let c = &mut p.cred;
        if c.privileged() {
            c.gid = gid;
            c.sgid = gid;
        } else if gid != c.gid && gid != c.sgid {
            return -EPERM;
        }
        c.egid = gid;
        c.fsgid = gid;
        0
    })
}
