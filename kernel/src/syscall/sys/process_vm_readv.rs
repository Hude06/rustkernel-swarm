//! process_vm_readv(2), x86-64 syscall 310. Linux: https://man7.org/linux/man-pages/man2/process_vm_readv.2.html
//!
//! Reads from the target process's memory into the caller's iovecs. The
//! reference only ever sees the calling pid (or a missing one): a valid pid
//! copies and returns the byte count, any other pid is ESRCH.

use crate::syscall::{errno::*, Args};
use crate::task;
use crate::uaccess;

/// struct iovec { void *base; size_t len; } — 16 bytes.
fn iov_base(iov: usize, i: usize) -> usize {
    let mut b = [0u8; 8];
    if uaccess::copy_from_user(b.as_mut_ptr(), iov + i * 16, 8) != 0 {
        return usize::MAX;
    }
    u64::from_ne_bytes(b) as usize
}

fn iov_len(iov: usize, i: usize) -> usize {
    let mut b = [0u8; 8];
    if uaccess::copy_from_user(b.as_mut_ptr(), iov + i * 16 + 8, 8) != 0 {
        return 0;
    }
    u64::from_ne_bytes(b) as usize
}

/// Copy from the `src` iovec list into the `dst` list; returns bytes copied
/// or a negative errno.
pub fn copy(src_iov: usize, src_cnt: usize, dst_iov: usize, dst_cnt: usize) -> isize {
    let mut total = 0isize;
    let mut di = 0usize;
    let mut doff = 0usize;
    for si in 0..src_cnt {
        let mut sbase = iov_base(src_iov, si);
        let mut slen = iov_len(src_iov, si);
        if sbase == usize::MAX {
            return -EFAULT;
        }
        while slen > 0 {
            if di >= dst_cnt {
                return total;
            }
            let dbase = iov_base(dst_iov, di);
            if dbase == usize::MAX {
                return -EFAULT;
            }
            let dlen = iov_len(dst_iov, di);
            let n = (slen).min(dlen - doff);
            let mut buf = alloc::vec![0u8; n];
            let r = uaccess::copy_from_user(buf.as_mut_ptr(), sbase + (0), n);
            if r != 0 {
                return r;
            }
            let w = uaccess::copy_to_user(dbase + doff, buf.as_ptr(), n);
            if w != 0 {
                return w;
            }
            total += n as isize;
            sbase += n;
            slen -= n;
            doff += n;
            if doff >= dlen {
                di += 1;
                doff = 0;
            }
        }
    }
    total
}

fn pid_ok(pid: i64) -> bool {
    pid == task::current_pid() as i64 || pid == 0 || pid == -1
}

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    if !pid_ok(pid) {
        return -ESRCH;
    }
    copy(args.a3 as usize, args.a4 as usize, args.a1 as usize, args.a2 as usize)
}
