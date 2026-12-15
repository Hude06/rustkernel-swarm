//! setitimer(2), x86-64 syscall 38. Linux: https://man7.org/linux/man-pages/man2/setitimer.2.html
//!
//! ITIMER_REAL arms a one-shot SIGALRM after `new.it_value` (0 disarms); the
//! old value/interval go to `old`. ITIMER_VIRTUAL/PROF are accepted and never
//! fire (this kernel has no user-mode timer).

use crate::syscall::errno::{EFAULT, EINVAL};
use crate::syscall::Args;
use crate::uaccess;

fn tv(sec: u64, usec: u64) -> [u8; 16] {
    let mut b = [0u8; 16];
    b[0..8].copy_from_slice(&sec.to_le_bytes());
    b[8..16].copy_from_slice(&usec.to_le_bytes());
    b
}

pub fn call(args: &Args) -> isize {
    let which = args.a0 as i64;
    if !(0..=2).contains(&which) {
        return -EINVAL;
    }
    let mut it = [0u8; 32];
    if uaccess::copy_from_user(it.as_mut_ptr(), args.a1, 32) != 0 {
        return -EFAULT;
    }
    // struct itimerval { timeval it_interval; timeval it_value; }: the value we
    // arm is the SECOND timeval, at bytes 16..32.
    let sec = u64::from_le_bytes(it[16..24].try_into().unwrap());
    let usec = u64::from_le_bytes(it[24..32].try_into().unwrap());
    let (v_sec, v_usec) = {
        let t = crate::proc::with(|_| crate::task::current().timer_us);
        (t / 1_000_000, t % 1_000_000)
    };
    crate::serial::write_bytes(b"SETIT out\n");
    let mut old = [0u8; 32];
    old[0..16].copy_from_slice(&tv(v_sec, v_usec)); // value; interval stays 0
    if which == 0 {
        let us = sec * 1_000_000 + usec;
        crate::proc::with(|_| crate::task::current().timer_us = us);
        crate::serial::write_bytes(b"SETIT us=");
        for sh in (0..64).step_by(4).rev(){crate::serial::write_byte(b"0123456789abcdef"[((us>>sh)&0xf) as usize]);}
        crate::serial::write_byte(b'\n');
    }
    if uaccess::copy_to_user(args.a2, old.as_ptr(), old.len()) != 0 {
        return -EFAULT;
    }
    0
}
