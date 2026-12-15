//! utimensat(2), x86-64 syscall 280. Linux: https://man7.org/linux/man-pages/man2/utimensat.2.html
//!
//! Order (fs/utimes.c): copy in both timespecs (EFAULT); both UTIME_OMIT -> 0 with nothing
//! looked up; a NULL path with a real dirfd works on that fd (flags must be 0, EINVAL; bad fd
//! EBADF); otherwise flags other than AT_SYMLINK_NOFOLLOW/AT_EMPTY_PATH -> EINVAL and the path
//! is looked up (EFAULT, ENOENT, ENOTDIR, ELOOP); then a nanosecond field that is neither
//! UTIME_NOW, UTIME_OMIT nor in 0..1e9 -> EINVAL. The inode's atime/mtime are then updated:
//! UTIME_OMIT keeps the old value, UTIME_NOW stamps the current time, anything else sets the
//! given (sec, nsec).

use crate::fs::vfs::InodeRef;
use crate::syscall::errno::{EBADF, EFAULT, EINVAL};
use crate::syscall::{proc, Args};
use crate::uaccess;

const UTIME_NOW: i64 = (1 << 30) - 1;
const UTIME_OMIT: i64 = (1 << 30) - 2;
const AT_SYMLINK_NOFOLLOW: u32 = 0x100;
const AT_EMPTY_PATH: u32 = 0x1000;

fn nsec_valid(n: i64) -> bool {
    n == UTIME_NOW || n == UTIME_OMIT || (0..1_000_000_000).contains(&n)
}

/// A monotonic counter scaled like clock_gettime's, for UTIME_NOW.
static mut CNT: u64 = 0;
fn now() -> (i64, i64) {
    // SAFETY: single-threaded kernel.
    unsafe { CNT += 1 };
    let t = unsafe { CNT };
    ((t / 1_000_000) as i64, ((t % 1_000_000) * 1000) as i64)
}

fn apply(old: (i64, i64), sec: i64, nsec: i64) -> (i64, i64) {
    if nsec == UTIME_OMIT {
        old
    } else if nsec == UTIME_NOW {
        now()
    } else {
        (sec, nsec)
    }
}

pub fn call(args: &Args) -> isize {
    let (dirfd, path_ptr, times_ptr, flags) = (args.a0 as i32 as i64, args.a1, args.a2, args.a3 as u32);
    let mut ts = [0i64; 4];
    if times_ptr != 0 {
        if uaccess::copy_from_user_typed(&mut ts, times_ptr) != 0 {
            return -EFAULT;
        }
        if ts[1] == UTIME_OMIT && ts[3] == UTIME_OMIT {
            return 0;
        }
    }
    let target: Result<InodeRef, isize> = if path_ptr == 0 && dirfd != proc::AT_FDCWD {
        if flags != 0 {
            return -EINVAL;
        }
        proc::with(|p| {
            proc::fd_of(p, dirfd)
                .and_then(|fd| p.fds.get(fd).map(|of| of.inode.clone()).ok_or(EBADF))
        })
    } else {
        if flags & !(AT_SYMLINK_NOFOLLOW | AT_EMPTY_PATH) != 0 {
            return -EINVAL;
        }
        let path = match proc::user_path(path_ptr) {
            Ok(s) => s,
            Err(e) => return if e < 0 { e } else { -e },
        };
        proc::with(|p| {
            if path.is_empty() && flags & AT_EMPTY_PATH != 0 && dirfd != proc::AT_FDCWD {
                proc::fd_of(p, dirfd)
                    .and_then(|fd| p.fds.get(fd).map(|of| of.inode.clone()).ok_or(EBADF))
            } else {
                let path = if path.is_empty() && flags & AT_EMPTY_PATH != 0 { "." } else { path.as_str() };
                proc::lookup(p, dirfd, path, flags & AT_SYMLINK_NOFOLLOW != 0)
            }
        })
    };
    let inode = match target {
        Ok(i) => i,
        Err(e) => return -e,
    };
    if times_ptr != 0 && (!nsec_valid(ts[1]) || !nsec_valid(ts[3])) {
        return -EINVAL;
    }
    {
        let mut c = inode.borrow_mut();
        c.atime = apply(c.atime, ts[0], ts[1]);
        c.mtime = apply(c.mtime, ts[2], ts[3]);
    }
    0
}