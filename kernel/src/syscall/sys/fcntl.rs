//! fcntl(2), x86-64 syscall 72. Linux: https://man7.org/linux/man-pages/man2/fcntl.2.html
//!
//! A bad fd -> EBADF first. Then (fs/fcntl.c): F_DUPFD/F_DUPFD_CLOEXEC take the lowest free fd
//! at or above `arg` (EINVAL at or above RLIMIT_NOFILE); F_GETFD/F_SETFD read and write
//! FD_CLOEXEC; F_GETFL reports the access mode and status flags; F_SETFL changes only
//! O_APPEND, O_NONBLOCK, O_DIRECT, O_NOATIME and FASYNC; F_GETLK/F_SETLK/F_SETLKW validate the
//! `struct flock` (there is no other process to conflict with, so F_GETLK reports F_UNLCK and
//! the set calls succeed); F_SETLEASE/F_GETLEASE follow the single-opener rules;
//! F_GETPIPE_SZ/F_SETPIPE_SZ work on pipes only (EBADF otherwise). Other commands -> EINVAL.

use crate::fs::vfs::{InodeKind, O_APPEND, O_CLOEXEC, O_CREAT, O_EXCL, O_NONBLOCK, O_TRUNC};
use crate::syscall::errno::{EAGAIN, EBADF, EFAULT, EINVAL, EMFILE};
use crate::syscall::{proc, Args};
use crate::uaccess;

const F_DUPFD: u32 = 0;
const F_GETFD: u32 = 1;
const F_SETFD: u32 = 2;
const F_GETFL: u32 = 3;
const F_SETFL: u32 = 4;
const F_GETLK: u32 = 5;
const F_SETLK: u32 = 6;
const F_SETLKW: u32 = 7;
const F_SETOWN: u32 = 8;
const F_GETOWN: u32 = 9;
const F_SETLEASE: u32 = 1024;
const F_GETLEASE: u32 = 1025;
const F_DUPFD_CLOEXEC: u32 = 1030;
const F_SETPIPE_SZ: u32 = 1031;
const F_GETPIPE_SZ: u32 = 1032;
const F_OFD_GETLK: u32 = 36;
const F_OFD_SETLK: u32 = 37;
const F_OFD_SETLKW: u32 = 38;

const FD_CLOEXEC: usize = 1;
const F_RDLCK: i16 = 0;
const F_WRLCK: i16 = 1;
const F_UNLCK: i16 = 2;

const O_NOCTTY: u32 = 0o400;
const O_DIRECT: u32 = 0o40000;
const O_NOATIME: u32 = 0o1000000;
const FASYNC: u32 = 0o20000;
const SETFL_MASK: u32 = O_APPEND | O_NONBLOCK | O_DIRECT | O_NOATIME | FASYNC;

/// The open-file limit fds must stay below (RLIMIT_NOFILE's soft value for pid 1).
const NOFILE: usize = 1024;
/// Linux's default pipe capacity (16 pages).
const PIPE_DEF: usize = 65536;
/// /proc/sys/fs/pipe-max-size.
const PIPE_MAX: usize = 1 << 20;

/// `struct flock`: l_type @0, l_whence @2, l_start @8, l_len @16, l_pid @24.
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Flock {
    l_type: i16,
    l_whence: i16,
    _pad: u32,
    l_start: i64,
    l_len: i64,
    l_pid: i32,
    _pad2: u32,
}

pub fn call(args: &Args) -> isize {
    let (fd, cmd, arg) = (args.a0 as i32 as i64, args.a1 as u32, args.a2);
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        let of = p.fds.get(u).unwrap();
        let readable = of.flags & 3 != 1;
        let writable = of.flags & 3 != 0;
        match cmd {
            F_DUPFD | F_DUPFD_CLOEXEC => {
                if arg >= NOFILE {
                    return Err(EINVAL);
                }
                let mut new = of.clone_of();
                new.flags &= !O_CLOEXEC;
                if cmd == F_DUPFD_CLOEXEC {
                    new.flags |= O_CLOEXEC;
                }
                let nfd = p.fds.lowest_free_from(arg as u32);
                if nfd as usize >= NOFILE {
                    return Err(EMFILE);
                }
                p.fds.insert_at(nfd, new);
                Ok(nfd as isize)
            }
            F_GETFD => Ok(if of.flags & O_CLOEXEC != 0 { FD_CLOEXEC as isize } else { 0 }),
            F_SETFD => {
                let of = p.fds.get_mut(u).unwrap();
                if arg & FD_CLOEXEC != 0 {
                    of.flags |= O_CLOEXEC;
                } else {
                    of.flags &= !O_CLOEXEC;
                }
                Ok(0)
            }
            F_GETFL => Ok((of.flags & !(O_CLOEXEC | O_CREAT | O_EXCL | O_NOCTTY | O_TRUNC)) as isize),
            F_SETFL => {
                let of = p.fds.get_mut(u).unwrap();
                of.flags = (arg as u32 & SETFL_MASK) | (of.flags & !SETFL_MASK);
                Ok(0)
            }
            F_GETLK | F_SETLK | F_SETLKW | F_OFD_GETLK | F_OFD_SETLK | F_OFD_SETLKW => {
                let mut fl = Flock::default();
                if uaccess::copy_from_user_typed(&mut fl, arg) != 0 {
                    return Err(EFAULT);
                }
                let ofd = matches!(cmd, F_OFD_GETLK | F_OFD_SETLK | F_OFD_SETLKW);
                if ofd && fl.l_pid != 0 {
                    return Err(EINVAL);
                }
                let getlk = cmd == F_GETLK || cmd == F_OFD_GETLK;
                if getlk && fl.l_type != F_RDLCK && fl.l_type != F_WRLCK {
                    return Err(EINVAL);
                }
                if !getlk && !matches!(fl.l_type, F_RDLCK | F_WRLCK | F_UNLCK) {
                    return Err(EINVAL);
                }
                if !(0..=2).contains(&fl.l_whence) {
                    return Err(EINVAL);
                }
                if getlk {
                    fl.l_type = F_UNLCK;
                    if uaccess::copy_to_user_typed(arg, &fl) != 0 {
                        return Err(EFAULT);
                    }
                    return Ok(0);
                }
                if (fl.l_type == F_RDLCK && !readable) || (fl.l_type == F_WRLCK && !writable) {
                    return Err(EBADF);
                }
                Ok(0)
            }
            F_GETLEASE => Ok(F_UNLCK as isize),
            F_SETLEASE => {
                if !matches!(of.inode.borrow().kind, InodeKind::File) || of.pipe.is_some() {
                    return Err(EINVAL);
                }
                match arg as i16 {
                    // A read lease needs no writers; a write lease no other openers. This
                    // description is the only opener, so only its own write access conflicts
                    // with a read lease, and a write lease is granted.
                    F_RDLCK if writable => Err(EAGAIN),
                    F_RDLCK | F_WRLCK | F_UNLCK if arg <= 2 => Ok(0),
                    _ => Err(EINVAL),
                }
            }
            F_SETOWN => Ok(0),
            F_GETOWN => Ok(0),
            F_GETPIPE_SZ | F_SETPIPE_SZ => {
                if of.pipe.is_none() {
                    return Err(EBADF);
                }
                if cmd == F_GETPIPE_SZ {
                    return Ok(PIPE_DEF as isize);
                }
                let want = (arg as u32 as usize).max(4096);
                if want > PIPE_MAX {
                    return Err(EINVAL);
                }
                Ok(want.next_power_of_two() as isize)
            }
            _ => Err(EINVAL),
        }
    })
    .unwrap_or_else(|e| -e)
}
