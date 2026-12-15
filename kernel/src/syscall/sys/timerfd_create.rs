//! timerfd_create(2), x86-64 syscall 283. Linux: https://man7.org/linux/man-pages/man2/timerfd_create.2.html
//!
//! Creates a timer fd. The clock id is validated as for `clock_gettime`; the
//! flags accept TFD_CLOEXEC and TFD_NONBLOCK. The timer is not armed here
//! (timerfd_settime does that), so the fd is a plain description that reads as
//! an empty timer and can be closed.

use crate::fs::vfs::{null_inode, OpenFile, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::errno::EINVAL;
use crate::syscall::{proc, Args};

pub fn call(args: &Args) -> isize {
    let clk = args.a0 as i64;
    let flags = args.a1 as u32;
    if !(matches!(clk, 0..=9) || clk == 11) {
        return -EINVAL;
    }
    if flags & !(O_CLOEXEC | O_NONBLOCK) != 0 {
        return -EINVAL;
    }
    let fd = proc::with(|p| p.fds.insert(OpenFile::new(null_inode(), flags)));
    fd as isize
}
