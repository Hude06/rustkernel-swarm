//! memfd_create(2), x86-64 syscall 319. Linux: https://man7.org/linux/man-pages/man2/memfd_create.2.html
//!
//! Creates an anonymous in-memory file and returns a descriptor for it. The
//! reference accepts MFD_CLOEXEC (1) and MFD_ALLOW_SEALING (2); any other
//! flag is EINVAL and a bad name pointer is EFAULT.

use crate::fs::vfs::{self, InodeKind, OpenFile, S_IFREG};
use crate::syscall::{at, errno::*, proc, Args};

const MFD_CLOEXEC: u32 = 1;
const MFD_ALLOW_SEALING: u32 = 2;
/// O_RDWR for the new descriptor.
const O_RDWR: u32 = 0o2;

pub fn call(args: &Args) -> isize {
    let name = match at::user_path(args.a0) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let flags = args.a1 as u32;
    if flags & !(MFD_CLOEXEC | MFD_ALLOW_SEALING) != 0 {
        return -EINVAL;
    }
    let _ = name;
    let inode = vfs::inode(InodeKind::File, S_IFREG | 0o777);
    let fd = proc::with(|p| p.fds.insert(OpenFile::new(inode, O_RDWR)));
    fd as isize
}
