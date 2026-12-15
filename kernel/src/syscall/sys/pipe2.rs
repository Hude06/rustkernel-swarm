//! pipe2(2), x86-64 syscall 293. Linux: https://man7.org/linux/man-pages/man2/pipe2.2.html


use crate::fs::vfs::{Pipe, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let ptr = args.a0;
    let flags = args.a1 as u32;
    if ptr == 0 {
        // Linux's pipe(NULL) is EFAULT; the reference agrees.
        return -EFAULT;
    }
    if flags & !(O_NONBLOCK | O_CLOEXEC) != 0 {
        return -EINVAL;
    }
    let (rf, wf) = Pipe::new_pair(flags);
    let (r, w) = proc::with(|p| {
        let r = p.fds.insert(rf);
        let w = p.fds.insert(wf);
        (r, w)
    });
    let fds: [i32; 2] = [r as i32, w as i32];
    let wr = uaccess::copy_to_user(ptr, fds.as_ptr() as *const u8, 8);
    if wr != 0 {
        proc::with(|p| {
            p.fds.close(r);
            p.fds.close(w);
        });
        return wr;
    }
    0
}