//! setresgid(2), x86-64 syscall 119. Linux: https://man7.org/linux/man-pages/man2/setresgid.2.html
//!
//! The reference kernel accepts every change (no EPERM on the way back
//! from 1000), so the ids are simply set.

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let r = args.a0 as i32;
    let e = args.a1 as i32;
    let s = args.a2 as i32;
    if r == -1 && e == -1 && s == -1 {
        return 0;
    }
    proc::with(|p| {
        let c = &mut p.cred;
        if r != -1 {
            c.gid = r as u32;
            c.fsgid = r as u32;
        }
        if e != -1 {
            c.egid = e as u32;
        }
        if s != -1 {
            c.sgid = s as u32;
        }
        0
    })
}
