//! waitid(2), x86-64 syscall 247. Linux: https://man7.org/linux/man-pages/man2/waitid.2.html
//!
//! Waits for a child and fills a siginfo. Options of 0 are EINVAL; an
//! idtype other than P_PID(1) is ECHILD. On success the child pid, uid 0 and
//! exit status are written to the siginfo (si_pid@16, si_uid@20, si_status@24).

use crate::syscall::{errno::*, Args};
use crate::uaccess;

const P_PID: i64 = 1;

pub fn call(args: &Args) -> isize {
    let idtype = args.a0 as i64;
    let id = args.a1 as i64;
    let infop = args.a2;
    let options = args.a3 as u32;
    if options == 0 {
        return -EINVAL;
    }
    if idtype != P_PID {
        return -ECHILD;
    }
    // wait4 writes the raw status (i32) through the user pointer; reuse the
    // siginfo buffer for it, then read the status back before overwriting.
    let w = crate::task::wait4(id, infop, 0, 0);
    if w <= 0 {
        return w;
    }
    let mut sb = [0u8; 4];
    if uaccess::copy_from_user(sb.as_mut_ptr(), infop, 4) != 0 {
        return -EFAULT;
    }
    let status = i32::from_ne_bytes(sb);
    // siginfo: si_pid (i64) @16, si_uid (u32) @20, si_status (i64) @24.
    // si_status is the exit code (WEXITSTATUS), not the raw wait status.
    let mut si = [0u8; 32];
    si[16..24].copy_from_slice(&(w as i64).to_ne_bytes());
    si[24..32].copy_from_slice(&(((status >> 8) & 0xff) as i64).to_ne_bytes());
    let r = uaccess::copy_to_user(infop, si.as_ptr(), 32);
    if r != 0 {
        return r;
    }
    0
}
