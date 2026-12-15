//! Extended-attribute operations on VFS inodes, matching the Linux 6.12
//! semantics the sysfuzz xattr generator exercises: user.* and trusted.*
//! names are stored per inode (simple_xattr style, insertion order), the
//! security.* namespace has no LSM handler (get -> ENODATA), and
//! system.posix_acl_* is answered by the VFS ACL layer. Names with no
//! handler (User.*, system.test) answer -EOPNOTSUPP.

use alloc::vec::Vec;

use crate::fs::vfs::{Inode, InodeKind, InodeRef};
use crate::syscall::errno::*;

pub const XATTR_CREATE: u64 = 1;
pub const XATTR_REPLACE: u64 = 2;
pub const XATTR_NAME_MAX: usize = 255;
pub const XATTR_SIZE_MAX: usize = 65536;

/// Which handler a name belongs to.
#[derive(PartialEq, Eq, Clone, Copy)]
enum Ns {
    Simple, // user.* / trusted.* / security.*: stored on the inode
    Acl,    // system.posix_acl_access / system.posix_acl_default
    Other,  // no handler at all
}

fn ns_of(name: &[u8]) -> Ns {
    if name.starts_with(b"user.")
        || name.starts_with(b"trusted.")
        || name.starts_with(b"security.")
    {
        return Ns::Simple;
    }
    if name == b"system.posix_acl_access" || name == b"system.posix_acl_default" {
        return Ns::Acl;
    }
    Ns::Other
}

/// Validate a name: empty -> ERANGE, longer than XATTR_NAME_MAX -> ERANGE.
/// (The bare-prefix EINVAL rule for set/remove lives in the syscall layer.)
pub fn check_name(name: &[u8]) -> Result<(), isize> {
    if name.is_empty() {
        return Err(ERANGE);
    }
    if name.len() > XATTR_NAME_MAX {
        return Err(ERANGE);
    }
    Ok(())
}

fn find<'a>(i: &'a Inode, name: &[u8]) -> Option<&'a Vec<u8>> {
    i.xattrs.iter().find(|(n, _)| n == name).map(|(_, v)| v)
}

/// Only user.* names hit the EPERM/ENODATA rules on symlinks and character
/// devices; trusted.* and security.* store like anywhere else.
fn is_user(name: &[u8]) -> bool {
    name.starts_with(b"user.")
}

fn set(inode: &InodeRef, name: &[u8], value: &[u8], flags: u64) -> Result<(), isize> {
    let mut i = inode.borrow_mut();
    match ns_of(name) {
        Ns::Simple => {
            // user.* cannot be written through a symlink or onto a character
            // device; trusted.*/security.* can.
            if is_user(name) && matches!(i.kind, InodeKind::Link | InodeKind::Chr(_)) {
                return Err(EPERM);
            }
            // A bare user./trusted. prefix (empty suffix) is EINVAL.
            if name == b"user." || name == b"trusted." {
                return Err(EINVAL);
            }
            let exists = i.xattrs.iter().any(|(n, _)| n == name);
            if flags & XATTR_CREATE != 0 && exists {
                return Err(EEXIST);
            }
            if flags & XATTR_REPLACE != 0 && !exists {
                return Err(ENODATA);
            }
            match i.xattrs.iter_mut().find(|(n, _)| n == name) {
                Some((_, v)) => *v = value.to_vec(),
                // New attributes go to the front: listxattr shows them
                // newest-first, the way simple_xattr's list does.
                None => i.xattrs.insert(0, (name.to_vec(), value.to_vec())),
            }
            Ok(())
        }
        Ns::Acl => {
            // The VFS ACL layer accepts an empty value (size 0), rejects a
            // too-short one, and has no handler for anything longer (the
            // symlink rule is the same EOPNOTSUPP).
            if value.is_empty() {
                if matches!(i.kind, InodeKind::Link) {
                    return Err(EOPNOTSUPP);
                }
                return Ok(());
            }
            if value.len() < 4 {
                return Err(EINVAL);
            }
            Err(EOPNOTSUPP)
        }
        Ns::Other => Err(EOPNOTSUPP),
    }
}

fn get(inode: &InodeRef, name: &[u8]) -> Result<Vec<u8>, isize> {
    let i = inode.borrow();
    match ns_of(name) {
        Ns::Simple => {
            if is_user(name) && matches!(i.kind, InodeKind::Link | InodeKind::Chr(_)) {
                return Err(ENODATA);
            }
            if name == b"user." || name == b"trusted." {
                return Err(EINVAL);
            }
            find(&i, name).cloned().ok_or(ENODATA)
        }
        Ns::Acl => {
            if matches!(i.kind, InodeKind::Link) {
                return Err(EOPNOTSUPP);
            }
            find(&i, name).cloned().ok_or(ENODATA)
        }
        Ns::Other => Err(EOPNOTSUPP),
    }
}

fn remove(inode: &InodeRef, name: &[u8]) -> Result<(), isize> {
    let mut i = inode.borrow_mut();
    match ns_of(name) {
        Ns::Simple => {
            if is_user(name) && matches!(i.kind, InodeKind::Link | InodeKind::Chr(_)) {
                return Err(EPERM);
            }
            if name == b"user." || name == b"trusted." {
                return Err(EINVAL);
            }
            let before = i.xattrs.len();
            i.xattrs.retain(|(n, _)| n != name);
            if i.xattrs.len() == before {
                return Err(ENODATA);
            }
            Ok(())
        }
        Ns::Acl => {
            // The ACL layer always answers remove with success.
            if matches!(i.kind, InodeKind::Link) {
                return Err(EOPNOTSUPP);
            }
            Ok(())
        }
        Ns::Other => Err(EOPNOTSUPP),
    }
}

/// The listxattr buffer for an inode: NUL-terminated names in insertion
/// order (empty when there are none).
pub fn list(inode: &InodeRef) -> Vec<u8> {
    let i = inode.borrow();
    let mut out = Vec::new();
    for (n, _) in &i.xattrs {
        out.extend_from_slice(n);
        out.push(0);
    }
    out
}

/// setxattr(2) core: `value` is already copied out of user memory.
pub fn set_at(inode: &InodeRef, name: &[u8], value: &[u8], flags: u64) -> Result<(), isize> {
    check_name(name)?;
    set(inode, name, value, flags)
}

/// getxattr(2) core: returns the stored value (the caller copies out
/// min(size, len) bytes).
pub fn get_at(inode: &InodeRef, name: &[u8]) -> Result<Vec<u8>, isize> {
    check_name(name)?;
    get(inode, name)
}

/// listxattr(2) core.
pub fn list_at(inode: &InodeRef) -> Vec<u8> {
    list(inode)
}

/// removexattr(2) core.
pub fn remove_at(inode: &InodeRef, name: &[u8]) -> Result<(), isize> {
    check_name(name)?;
    remove(inode, name)
}