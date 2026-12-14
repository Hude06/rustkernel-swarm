//! pipe2(2), x86-64 syscall 293. Linux: https://man7.org/linux/man-pages/man2/pipe2.2.html

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::fs::vfs::{Pipe, O_CLOEXEC, O_NONBLOCK, OpenFile};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let ptr = args.a0;
    let flags = args.a1 as u32;
    if flags & !(O_NONBLOCK | O_CLOEXEC) != 0 {
        return -EINVAL;
    }
    let pipe = Rc::new(RefCell::new(Pipe { buf: Vec::new(), readers: 1 }));
    let (r, w) = proc::with(|p| {
        let r = p.fds.insert(OpenFile::pipe_read(pipe.clone(), flags));
        let w = p.fds.insert(OpenFile::pipe_write(pipe, flags));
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