//! ioctl(2), x86-64 syscall 16. Linux: https://man7.org/linux/man-pages/man2/ioctl.2.html
//!
//! A bad fd -> EBADF. The generic requests come first (fs/ioctl.c `do_vfs_ioctl`): FIOCLEX and
//! FIONCLEX set and clear close-on-exec; FIONBIO and FIOASYNC read an int (EFAULT) and set or
//! clear O_NONBLOCK / FASYNC; FIOQSIZE and FIONREAD on regular files report the size and the
//! bytes left. Then the file's own requests: FIONREAD on a pipe; on the console tty TCGETS,
//! TCSETS*, TCGETS2, TCSETS2*, TIOCGWINSZ/TIOCSWINSZ. The console is not the caller's
//! controlling terminal (Linux's pid 1 has none), so the job-control requests answer ENOTTY,
//! as does anything else.

use crate::fs::tty::{self, Termios2, TERMIOS2_LEN, TERMIOS_LEN};
use crate::fs::vfs::{CharDev, InodeKind, O_CLOEXEC, O_NONBLOCK};
use crate::syscall::errno::{EFAULT, ENOTDIR, ENOTTY};
use crate::syscall::{proc, Args};
use crate::uaccess;

const TCGETS: u32 = 0x5401;
const TCSETS: u32 = 0x5402;
const TCSETSW: u32 = 0x5403;
const TCSETSF: u32 = 0x5404;
const TIOCGWINSZ: u32 = 0x5413;
const TIOCSWINSZ: u32 = 0x5414;
const FIONREAD: u32 = 0x541b;
const FIONBIO: u32 = 0x5421;
const FIONCLEX: u32 = 0x5450;
const FIOCLEX: u32 = 0x5451;
const FIOASYNC: u32 = 0x5452;
const FIOQSIZE: u32 = 0x5460;
const TCGETS2: u32 = 0x802c_542a;
const TCSETS2: u32 = 0x402c_542b;
const TCSETSW2: u32 = 0x402c_542c;
const TCSETSF2: u32 = 0x402c_542d;

const FASYNC: u32 = 0o20000;

fn get_int(ptr: usize) -> Result<i32, isize> {
    let mut v: i32 = 0;
    if uaccess::copy_from_user_typed(&mut v, ptr) != 0 {
        return Err(EFAULT);
    }
    Ok(v)
}

fn put<T: Copy>(ptr: usize, v: &T, len: usize) -> Result<isize, isize> {
    if uaccess::copy_to_user(ptr, v as *const T as *const u8, len) != 0 {
        return Err(EFAULT);
    }
    Ok(0)
}

fn console_ioctl(cmd: u32, arg: usize) -> Result<isize, isize> {
    match cmd {
        TCGETS => put(arg, &tty::get(), TERMIOS_LEN),
        TCGETS2 => put(arg, &tty::get(), TERMIOS2_LEN),
        TCSETS | TCSETSW | TCSETSF | TCSETS2 | TCSETSW2 | TCSETSF2 => {
            let two = matches!(cmd, TCSETS2 | TCSETSW2 | TCSETSF2);
            let mut t: Termios2 = tty::get();
            let len = if two { TERMIOS2_LEN } else { TERMIOS_LEN };
            if uaccess::copy_from_user(&mut t as *mut Termios2 as *mut u8, arg, len) != 0 {
                return Err(EFAULT);
            }
            tty::set(&t, two);
            Ok(0)
        }
        TIOCGWINSZ => put(arg, &tty::winsize(), 8),
        TIOCSWINSZ => {
            let mut w = [0u16; 4];
            if uaccess::copy_from_user_typed(&mut w, arg) != 0 {
                return Err(EFAULT);
            }
            tty::set_winsize(w);
            Ok(0)
        }
        FIONREAD => put(arg, &0i32, 4), // no console input is ever queued
        _ => Err(ENOTTY),
    }
}

pub fn call(args: &Args) -> isize {
    let (fd, cmd, arg) = (args.a0 as i32 as i64, args.a1 as u32, args.a2);
    proc::with(|p| -> Result<isize, isize> {
        let u = proc::fd_of(p, fd)?;
        let of = p.fds.get_mut(u).unwrap();
        match cmd {
            FIOCLEX => {
                of.flags |= O_CLOEXEC;
                return Ok(0);
            }
            FIONCLEX => {
                of.flags &= !O_CLOEXEC;
                return Ok(0);
            }
            FIONBIO | FIOASYNC => {
                let on = get_int(arg)? != 0;
                let bit = if cmd == FIONBIO { O_NONBLOCK } else { FASYNC };
                if on {
                    of.flags |= bit;
                } else {
                    of.flags &= !bit;
                }
                return Ok(0);
            }
            _ => {}
        }
        if let Some(pipe) = &of.pipe {
            return match cmd {
                FIONREAD => put(arg, &(pipe.borrow().buf.len() as i32), 4),
                _ => Err(ENOTTY),
            };
        }
        // Sockets: the interface flags requests go to the net device layer
        // (SIOCGIFFLAGS/SIOCSIFFLAGS on "lo"), like Linux's sock_ioctl.
        if of.sock.is_some() {
            return crate::fs::net::dev_ioctl(cmd, arg);
        }
        let kind = of.inode.borrow().kind;
        match kind {
            InodeKind::File | InodeKind::Dir => match cmd {
                FIOQSIZE => {
                    let size = if kind == InodeKind::Dir { 4096 } else { of.inode.borrow().data.len() as i64 };
                    put(arg, &size, 8)
                }
                FIONREAD if kind == InodeKind::File => {
                    let left = of.inode.borrow().data.len().saturating_sub(of.offset) as i32;
                    put(arg, &left, 4)
                }
                _ => Err(ENOTTY),
            },
            InodeKind::Chr(CharDev::Console) => console_ioctl(cmd, arg),
            InodeKind::Link => Err(ENOTDIR),
            _ => Err(ENOTTY),
        }
    })
    .unwrap_or_else(|e| -e)
}
