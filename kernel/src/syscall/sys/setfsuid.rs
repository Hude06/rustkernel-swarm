//! setfsuid(2), x86-64 syscall 122. Linux: https://man7.org/linux/man-pages/man2/setfsuid.2.html
//!
//! `uid == (uid_t)-1` returns the current fsuid without changing it. Otherwise, with
//! CAP_SETUID (euid 0) or when `uid` is the saved or effective uid, the fsuid becomes
//! `uid`; the previous fsuid is returned either way.

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let uid = args.a0 as u32;
    proc::with(|p| {
        let c = &mut p.cred;
        if uid == u32::MAX {
            return c.fsuid as isize;
        }
        let old = c.fsuid;
        if c.privileged() || uid == c.suid || uid == c.euid {
            c.fsuid = uid;
        }
        old as isize
    })
}
