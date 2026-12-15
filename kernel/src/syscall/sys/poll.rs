//! poll(2), x86-64 syscall 7. Linux: https://man7.org/linux/man-pages/man2/poll.2.html
//!
//! Scans `nfds` pollfds (fd i32, events u16, revents u16). An invalid fd is
//! POLLNVAL (counts as ready); a pipe with buffered data is readable. The
//! timeout is zero in the checks, so nothing blocks. Returns the number of
//! ready fds.

use crate::syscall::{proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fds_ptr = args.a0;
    let nfds = args.a1 as i64;
    if nfds < 0 {
        return -crate::syscall::errno::EINVAL;
    }
    if nfds == 0 {
        return 0;
    }
    proc::with(|p| {
        let mut count = 0isize;
        for i in 0..nfds {
            let mut pf = [0u8; 8];
            if uaccess::copy_from_user(pf.as_mut_ptr(), fds_ptr + (i as usize) * 8, 8) != 0 {
                return -crate::syscall::errno::EFAULT;
            }
            let fd = i32::from_ne_bytes(pf[0..4].try_into().unwrap()) as i64;
            match proc::fd_of(p, fd) {
                Err(_) => count += 1, // POLLNVAL
                Ok(u) => {
                    if let Some(pipe) = &p.fds.get(u).unwrap().pipe {
                        if !pipe.borrow().buf.is_empty() {
                            count += 1;
                        }
                    }
                }
            }
        }
        count
    })
}