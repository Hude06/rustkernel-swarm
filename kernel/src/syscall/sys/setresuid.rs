//! setresuid(2), x86-64 syscall 117. Linux: https://man7.org/linux/man-pages/man2/setresuid.2.html
//!
//! -1 leaves an id unchanged. With CAP_SETUID (euid 0) any id may be set;
//! otherwise each new id must be one of the old real, saved or effective
//! uid (the reference kernel gives EPERM when dropping out of 1000 back to
//! 0 without the capability).

use crate::proc;
use crate::syscall::errno::EPERM;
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
        if !c.privileged() {
            for &v in &[r, e, s] {
                if v != -1 && v != c.uid as i32 && v != c.suid as i32 && v != c.euid as i32 {
                    return -EPERM;
                }
            }
        }
        if r != -1 {
            c.uid = r as u32;
            c.fsuid = r as u32;
        }
        if e != -1 {
            c.euid = e as u32;
        }
        if s != -1 {
            c.suid = s as u32;
        }
        0
    })
}
