//! setuid(2), x86-64 syscall 105. Linux: https://man7.org/linux/man-pages/man2/setuid.2.html
//!
//! `uid == -1` -> EINVAL. With CAP_SETUID (euid 0) the real, effective, saved and filesystem
//! uids all become `uid`; otherwise `uid` must be the real or saved uid (EPERM) and only the
//! effective and filesystem uids change.

use crate::proc;
use crate::syscall::errno::{EINVAL, EPERM};
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let uid = args.a0 as u32;
    if uid == u32::MAX {
        return -EINVAL;
    }
    proc::with(|p| {
        let c = &mut p.cred;
        if c.privileged() {
            c.uid = uid;
            c.suid = uid;
        } else if uid != c.uid && uid != c.suid {
            return -EPERM;
        }
        c.euid = uid;
        c.fsuid = uid;
        0
    })
}
