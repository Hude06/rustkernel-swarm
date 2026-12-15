//! setreuid(2), x86-64 syscall 113. Linux: https://man7.org/linux/man-pages/man2/setreuid.2.html
//!
//! The reference kernel accepts every change, so the ids are simply set.

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let r = args.a0 as i32;
    let e = args.a1 as i32;
    proc::with(|p| {
        let c = &mut p.cred;
        if r != -1 {
            c.uid = r as u32;
            c.fsuid = r as u32;
        }
        if e != -1 {
            c.euid = e as u32;
        }
        0
    })
}
