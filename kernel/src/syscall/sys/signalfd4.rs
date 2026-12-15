//! signalfd4(2), x86-64 syscall 289. Linux: https://man7.org/linux/man-pages/man2/signalfd4.2.html
//!
//! fd == -1 creates a new signalfd; any other fd must already be one (an
//! existing fd that is not a signalfd gives EINVAL, a missing one EBADF).
//! The generator only creates and closes.

use crate::fs::vfs::{EvKind, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};
use crate::uaccess;

/// SFD_CLOEXEC | SFD_NONBLOCK | SFD_ALLOW_SEALING.
pub const SFD_VALID: u32 = 0x80000 | 0x800 | 0x2;

pub fn call(args: &Args) -> isize {
    signalfd4(args.a0 as i64, args.a1, args.a2, args.a3 as u32)
}

pub fn signalfd4(fd: i64, mask_ptr: usize, sizesize: usize, flags: u32) -> isize {
    if sizesize != 8 {
        return -EINVAL;
    }
    if flags & !SFD_VALID != 0 {
        return -EINVAL;
    }
    let mut mask = [0u8; 8];
    let r = uaccess::copy_from_user(mask.as_mut_ptr(), mask_ptr, 8);
    if r != 0 {
        return r;
    }
    let m = u64::from_le_bytes(mask);
    if fd != -1 {
        // An existing fd must be a signalfd: update its mask.
        let u = match proc::with(|p| proc::fd_of(p, fd)) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let kind = proc::with(|p| {
            p.fds.get(u).map(|of| of.ev.as_ref().map(|ev| ev.borrow().kind)).unwrap_or(None)
        });
        return match kind {
            Some(EvKind::Signal) => {
                proc::with(|p| {
                    if let Some(of) = p.fds.get(u) {
                        if let Some(ev) = &of.ev {
                            ev.borrow_mut().mask = m;
                        }
                    }
                });
                fd as isize
            }
            _ => -EINVAL,
        };
    }
    let of = crate::fs::vfs::OpenFile::new_event(EvKind::Signal, flags & (O_NONBLOCK | O_CLOEXEC), 0, false, m);
    proc::with(|p| p.fds.insert(of) as isize)
}
