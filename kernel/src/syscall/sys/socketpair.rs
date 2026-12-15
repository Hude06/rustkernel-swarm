//! socketpair(2), x86-64 syscall 53. Linux: https://man7.org/linux/man-pages/man2/socketpair.2.html
//! AF_UNIX only. The user pointer is validated first (a NULL `sv` answers
//! EFAULT even for a bad domain, as the reference does).

use crate::fs::socket::{self, SOCK_STREAM};
use crate::fs::vfs::{O_CLOEXEC, O_RDWR, OpenFile};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let domain = args.a0 as u32;
    let stype = args.a1 as u32;
    let protocol = args.a2 as u32;
    let us = args.a3;
    // Pointer first: (99, STREAM, 0, NULL) answers EFAULT, not EAFNOSUPPORT.
    let fds: [i32; 2] = [0; 2];
    let wr = uaccess::copy_to_user(us, fds.as_ptr() as *const u8, 8);
    if wr != 0 {
        return wr;
    }
    if domain != socket::AF_UNIX {
        return -EAFNOSUPPORT;
    }
    if protocol != 0 {
        return -EPROTONOSUPPORT;
    }
    if stype != SOCK_STREAM && stype != 2 {
        return -EINVAL;
    }
    let flags = O_RDWR | if stype & socket::SOCK_CLOEXEC != 0 { O_CLOEXEC } else { 0 };
    let a = socket::shared(socket::AF_UNIX, stype & !socket::SOCK_CLOEXEC);
    let b = socket::shared(socket::AF_UNIX, stype & !socket::SOCK_CLOEXEC);
    a.borrow_mut().peer = Some(b.clone());
    b.borrow_mut().peer = Some(a.clone());
    let (fa, fb) = proc::with(|p| {
        let fa = p.fds.insert(OpenFile::sock_of(a, flags));
        let fb = p.fds.insert(OpenFile::sock_of(b, flags));
        (fa, fb)
    });
    let out: [i32; 2] = [fa as i32, fb as i32];
    let wr = uaccess::copy_to_user(us, out.as_ptr() as *const u8, 8);
    if wr != 0 {
        proc::with(|p| {
            p.fds.close(fa);
            p.fds.close(fb);
        });
        return wr;
    }
    0
}
