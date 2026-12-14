//! chdir(2), x86-64 syscall 80. Linux: https://man7.org/linux/man-pages/man2/chdir.2.html

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::fs::vfs::{self, InodeKind};
use crate::syscall::{errno::*, proc, Args};

pub fn call(args: &Args) -> isize {
    let path_ptr = args.a0;
    let path = match proc::user_path(path_ptr) {
        Ok(s) => s,
        Err(e) => return e,
    };
    proc::with(|p| -> Result<isize, isize> {
        if path.is_empty() {
            return Err(ENOENT);
        }
        let full = if path.starts_with('/') {
            path.clone()
        } else {
            let mut s = p.cwd.clone();
            if !s.ends_with('/') {
                s.push('/');
            }
            s.push_str(&path);
            s
        };
        let inode = match vfs::resolve_e(&p.root, &full) {
            Ok(i) => i,
            Err(e) => return Err(e),
        };
        if !matches!(inode.borrow().kind, InodeKind::Dir) {
            return Err(ENOTDIR);
        }
        // Normalise: strip trailing slashes, resolve "." and ".." lexically.
        let mut comps: Vec<&str> = Vec::new();
        for c in full.split('/') {
            match c {
                "" | "." => {}
                ".." => {
                    comps.pop();
                }
                x => comps.push(x),
            }
        }
        let mut s = String::new();
        for c in &comps {
            s.push('/');
            s.push_str(c);
        }
        p.cwd = if s.is_empty() { "/".to_string() } else { s };
        Ok(0)
    })
    .unwrap_or_else(|e: isize| -e)
}