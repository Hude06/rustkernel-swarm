//! setfsgid(2), x86-64 syscall 123. Linux: https://man7.org/linux/man-pages/man2/setfsgid.2.html
//!
//! `gid == (gid_t)-1` returns the current fsgid without changing it. Otherwise, with
//! CAP_SETGID (egid 0) or when `gid` is the saved or effective gid, the fsgid becomes
//! `gid`; the previous fsgid is returned either way.

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let gid = args.a0 as u32;
    proc::with(|p| {
        let c = &mut p.cred;
        if gid == u32::MAX {
            return c.fsgid as isize;
        }
        let old = c.fsgid;
        if c.privileged() || gid == c.sgid || gid == c.egid {
            c.fsgid = gid;
        }
        old as isize
    })
}
