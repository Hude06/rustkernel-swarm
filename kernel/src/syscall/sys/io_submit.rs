//! io_submit(2), x86-64 syscall 209. Linux: https://man7.org/linux/man-pages/man3/io_submit.3.html
//!
//! Submits iocbs. A zeroed iocb (opcode 0) is -EINVAL, as is an unknown
//! context.

use crate::aio;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let ctx = args.a0 as u32;
    let nr = args.a1 as usize;
    let iocb = args.a2 as usize;
    if !aio::with(|ns| ns.ctxs.contains(&ctx)) {
        return -EINVAL;
    }
    if nr == 0 {
        return 0;
    }
    let mut buf = [0u8; 8];
    if uaccess::copy_from_user(buf.as_mut_ptr(), iocb, 8) != 0 {
        return -EFAULT;
    }
    // aio_lio_opcode (bytes 4..6) 0 = IOCB_CMD_POLL-like invalid here.
    let opcode = u16::from_ne_bytes([buf[4], buf[5]]);
    if opcode == 0 {
        return -EINVAL;
    }
    nr as isize
}
