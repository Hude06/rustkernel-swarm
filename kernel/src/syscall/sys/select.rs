//! select(2), x86-64 syscall 23. Linux: https://man7.org/linux/man-pages/man2/select.2.html
//!
//! One pass over the fd sets: the kernel is single-threaded and never blocks,
//! so the timeout is not waited on. Each set fd that is valid and ready for a
//! requested event is counted; the return value is that count. An fd set bit
//! with an invalid fd is not counted (Linux leaves it unset rather than
//! failing). pselect6 shares this logic with its sigmask ignored.

use alloc::vec;
use alloc::vec::Vec;

use crate::fs::vfs::{O_RDONLY, O_WRONLY};
use crate::syscall::errno::*;
use crate::syscall::{proc, Args};
use crate::uaccess;

/// True if `fd` is ready for the requested mask (in=0, out=1, ex=2).
fn ready(p: &proc::Proc, fd: i64, which: usize) -> bool {
    let u = match proc::fd_of(p, fd) {
        Ok(u) => u,
        Err(_) => return false,
    };
    let of = match p.fds.get(u) {
        Some(of) => of,
        None => return false,
    };
    match which {
        0 => {
            // read: pipe read end readable when buffered, else not write-only.
            if let Some(pipe) = &of.pipe {
                !pipe.borrow().buf.is_empty()
            } else {
                of.flags & 3 != O_WRONLY
            }
        }
        1 => {
            // write: pipe write end always writable, else not read-only.
            if of.pipe.is_some() {
                true
            } else {
                of.flags & 3 != O_RDONLY
            }
        }
        _ => false, // except: no error/hangup conditions modelled.
    }
}

pub(crate) fn do_select(args: &Args) -> isize {
    let nfds = args.a0 as i64;
    if nfds <= 0 {
        return 0;
    }
    let inf = args.a1;
    let outf = args.a2;
    let exc = args.a3;
    let words = (nfds as usize + 63) / 64;
    let mut masks = [Vec::new(), Vec::new(), Vec::new()];
    for m in masks.iter_mut() {
        *m = vec![0u8; words * 8];
    }
    for (i, ptr) in [inf, outf, exc].iter().enumerate() {
        if *ptr != 0 {
            if uaccess::copy_from_user(masks[i].as_mut_ptr(), *ptr, masks[i].len()) != 0 {
                return -EFAULT;
            }
        }
    }
    let bit = |m: &Vec<u8>, fd: usize| -> bool {
        let w = fd / 64;
        let byte = w * 8 + (fd % 64) / 8;
        (m[byte] >> (fd % 8)) & 1 != 0
    };
    let mut count = 0isize;
    proc::with(|p| {
        for fd in 0..nfds as usize {
            if (bit(&masks[0], fd) && ready(p, fd as i64, 0))
                || (bit(&masks[1], fd) && ready(p, fd as i64, 1))
                || (bit(&masks[2], fd) && ready(p, fd as i64, 2))
            {
                count += 1;
            }
        }
    });
    count
}

pub fn call(args: &Args) -> isize {
    do_select(args)
}
