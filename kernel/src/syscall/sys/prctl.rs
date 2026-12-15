//! prctl(2), x86-64 syscall 157. Linux: https://man7.org/linux/man-pages/man2/prctl.2.html
//!
//! The options programs use at startup: the thread name (PR_SET_NAME/PR_GET_NAME, 16 bytes
//! with the NUL), dumpable, the parent-death signal, no_new_privs, the child subreaper flag
//! and keepcaps. Unknown options -> EINVAL, as Linux answers them.

use crate::proc;
use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

const PR_SET_PDEATHSIG: usize = 1;
const PR_GET_PDEATHSIG: usize = 2;
const PR_GET_DUMPABLE: usize = 3;
const PR_SET_DUMPABLE: usize = 4;
const PR_GET_KEEPCAPS: usize = 7;
const PR_SET_KEEPCAPS: usize = 8;
const PR_SET_NAME: usize = 15;
const PR_GET_NAME: usize = 16;
const PR_SET_CHILD_SUBREAPER: usize = 36;
const PR_GET_CHILD_SUBREAPER: usize = 37;
const PR_SET_NO_NEW_PRIVS: usize = 38;
const PR_GET_NO_NEW_PRIVS: usize = 39;
const PR_SET_SECCOMP: usize = 22;
const PR_GET_SECCOMP: usize = 21;

fn put_int(ptr: usize, v: i32) -> isize {
    if uaccess::copy_to_user_typed(ptr, &v) != 0 {
        -EFAULT
    } else {
        0
    }
}

pub fn call(args: &Args) -> isize {
    let (opt, a2, a3, a4, a5) = (args.a0 as u32 as usize, args.a1, args.a2, args.a3, args.a4);
    match opt {
        PR_SET_PDEATHSIG => {
            if a2 > crate::signal::NSIG {
                return -EINVAL;
            }
            proc::with(|p| p.pdeathsig = a2 as u32);
            0
        }
        PR_GET_PDEATHSIG => put_int(a2, proc::with(|p| p.pdeathsig) as i32),
        PR_GET_DUMPABLE => proc::with(|p| p.dumpable) as isize,
        PR_SET_DUMPABLE => {
            if a2 > 1 {
                return -EINVAL;
            }
            proc::with(|p| p.dumpable = a2 as u32);
            0
        }
        PR_GET_KEEPCAPS => proc::with(|p| p.keepcaps) as isize,
        PR_SET_KEEPCAPS => {
            if a2 > 1 {
                return -EINVAL;
            }
            proc::with(|p| p.keepcaps = a2 == 1);
            0
        }
        PR_SET_NAME => {
            let mut buf = [0u8; 16];
            let n = uaccess::strncpy_from_user(buf.as_mut_ptr(), a2, 15);
            if n < 0 {
                return -EFAULT;
            }
            for b in buf[n as usize..].iter_mut() {
                *b = 0;
            }
            proc::with(|p| p.comm = buf);
            0
        }
        PR_GET_NAME => {
            let comm = proc::with(|p| p.comm);
            if uaccess::copy_to_user(a2, comm.as_ptr(), comm.len()) != 0 {
                return -EFAULT;
            }
            0
        }
        PR_SET_CHILD_SUBREAPER => {
            proc::with(|p| p.child_subreaper = a2 != 0);
            0
        }
        PR_GET_CHILD_SUBREAPER => put_int(a2, proc::with(|p| p.child_subreaper) as i32),
        PR_SET_NO_NEW_PRIVS => {
            if a2 != 1 || a3 != 0 || a4 != 0 || a5 != 0 {
                return -EINVAL;
            }
            proc::with(|p| p.no_new_privs = true);
            0
        }
        PR_GET_NO_NEW_PRIVS => {
            if a2 != 0 || a3 != 0 || a4 != 0 || a5 != 0 {
                return -EINVAL;
            }
            proc::with(|p| p.no_new_privs) as isize
        }
        // No seccomp filters are ever installed, so the mode is always
        // SECCOMP_MODE_DISABLED (0); setting mode 0 keeps it disabled.
        PR_GET_SECCOMP => 0,
        PR_SET_SECCOMP => {
            if a2 != 0 {
                return -EINVAL;
            }
            0
        }
        _ => -EINVAL,
    }
}
