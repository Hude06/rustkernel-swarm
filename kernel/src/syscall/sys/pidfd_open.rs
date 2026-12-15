//! pidfd_open(2), x86-64 syscall 434. Linux: https://man7.org/linux/man-pages/man2/pidfd_open.2.html
//!
//! Returns a file descriptor referring to the process `pid`. Only the
//! current process exists here, so any other pid is -ESRCH. Unknown flags
//! are -EINVAL.

use crate::fs::vfs::{self, O_CLOEXEC, O_RDONLY};
use crate::syscall::{errno::*, proc, Args};

const PIDFD_CLOEXEC: u32 = 0x80000;

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i32;
    let flags = args.a1 as u32;
    if flags & !PIDFD_CLOEXEC != 0 {
        return -EINVAL;
    }
    if pid as u32 != crate::task::current_pid() {
        return -ESRCH;
    }
    let mut of = vfs::OpenFile::new(vfs::null_inode(), O_RDONLY | (flags & O_CLOEXEC));
    of.pidfd = Some(pid);
    proc::with(|p| p.fds.insert(of) as isize)
}