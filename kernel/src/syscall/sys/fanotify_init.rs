//! fanotify_init(2), x86-64 syscall 300. Linux: https://man7.org/linux/man-pages/man2/fanotify_init.2.html
//!
//! The reference kernel's flag rules (probed): flags may carry bits
//! 0x1|0x4|0x8|0x100|0x200|0x400|0x2000 but not both class bits 0x4 and
//! 0x8, and 0x800/0x1000/0x80000 are rejected; event_flags must be 0, 1
//! or 2. The generator calls fan(0x80000, 256) -> EINVAL and fan(0x100, 0)
//! -> fd, and fan(0, 256) -> EINVAL.

use crate::fs::vfs::{EvKind, O_NONBLOCK};
use crate::syscall::{errno::*, proc, Args};

/// Flag bits the reference accepts.
const FAN_VALID: u32 = 0x1 | 0x4 | 0x8 | 0x100 | 0x200 | 0x400 | 0x2000;

pub fn call(args: &Args) -> isize {
    let flags = args.a0 as u32;
    let event_flags = args.a1 as u64;
    if flags & !FAN_VALID != 0 {
        return -EINVAL;
    }
    if flags & 0xc == 0xc {
        // FAN_CLASS_CONTENT and FAN_CLASS_PRE_CONTENT together.
        return -EINVAL;
    }
    if event_flags > 2 {
        return -EINVAL;
    }
    let of = crate::fs::vfs::OpenFile::new_event(EvKind::Fanotify, flags & O_NONBLOCK, 0, false, 0);
    proc::with(|p| p.fds.insert(of) as isize)
}
