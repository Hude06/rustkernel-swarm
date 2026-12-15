//! sendmmsg(2), x86-64 syscall 307. Linux: https://man7.org/linux/man-pages/man2/sendmmsg.2.html
//! Each entry is a 64-byte mmsghdr: the 56-byte msghdr plus an int msg_len.

use super::sendmsg::sendmsg_at;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub const MSG_DONTWAIT: u32 = 0x100;

pub fn call(args: &Args) -> isize {
    let fd = args.a0 as u32;
    let mmsgsp = args.a1;
    let vlen = args.a2;
    let flags = args.a3 as u32;
    if vlen == 0 || vlen > 1024 {
        return -EINVAL;
    }
    let mut done = 0;
    for i in 0..vlen {
        let p = mmsgsp + (i * 64) as usize;
        // msg_len slot: read it back after the send.
        let r = sendmsg_at(fd, p, flags);
        let v = if r >= 0 { r as u32 } else { 0 };
        let wr = uaccess::copy_to_user(p + 56, v.to_ne_bytes().as_ptr(), 4);
        if wr != 0 {
            return wr;
        }
        if r < 0 {
            return if done > 0 { done as isize } else { r };
        }
        done += 1;
    }
    done as isize
}
