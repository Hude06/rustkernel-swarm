//! Shared bodies for the twelve xattr syscalls (188-199). The path variants
//! resolve the path like newfstatat does (cwd-relative, `nofollow` for the
//! l* family); the fd variants look the inode up in the fd table. Error
//! ordering follows Linux's sys_setxattr & friends: flag bits first, then
//! E2BIG on the value size, then the user copies, then the path/fd lookup.
//! Internally errnos are positive (the vfs convention); the public wrappers
//! negate them for the syscall return.

use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;

use crate::fs::vfs;
use crate::fs::xattr as xa;
use crate::syscall::{errno::*, proc};
use crate::uaccess;

/// Copy a NUL-terminated xattr name out of user memory. Longer than
/// XATTR_NAME_MAX -> ERANGE, bad pointer -> EFAULT.
fn user_name(ptr: usize) -> Result<Vec<u8>, isize> {
    let mut v = Vec::new();
    let mut i = 0;
    loop {
        let mut b = [0u8; 1];
        let r = uaccess::copy_from_user(b.as_mut_ptr(), ptr + i, 1);
        if r != 0 {
            return Err(EFAULT);
        }
        if b[0] == 0 {
            if v.len() > xa::XATTR_NAME_MAX {
                return Err(ERANGE);
            }
            return Ok(v);
        }
        v.push(b[0]);
        i += 1;
        if i > xa::XATTR_NAME_MAX + 1 {
            return Err(ERANGE);
        }
    }
}

/// The extra name rule for set/remove/get before the path lookup: empty ->
/// ERANGE. (The bare-prefix EINVAL and the symlink/chr rules live in
/// fs::xattr, applied after the inode kind is known.)
fn check_early_name(name: &[u8]) -> Result<(), isize> {
    if name.is_empty() {
        return Err(ERANGE);
    }
    Ok(())
}

/// Resolve `path` against the process cwd; `nofollow` for the l* family.
fn resolve_path(p: &proc::Proc, path: &str, nofollow: bool) -> Result<vfs::InodeRef, isize> {
    let full = if path.starts_with('/') {
        path.to_string()
    } else {
        let mut s = p.cwd.clone();
        if !s.ends_with('/') {
            s.push('/');
        }
        s.push_str(path);
        s
    };
    vfs::resolve_noFollow(&p.root, &full, nofollow)
}

/// The common head of every xattr syscall: flag bits first (EINVAL), then
/// the name (EFAULT/ERANGE), then the size (E2BIG), then the value copy.
/// Returns Ok(None) when the size is 0 (nothing to copy).
fn head(name_ptr: usize, value_ptr: usize, size: usize, flags: u64) -> Result<(Vec<u8>, Option<Vec<u8>>), isize> {
    if flags & !(xa::XATTR_CREATE | xa::XATTR_REPLACE) != 0 {
        return Err(EINVAL);
    }
    let name = user_name(name_ptr)?;
    check_early_name(&name)?;
    if size > xa::XATTR_SIZE_MAX {
        return Err(E2BIG);
    }
    if size == 0 {
        return Ok((name, None));
    }
    let mut value = vec![0u8; size];
    let r = uaccess::copy_from_user(value.as_mut_ptr(), value_ptr, size);
    if r != 0 {
        return Err(EFAULT);
    }
    Ok((name, Some(value)))
}

/// Copy out a result value: size 0 copies nothing, a buffer smaller than
/// the value is ERANGE (the reference's rule), otherwise min(size, len).
fn copy_out(ptr: usize, v: &[u8], size: usize) -> Result<usize, isize> {
    if size == 0 {
        return Ok(v.len());
    }
    if size < v.len() {
        return Err(ERANGE);
    }
    let r = uaccess::copy_to_user(ptr, v.as_ptr(), v.len());
    if r != 0 {
        return Err(EFAULT);
    }
    Ok(v.len())
}

fn set_inner(path_ptr: usize, name_ptr: usize, value_ptr: usize, size: usize, flags: u64, nofollow: bool) -> Result<isize, isize> {
    let (name, value) = head(name_ptr, value_ptr, size, flags)?;
    let value = value.unwrap_or_default();
    let path = proc::user_path(path_ptr).map_err(|e| -e)?;
    proc::with(|p| match resolve_path(p, &path, nofollow) {
        Ok(inode) => xa::set_at(&inode, &name, &value, flags).map(|()| 0),
        Err(e) => Err(e),
    })
}

fn fset_inner(fd: i64, name_ptr: usize, value_ptr: usize, size: usize, flags: u64) -> Result<isize, isize> {
    // The fd is looked up before the flags and the copies.
    let inode = proc::with(|p| match proc::fd_of(p, fd) {
        Ok(u) => Ok(p.fds.get(u).unwrap().inode.clone()),
        Err(e) => Err(e),
    })?;
    let (name, value) = head(name_ptr, value_ptr, size, flags)?;
    let value = value.unwrap_or_default();
    xa::set_at(&inode, &name, &value, flags).map(|()| 0)
}

