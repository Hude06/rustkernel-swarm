//! sendmsg(2), x86-64 syscall 46. Linux: https://man7.org/linux/man-pages/man2/sendmsg.2.html
//! AF_UNIX: msg_name is ignored; one or more iovecs are concatenated.

use super::sendto::{send_from, MSG_DONTWAIT};
use alloc::vec::Vec;
use crate::fs::socket::MsgHdr;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    sendmsg_at(args.a0 as u32, args.a1, args.a2 as u32)
}

/// One sendmsg against a user msghdr pointer; shared with sendmmsg.
pub fn sendmsg_at(fd: u32, mh: usize, flags: u32) -> isize {
    let mut hdr = MsgHdr { name: 0, namelen: 0, _pad: 0, iov: 0, iovlen: 0, control: 0, controllen: 0, flags: 0 };
    let r = uaccess::copy_from_user((&mut hdr as *mut MsgHdr) as *mut u8, mh, core::mem::size_of::<MsgHdr>());
    if r != 0 {
        return r;
    }
    if hdr.iovlen == 0 || hdr.iovlen > 1024 {
        return -EINVAL;
    }
    let mut iovs = alloc::vec![crate::fs::socket::IoVec { base: 0, len: 0 }; hdr.iovlen as usize];
    let r = uaccess::copy_from_user(iovs.as_mut_ptr() as *mut u8, hdr.iov as usize, (hdr.iovlen as usize) * 16);
    if r != 0 {
        return r;
    }
    let mut data = Vec::new();
    for iov in iovs.iter() {
        if iov.len == 0 {
            continue;
        }
        if iov.len > 1 << 20 {
            return -EINVAL;
        }
        let mut b = alloc::vec![0u8; iov.len as usize];
        let r = uaccess::copy_from_user(b.as_mut_ptr(), iov.base as usize, iov.len as usize);
        if r != 0 {
            return r;
        }
        data.extend_from_slice(&b);
    }
    let dest = if hdr.name != 0 {
        match super::sendto::read_sockaddr_in(hdr.name as usize, hdr.namelen as usize) {
            Ok(d) => d,
            Err(e) => return e,
        }
    } else {
        None
    };
    send_from(fd, &data, flags & MSG_DONTWAIT != 0, dest)
}
