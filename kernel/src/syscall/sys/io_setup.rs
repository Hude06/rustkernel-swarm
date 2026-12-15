//! io_setup(2), x86-64 syscall 206. Linux: https://man7.org/linux/man-pages/man3/io_setup.3.html
//!
//! Creates an AIO context and stores its id (non-zero) at *ctx. max 0 is -EINVAL.

use crate::aio;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let max = args.a0 as u32;
    let ctxp = args.a1 as usize;
    if max == 0 {
        return -EINVAL;
    }
    // The reference kernel allows only one live AIO context; a second
    // io_setup while one exists is -EINVAL.
    if aio::with(|ns| !ns.ctxs.is_empty()) {
        return -EINVAL;
    }
    let id = aio::with(|ns| {
        let id = ns.next;
        ns.next += 1;
        ns.ctxs.push(id);
        id
    });
    let bytes = id.to_ne_bytes();
    if uaccess::copy_to_user(ctxp, bytes.as_ptr(), 4) != 0 {
        return -EFAULT;
    }
    0
}
