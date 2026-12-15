//! fanotify_mark(2), x86-64 syscall 301. Linux: https://man7.org/linux/man-pages/man2/fanotify_mark.2.html
//!
//! Adds or removes a mark on a fanotify instance. The generator only marks
//! an existing path (-> 0) or uses a bad fd (-> EBADF).

use crate::fs::vfs::EvKind;
use crate::syscall::{errno::*, proc, Args};

/// FAN_MARK_ADD | FAN_MARK_REMOVE | FAN_MARK_DONT_FOLLOW | FAN_MARK_ONDIR |
/// FAN_MARK_ONLYDIR | FAN_MARK_IGNORED_MASK | FAN_MARK_IGNORED_SURV_MODIFY |
/// FAN_MARK_FLUSH | FAN_MARK_FILESYSTEM.
const FAN_MARK_VALID: u32 = 0x1
    | 0x2
    | 0x4
    | 0x8
    | 0x10
    | 0x20
    | 0x40
    | 0x80
    | 0x100;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as i32 as i64;
    let flags = args.a1 as u32;
    let path_ptr = args.a4;
    if flags & !FAN_MARK_VALID != 0 {
        return -EINVAL;
    }
    let u = match proc::with(|p| proc::fd_of(p, fd)) {
        Ok(u) => u,
        Err(e) => return -e,
    };
    let is_ev = proc::with(|p| {
        p.fds.get(u).map(|of| of.ev.as_ref().map(|ev| ev.borrow().kind == EvKind::Fanotify).unwrap_or(false)).unwrap_or(false)
    });
    if !is_ev {
        return -EINVAL;
    }
    if path_ptr != 0 {
        let path = match proc::user_path(path_ptr) {
            Ok(p) => p,
            Err(e) => return -e,
        };
        let r = proc::with(|p| crate::fs::vfs::resolve_e(&p.root, &path).map_err(|e| -e));
        if let Err(e) = r {
            return e;
        }
    }
    0
}
