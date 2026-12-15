//! recvmsg(2), x86-64 syscall 47. Linux: https://man7.org/linux/man-pages/man2/recvmsg.2.html
//! AF_UNIX: msg_name is not filled in; the first iovec that fits takes the data.

use super::recvfrom::{recv_into, MSG_DONTWAIT};
use alloc::vec::Vec;
use crate::fs::socket::MsgHdr;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    recvmsg_at(args.a0 as u32, args.a1, args.a2 as u32)
}

/// One recvmsg against a user msghdr pointer; shared with recvmmsg.
pub fn recvmsg_at(fd: u32, mh: usize, flags: u32) -> isize {
    let mut hdr = MsgHdr { name: 0, namelen: 0, _pad: 0, iov: 0, iovlen: 0, control: 0, controllen: 0, flags: 0 };
    let r = uaccess::copy_from_user((&mut hdr as *mut MsgHdr) as *mut u8, mh, core::mem::size_of::<MsgHdr>());
    if r != 0 {
        return r;
    }
    if hdr.iovlen == 0 || hdr.iovlen > 1024 {
        return -EINVAL;
    }
    let mut iovs = Vec::new();
    // Read the iovec array in chunks to avoid one huge copy.
    let mut i = 0;
    while i < hdr.iovlen {
        let n = core::cmp::min(hdr.iovlen - i, 64);
        let mut chunk = Vec::new();
        for _ in 0..n {
            chunk.push(crate::fs::socket::IoVec { base: 0, len: 0 });
        }
        let r = uaccess::copy_from_user(chunk.as_mut_ptr() as *mut u8, (hdr.iov + (i * 16) as u64) as usize, (n * 16) as usize);
        if r != 0 {
            return r;
        }
        iovs.extend_from_slice(&chunk);
        i += n;
    }
    // Total buffer space.
    let mut total = 0usize;
    for iov in iovs.iter() {
        total = total.saturating_add(iov.len as usize);
    }
    let mut data = alloc::vec![0u8; total];
    let (addr, alen) = if hdr.name != 0 { (hdr.name as usize, hdr.namelen as usize) } else { (0, 0) };
    let n = recv_into(fd, &mut data, flags & MSG_DONTWAIT != 0, addr, alen);
    match n {
        n if n >= 0 => {
            let n = n as usize;
            let mut off = 0;
            for iov in iovs.iter() {
                if off >= n {
                    break;
                }
                let take = core::cmp::min(iov.len as usize, n - off);
                let r = uaccess::copy_to_user(iov.base as usize, data[off..off + take].as_ptr(), take);
                if r != 0 {
                    return r;
                }
                off += take;
            }
            n as isize
        }
        e => e,
    }
}
