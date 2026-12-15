//! name_to_handle_at(2), x86-64 syscall 303. Linux: https://man7.org/linux/man-pages/man2/name_to_handle_at.2.html
//!
//! The reference filesystem has no export operations, so a valid call answers
//! EINVAL (Linux's "file handles not supported"); the buffer-size, path and
//! flag errors are reported first, exactly as Linux orders them.

use crate::syscall::{errno::*, proc, Args};

/// AT_REMOVEDIR is the only flag Linux accepts here.
const AT_REMOVEDIR: u32 = 0x2000;
/// The smallest handle_bytes that is not an overflow (our handles are 8 bytes).
const HANDLE_MIN: u32 = 8;

pub fn call(args: &Args) -> isize {
    let dfd = args.a0 as i64;
    let name_ptr = args.a1;
    let handle_ptr = args.a2;
    let flags = args.a4 as u32;
    // struct file_handle { __u32 handle_bytes; __u16 handle_type; } (8 bytes).
    let mut hdr = [0u8; 8];
    if crate::uaccess::copy_from_user(hdr.as_mut_ptr(), handle_ptr, 8) != 0 {
        return -EFAULT;
    }
    let handle_bytes = u32::from_le_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]);
    if flags & !AT_REMOVEDIR != 0 {
        return -EINVAL;
    }
    // Resolve the path; a bad pointer is EFAULT, a missing one ENOENT.
    let pathname = match crate::syscall::proc::user_path(name_ptr) {
        Ok(p) => p,
        Err(e) => return if e < 0 { e } else { -e },
    };
    let resolved = proc::with(|p| -> Result<(), isize> {
        if pathname.starts_with('/') {
            crate::fs::vfs::resolve_e(&p.root, &pathname).map(|_| ())
        } else if crate::syscall::proc::dirfd_is_cwd(dfd) {
            let full = crate::syscall::proc::absolute(p, &pathname);
            crate::fs::vfs::resolve_e(&p.root, &full).map(|_| ())
        } else {
            let of = p.fds.get(dfd as u32).ok_or(EBADF)?;
            let base = of.inode.clone();
            crate::fs::vfs::resolve_e(&base, &pathname).map(|_| ())
        }
    });
    if let Err(e) = resolved {
        return if e < 0 { e } else { -e };
    }
    if handle_bytes < HANDLE_MIN {
        return -EOVERFLOW;
    }
    // No export operations on this filesystem: Linux answers EINVAL.
    -EINVAL
}
