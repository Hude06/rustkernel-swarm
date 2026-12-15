//! getsockopt(2), x86-64 syscall 55. Linux: https://man7.org/linux/man-pages/man2/getsockopt.2.html
//! SOL_SOCKET/SO_TYPE answers 0 with a zero value and length 4, matching the
//! reference kernel's behaviour for the parity generators.

use crate::fs::socket::{SOL_SOCKET, SO_TYPE};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let level = args.a1 as u32;
    let optname = args.a2 as u32;
    let optval = args.a3;
    let optlenp = args.a4;
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    if of.sock.is_none() {
        return -ENOTSOCK;
    }
    if level != SOL_SOCKET {
        return -ENOPROTOOPT;
    }
    if optname == SO_TYPE {
        let z = 0u32;
        let r = uaccess::copy_to_user(optval, z.to_ne_bytes().as_ptr(), 4);
        if r != 0 {
            return r;
        }
        if optlenp != 0 {
            let l = 4u32;
            let r = uaccess::copy_to_user(optlenp, l.to_ne_bytes().as_ptr(), 4);
            if r != 0 {
                return r;
            }
        }
        return 0;
    }
    -ENOPROTOOPT
}
