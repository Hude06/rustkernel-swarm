//! mkdirat(2), x86-64 syscall 258. Linux: https://man7.org/linux/man-pages/man2/mkdir.2.html

use crate::fs::vfs::{self, S_IFDIR};
use crate::syscall::{at, errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let dirfd = args.a0 as i32 as i64;
    let mode = args.a2 as u32;
    let path = match at::user_path(args.a1) {
        Ok(s) => s,
        Err(e) => return -e,
    };
    let umask = crate::proc::with(|q| q.umask) as u32;
    let r = proc::with(|p| -> Result<isize, isize> {
        let full = at::abs_path(p, dirfd, &path)?;
        let (parent, name) = vfs::lookup_parent(&p.root, &full)?;
        // Any existing entry, including a dangling symlink, is EEXIST.
        if name.is_empty() || name == "." || name == ".." || parent.borrow().children.contains_key(&name) {
            return Err(EEXIST);
        }
        let d = vfs::inode(vfs::InodeKind::Dir, S_IFDIR | (mode & 0o1777 & !umask));
        let nlen = name.len();
        {
            let par = parent.borrow();
            let mut dn = d.borrow_mut();
            dn.ext2 = par.ext2;
            if par.ext2 {
                dn.size = Some(crate::fs::ext2::block_size());
                dn.ext2_pad = crate::fs::ext2::block_size() - 24;
            }
        }
        parent.borrow_mut().children.insert(name, d);
        vfs::ext2_dir_add(&parent, nlen);
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e);
    r
}
