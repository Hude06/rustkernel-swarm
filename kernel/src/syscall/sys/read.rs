//! read(2), x86-64 syscall 0. Linux: https://man7.org/linux/man-pages/man2/read.2.html
//!
//! Order of checks (as Linux does them): fd validity, then the directory
//! check (EISDIR even for count 0), then count == 0 -> 0. The data is read
//! into a kernel buffer and only the bytes actually read are copied back, so
//! an empty file with a bad pointer still returns 0.

use crate::fs::vfs::{InodeKind, ReadFile};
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
        let of = p.fds.get(u).unwrap();
        if matches!(of.inode.borrow().kind, InodeKind::Dir) {
            return -EISDIR;
        }
        if count == 0 {
            return 0;
        }
        let mut buf = alloc::vec![0u8; count.min(1 << 20)];
        let of = p.fds.get_mut(u).unwrap();
        match of.read(&mut buf) {
            Ok(0) => 0,
            Ok(k) => {
                let w = uaccess::copy_to_user(ptr, buf.as_ptr(), k);
                if w != 0 {
                    // Linux leaves the offset untouched when the copy back fails.
                    p.fds.get_mut(u).unwrap().offset -= k;
                    w
                } else {
                    k as isize
                }
            }
            // A ready signal ends the wait; SA_RESTART re-runs the syscall
            // after the handler (rt_sigreturn re-dispatches it).
            Err(e) if e == EINTR => {
                if crate::signal::deliver::would_restart() {
                    crate::task::set_restart(0, *args);
                }
                -EINTR
            }
            Err(e) => -e,
        }
    })
}