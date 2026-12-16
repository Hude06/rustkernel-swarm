//! write(2), x86-64 syscall 1. Linux: https://man7.org/linux/man-pages/man2/write.2.html
//!
//! Looks the fd up in the process table and writes through the VFS: console,
//! files (honouring O_APPEND) and the write end of a pipe. fd validity is
//! checked before count == 0, as Linux does.

use crate::fs::vfs::WriteFile;
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let ptr = args.a1;
    let count = args.a2;
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        if count == 0 {
            return 0;
        }
        let of = p.fds.get_mut(u).unwrap();
        let mut buf = alloc::vec![0u8; count.min(1 << 20)];
        let r = uaccess::copy_from_user(buf.as_mut_ptr(), ptr, count.min(1 << 20));
        if r != 0 {
            return r; // -EFAULT
        }
        match of.write(&buf) {
            Ok(k) => k as isize,
            // A ready signal ends the wait; SA_RESTART re-runs the syscall.
            Err(e) if e == EINTR => {
                if crate::signal::deliver::would_restart() {
                    crate::task::set_restart(1, *args);
                }
                -EINTR
            }
            Err(e) => -e,
        }
    })
}