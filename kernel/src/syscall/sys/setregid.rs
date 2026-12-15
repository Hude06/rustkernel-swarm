//! setregid(2), x86-64 syscall 114. Linux: https://man7.org/linux/man-pages/man2/setregid.2.html

use crate::proc;
use crate::syscall::Args;

pub fn call(args: &Args) -> isize {
    let r = args.a0 as i32;
    let e = args.a1 as i32;
    proc::with(|p| {
        let c = &mut p.cred;
        if r != -1 {
            c.gid = r as u32;
            c.fsgid = r as u32;
        }
        if e != -1 {
            c.egid = e as u32;
        }
        0
    })
}
