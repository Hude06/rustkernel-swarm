//! msgrcv(2), x86-64 syscall 70. Linux: https://man7.org/linux/man-pages/man2/msgrcv.2.html
//!
//! Receives the first message of type msgtype (0 = any), copying up to msgsz
//! bytes of text. No matching message is -ENOMSG.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let id = args.a0 as i32;
    let msgp = args.a1 as usize;
    let msgsz = args.a2 as usize;
    let msgtype = args.a3 as i64;
    if ipc::with(|ns| ns.msgs.iter().position(|q| q.id == id)).is_none() {
        return -EINVAL;
    }
    let idx = ipc::with(|ns| {
        ns.msgs
            .iter()
            .find(|q| q.id == id)
            .and_then(|q| q.msgs.iter().position(|(t, _)| msgtype == 0 || *t == msgtype))
    });
    let idx = match idx {
        Some(i) => i,
        None => return -ENOMSG,
    };
    let (mtype, text) = ipc::with(|ns| {
        let q = ns.msgs.iter_mut().find(|q| q.id == id).unwrap();
        q.msgs.remove(idx)
    });
    let n = msgsz.min(text.len());
    let mut out = alloc::vec![0u8; 8 + n];
    out[..8].copy_from_slice(&mtype.to_ne_bytes());
    out[8..8 + n].copy_from_slice(&text[..n]);
    if uaccess::copy_to_user(msgp, out.as_ptr(), out.len()) != 0 {
        return -EFAULT;
    }
    n as isize
}
