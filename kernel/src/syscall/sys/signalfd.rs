//! signalfd(2), x86-64 syscall 282. Linux: https://man7.org/linux/man-pages/man2/signalfd.2.html
//!
//! Creates a fd that reports signals from `mask` as siginfo records. `size`
//! must be sizeof(sigset_t) = 8. fd < 0 creates; fd >= 0 updates the mask of
//! an existing signalfd.

use crate::fs::vfs::{self, Special, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

/// The shared body of signalfd(2) and signalfd4(2).
pub fn signalfd(dirfd: i64, mask_ptr: usize, size: usize, flags: u32) -> isize {
    if size != 8 {
        return -EINVAL;
    }
    if flags & !(O_CLOEXEC | O_NONBLOCK) != 0 {
        return -EINVAL;
    }
    let mut mask = [0u8; 8];
    let r = uaccess::copy_from_user(mask.as_mut_ptr(), mask_ptr, 8);
    if r != 0 {
        return r;
    }
    let mask = u64::from_le_bytes(mask);
    proc::with(|p| -> isize {
        if dirfd == -1 {
            let of = vfs::OpenFile::special_of(Special::SignalFd { mask }, flags);
            return p.fds.insert(of) as isize;
        }
        if dirfd < -1 {
            return -EBADF;
        }
        let u = match proc::fd_of(p, dirfd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let of = p.fds.get(u).unwrap();
        if let Some(s) = of.special.clone() {
            let mut sb = s.borrow_mut();
            if let Special::SignalFd { mask: m } = &mut *sb {
                *m = mask;
                return dirfd as isize;
            }
        }
        -EINVAL
    })
}

pub fn call(args: &Args) -> isize {
    signalfd(args.a0 as i64, args.a1, args.a2, args.a3 as u32)
}
