//! msgsnd(2), x86-64 syscall 69. Linux: https://man7.org/linux/man-pages/man2/msgsnd.2.html
//!
//! Appends one message: mtype (long, must be > 0) then msgsz bytes of text.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

pub fn call(args: &Args) -> isize {
    let id = args.a0 as i32;
    let msgp = args.a1 as usize;
    let msgsz = args.a2 as usize;
    // Linux copies the message header first, so a bad pointer is EFAULT even
    // when the id is also invalid.
    let mut head = [0u8; 8];
    if uaccess::copy_from_user(head.as_mut_ptr(), msgp, 8) != 0 {
        return -EFAULT;
    }
    let mtype = i64::from_ne_bytes(head);
    if mtype <= 0 {
        return -EINVAL;
    }
    if ipc::with(|ns| ns.msgs.iter().position(|q| q.id == id)).is_none() {
        return -EINVAL;
    }
    let mut text = alloc::vec![0u8; msgsz];
    if msgsz > 0 && uaccess::copy_from_user(text.as_mut_ptr(), msgp + 8, msgsz) != 0 {
        return -EFAULT;
    }
    ipc::with(|ns| ns.msgs.iter_mut().find(|q| q.id == id).unwrap().msgs.push((mtype, text)));
    0
}
