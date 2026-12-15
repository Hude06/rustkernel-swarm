//! Shared bodies for the six iovec syscalls: readv (19), writev (20),
//! preadv (295), pwritev (296), preadv2 (297), pwritev2 (298).
//!
//! The iov array is copied segment by segment (as Linux does, so a bad
//! pointer past a valid prefix still reports EFAULT after the earlier
//! segments were processed). preadv/pwritev move the description's offset to
//! `pos` for the duration and restore it afterwards, so the file offset never
//! changes, exactly like Linux. The *v2 family does not reject unknown RWF
//! bits (Linux 6.12 accepts them); only RWF_APPEND (0x10) changes behaviour,
//! appending at the end of the file.

use alloc::vec;
use alloc::vec::Vec;

use crate::fs::vfs::{InodeKind, ReadFile, SeekFrom, SeekFile, WriteFile};
use crate::syscall::{errno::*, proc};
use crate::uaccess;

const IOV_MAX: usize = 1024;
const RWF_APPEND: u64 = 0x10; // the real uapi bit; the generator's 0x400 is not append

/// One iovec as the kernel sees it.
struct Iovec {
    base: usize,
    len: usize,
}

fn copy_iov(ptr: usize, cnt: usize) -> Result<Vec<Iovec>, isize> {
    if cnt > IOV_MAX {
        return Err(EINVAL);
    }
    let mut v = Vec::with_capacity(cnt);
    for i in 0..cnt {
        let mut io = [0u8; 16];
        let r = uaccess::copy_from_user(io.as_mut_ptr(), ptr + i * 16, 16);
        if r != 0 {
            return Err(EFAULT);
        }
        let base = usize::from_ne_bytes(io[0..8].try_into().unwrap());
        let len = usize::from_ne_bytes(io[8..16].try_into().unwrap());
        v.push(Iovec { base, len });
    }
    Ok(v)
}

/// readv/writev: fd first, then the directory check, then the segments.
fn rwv(fd: i64, iov_ptr: usize, cnt: usize, write: bool) -> isize {
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let of = p.fds.get(u).unwrap();
        if matches!(of.inode.borrow().kind, InodeKind::Dir) {
            return -EISDIR;
        }
        if cnt == 0 {
            return 0;
        }
        let iovs = match copy_iov(iov_ptr, cnt) {
            Ok(v) => v,
            Err(e) => return -e,
        };
        let of = p.fds.get_mut(u).unwrap();
        let mut total = 0usize;
        for io in &iovs {
            if io.len == 0 {
                continue;
            }
            if write {
                let mut buf = vec![0u8; io.len.min(1 << 20)];
                let r = uaccess::copy_from_user(buf.as_mut_ptr(), io.base, io.len.min(1 << 20));
                if r != 0 {
                    return r;
                }
                match of.write(&buf) {
                    Ok(k) => total += k,
                    Err(e) => return -e,
                }
            } else {
                let mut buf = vec![0u8; io.len.min(1 << 20)];
                match of.read(&mut buf) {
                    Ok(0) => break,
                    Ok(k) => {
                        let w = uaccess::copy_to_user(io.base, buf.as_ptr(), k);
                        if w != 0 {
                            of.offset -= k;
                            return w;
                        }
                        total += k;
                        if k < io.len {
                            break;
                        }
                    }
                    Err(e) => return -e,
                }
            }
        }
        total as isize
    })
}

/// preadv/pwritev family: offset swap around the segments.
fn pxy(fd: i64, iov_ptr: usize, cnt: usize, pos: i64, flags: u64, write: bool) -> isize {
    if pos < 0 {
        return -EINVAL;
    }
    // Linux 6.12 does not reject unknown RWF bits for the *v2 family; the
    // only bit that changes behaviour here is RWF_APPEND (0x10).
    proc::with(|p| {
        let u = match proc::fd_of(p, fd) {
            Ok(u) => u,
            Err(e) => return -e,
        };
        let of = p.fds.get(u).unwrap();
        if of.pipe.is_some() {
            return -ESPIPE;
        }
        if matches!(of.inode.borrow().kind, InodeKind::Dir) {
            return -EISDIR;
        }
        if cnt == 0 {
            return 0;
        }
        let iovs = match copy_iov(iov_ptr, cnt) {
            Ok(v) => v,
            Err(e) => return -e,
        };
        let mut pos = pos as usize;
        if write && flags & RWF_APPEND != 0 {
            pos = of.inode.borrow().data.len();
        }
        let saved = of.offset;
        // SeekFile rejects pipes already; for regular files just set the offset.
        p.fds.get_mut(u).unwrap().seek(SeekFrom::Start(pos)).ok();
        let of = p.fds.get_mut(u).unwrap();
        let mut total = 0usize;
        for io in &iovs {
            if io.len == 0 {
                continue;
            }
            if write {
                let mut buf = vec![0u8; io.len.min(1 << 20)];
                let r = uaccess::copy_from_user(buf.as_mut_ptr(), io.base, io.len.min(1 << 20));
                if r != 0 {
                    of.offset = saved;
                    return r;
                }
                match of.write(&buf) {
                    Ok(k) => total += k,
                    Err(e) => {
                        of.offset = saved;
                        return -e;
                    }
                }
            } else {
                let mut buf = vec![0u8; io.len.min(1 << 20)];
                match of.read(&mut buf) {
                    Ok(0) => break,
                    Ok(k) => {
                        let w = uaccess::copy_to_user(io.base, buf.as_ptr(), k);
                        if w != 0 {
                            of.offset = saved;
                            return w;
                        }
                        total += k;
                        if k < io.len {
                            break;
                        }
                    }
                    Err(e) => {
                        of.offset = saved;
                        return -e;
                    }
                }
            }
        }
        of.offset = saved;
        total as isize
    })
}

pub fn readv(fd: i64, iov: usize, cnt: usize) -> isize {
    rwv(fd, iov, cnt, false)
}
pub fn writev(fd: i64, iov: usize, cnt: usize) -> isize {
    rwv(fd, iov, cnt, true)
}
pub fn preadv(fd: i64, iov: usize, cnt: usize, pos: i64) -> isize {
    pxy(fd, iov, cnt, pos, 0, false)
}
pub fn pwritev(fd: i64, iov: usize, cnt: usize, pos: i64) -> isize {
    pxy(fd, iov, cnt, pos, 0, true)
}
pub fn preadv2(fd: i64, iov: usize, cnt: usize, pos: i64, flags: u64) -> isize {
    pxy(fd, iov, cnt, pos, flags, false)
}
pub fn pwritev2(fd: i64, iov: usize, cnt: usize, pos: i64, flags: u64) -> isize {
    pxy(fd, iov, cnt, pos, flags, true)
}