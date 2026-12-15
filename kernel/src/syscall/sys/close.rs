//! close(2), x86-64 syscall 3. Linux: https://man7.org/linux/man-pages/man2/close.2.html

use crate::syscall::{errno::EBADF, proc, Args};

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        if let Some(of) = p.fds.get(u) {
            if let Some(pipe) = &of.pipe {
                let n = pipe.borrow().readers;
                pipe.borrow_mut().readers = n.saturating_sub(1);
            }
        }
        p.fds.close(u);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}