fn get_inner(path_ptr: usize, name_ptr: usize, value_ptr: usize, size: usize, nofollow: bool) -> Result<isize, isize> {
    // Linux resolves the path before it looks at the name.
    let path = proc::user_path(path_ptr).map_err(|e| -e)?;
    proc::with(|p| match resolve_path(p, &path, nofollow) {
        Ok(inode) => {
            let name = user_name(name_ptr)?;
            match xa::get_at(&inode, &name) {
                Ok(v) => {
                    let n = copy_out(value_ptr, &v, size)?;
                    Ok(n as isize)
                }
                Err(e) => Err(e),
            }
        }
        Err(e) => Err(e),
    })
}

fn fget_inner(fd: i64, name_ptr: usize, value_ptr: usize, size: usize) -> Result<isize, isize> {
    // The fd is looked up before the name is copied.
    let inode = proc::with(|p| match proc::fd_of(p, fd) {
        Ok(u) => Ok(p.fds.get(u).unwrap().inode.clone()),
        Err(e) => Err(e),
    })?;
    let name = user_name(name_ptr)?;
    match xa::get_at(&inode, &name) {
        Ok(v) => {
            let n = copy_out(value_ptr, &v, size)?;
            Ok(n as isize)
        }
        Err(e) => Err(e),
    }
}

fn list_inner(path_ptr: usize, list_ptr: usize, size: usize, nofollow: bool) -> Result<isize, isize> {
    let path = proc::user_path(path_ptr).map_err(|e| -e)?;
    proc::with(|p| match resolve_path(p, &path, nofollow) {
        Ok(inode) => {
            let buf = xa::list_at(&inode);
            let n = copy_out(list_ptr, &buf, size)?;
            Ok(n as isize)
        }
        Err(e) => Err(e),
    })
}

fn flist_inner(fd: i64, list_ptr: usize, size: usize) -> Result<isize, isize> {
    let inode = proc::with(|p| match proc::fd_of(p, fd) {
        Ok(u) => Ok(p.fds.get(u).unwrap().inode.clone()),
        Err(e) => Err(e),
    })?;
    let buf = xa::list_at(&inode);
    let n = copy_out(list_ptr, &buf, size)?;
    Ok(n as isize)
}

fn remove_inner(path_ptr: usize, name_ptr: usize, nofollow: bool) -> Result<isize, isize> {
    let name = user_name(name_ptr)?;
    check_early_name(&name)?;
    let path = proc::user_path(path_ptr).map_err(|e| -e)?;
    proc::with(|p| match resolve_path(p, &path, nofollow) {
        Ok(inode) => xa::remove_at(&inode, &name).map(|()| 0),
        Err(e) => Err(e),
    })
}

fn fremove_inner(fd: i64, name_ptr: usize) -> Result<isize, isize> {
    let inode = proc::with(|p| match proc::fd_of(p, fd) {
        Ok(u) => Ok(p.fds.get(u).unwrap().inode.clone()),
        Err(e) => Err(e),
    })?;
    let name = user_name(name_ptr)?;
    check_early_name(&name)?;
    xa::remove_at(&inode, &name).map(|()| 0)
}

/// Run an inner body, negating positive errnos for the syscall return.
fn fin(r: Result<isize, isize>) -> isize {
    match r {
        Ok(v) => v,
        Err(e) => -e,
    }
}

pub fn set(path_ptr: usize, name_ptr: usize, value_ptr: usize, size: usize, flags: u64, nofollow: bool) -> isize {
    fin(set_inner(path_ptr, name_ptr, value_ptr, size, flags, nofollow))
}

pub fn fset(fd: i64, name_ptr: usize, value_ptr: usize, size: usize, flags: u64) -> isize {
    fin(fset_inner(fd, name_ptr, value_ptr, size, flags))
}

pub fn get(path_ptr: usize, name_ptr: usize, value_ptr: usize, size: usize, nofollow: bool) -> isize {
    fin(get_inner(path_ptr, name_ptr, value_ptr, size, nofollow))
}

pub fn fget(fd: i64, name_ptr: usize, value_ptr: usize, size: usize) -> isize {
    fin(fget_inner(fd, name_ptr, value_ptr, size))
}

pub fn list(path_ptr: usize, list_ptr: usize, size: usize, nofollow: bool) -> isize {
    fin(list_inner(path_ptr, list_ptr, size, nofollow))
}

pub fn flist(fd: i64, list_ptr: usize, size: usize) -> isize {
    fin(flist_inner(fd, list_ptr, size))
}

pub fn remove(path_ptr: usize, name_ptr: usize, nofollow: bool) -> isize {
    fin(remove_inner(path_ptr, name_ptr, nofollow))
}

pub fn fremove(fd: i64, name_ptr: usize) -> isize {
    fin(fremove_inner(fd, name_ptr))
}