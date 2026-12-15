//! futimesat/utime/utimes shared helper: set a file's atime/mtime.

use crate::fs::vfs;
use crate::fs::vfs::InodeRef;
use crate::syscall::at;
use crate::syscall::errno::EFAULT;
use crate::syscall::{proc, Args};
use crate::uaccess;

/// A monotonic counter scaled like clock_gettime's, for the NULL-times case.
static mut CNT: u64 = 0;
fn now() -> (i64, i64) {
    // SAFETY: single-threaded kernel.
    unsafe { CNT += 1 };
    let t = unsafe { CNT };
    ((t / 1_000_000) as i64, ((t % 1_000_000) * 1000) as i64)
}

/// utime(2)'s struct utimbuf holds two bare time_t seconds (no sub-second
/// part), so atime/mtime get nsec 0.
pub fn set_times_utimbuf(dirfd: i64, path_ptr: usize, tv_ptr: usize) -> Result<(), isize> {
    let (atime, mtime) = if tv_ptr != 0 {
        let mut tv = [0i64; 4];
        if uaccess::copy_from_user_typed(&mut tv, tv_ptr) != 0 {
            return Err(EFAULT);
        }
        ((tv[0], 0), (tv[1], 0))
    } else {
        let t = now();
        (t, t)
    };
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        let inode: InodeRef = vfs::resolve_noFollow(&p.root, &full, false)?;
        let mut i = inode.borrow_mut();
        i.atime = atime;
        i.mtime = mtime;
        Ok(())
    })
}

/// Set the atime/mtime of (`dirfd`, `path_ptr`) from the two timevals at
/// `tv_ptr` (actime, then modtime). `tv_ptr == 0` stamps the current time.
/// `nofollow` leaves a final symlink alone (lutimes style).
pub fn set_times(dirfd: i64, path_ptr: usize, tv_ptr: usize, nofollow: bool) -> Result<(), isize> {
    let (atime, mtime) = if tv_ptr != 0 {
        let mut tv = [0i64; 4];
        if uaccess::copy_from_user_typed(&mut tv, tv_ptr) != 0 {
            return Err(EFAULT);
        }
        ((tv[0], tv[1] * 1000), (tv[2], tv[3] * 1000))
    } else {
        let t = now();
        (t, t)
    };
    let path = at::user_path(path_ptr)?;
    proc::with(|p| {
        let full = at::abs_path(p, dirfd, &path)?;
        let inode: InodeRef = vfs::resolve_noFollow(&p.root, &full, nofollow)?;
        let mut i = inode.borrow_mut();
        i.atime = atime;
        i.mtime = mtime;
        Ok(())
    })
}