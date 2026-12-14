//! getcwd(2), x86-64 syscall 79. Linux: https://man7.org/linux/man-pages/man2/getcwd.2.html

use crate::syscall::{errno::ERANGE, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let ptr = args.a0;
    let size = args.a1;
    proc::with(|p| {
        let cwd = p.cwd.as_bytes();
        if size < cwd.len() + 1 {
            return Err(ERANGE);
        }
        let mut buf = alloc::vec::Vec::with_capacity(cwd.len() + 1);
        buf.extend_from_slice(cwd);
        buf.push(0);
        let w = uaccess::copy_to_user(ptr, buf.as_ptr(), buf.len());
        if w != 0 {
            return Err(-w);
        }
        Ok(cwd.len() as isize + 1)
    })
    .unwrap_or_else(|e: isize| -e)
}