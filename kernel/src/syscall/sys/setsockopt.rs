//! setsockopt(2), x86-64 syscall 54. Linux: https://man7.org/linux/man-pages/man2/setsockopt.2.html
//! SOL_SOCKET: SO_REUSEADDR is stored; anything else answers ENOPROTOOPT.

use crate::fs::socket::{SOL_SOCKET, SO_REUSEADDR};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let level = args.a1 as u32;
    let optname = args.a2 as u32;
    let optval = args.a3;
    let optlen = args.a4;
    let of = match proc::with(|p| p.fds.get(fd).cloned()) {
        Some(of) => of,
        None => return -EBADF,
    };
    let sk = match of.sock {
        Some(s) => s,
        None => return -ENOTSOCK,
    };
    if level != SOL_SOCKET {
        return -ENOPROTOOPT;
    }
    if optname == SO_REUSEADDR {
        if optlen < 4 {
            return -EINVAL;
        }
        let mut v = [0u8; 4];
        let r = uaccess::copy_from_user(v.as_mut_ptr(), optval, 4);
        if r != 0 {
            return r;
        }
        let val = u32::from_ne_bytes(v);
        sk.borrow_mut().reuseaddr = val != 0;
        return 0;
    }
    -ENOPROTOOPT
}
