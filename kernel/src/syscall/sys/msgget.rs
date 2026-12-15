//! msgget(2), x86-64 syscall 68. Linux: https://man7.org/linux/man-pages/man2/msgget.2.html
//!
//! Returns the id of the message queue with this key, creating it if
//! IPC_CREAT is set; without IPC_CREAT and no such queue, -ENOENT.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;

const IPC_CREAT: u32 = 0x100;

pub fn call(args: &Args) -> isize {
    let key = args.a0 as u32;
    let flag = args.a1 as u32;
    ipc::with(|ns| -> isize {
        if let Some(q) = ns.msgs.iter().find(|q| q.key == key) {
            return q.id as isize;
        }
        if flag & IPC_CREAT == 0 {
            return -ENOENT as isize;
        }
        let live: alloc::vec::Vec<i32> = ns.msgs.iter().map(|q| q.id).collect();
        let id = ipc::alloc_ipc_id(&live, &mut ns.id_msg);
        ns.msgs.push(ipc::MsgQ { id, key, msgs: alloc::vec::Vec::new() });
        id as isize
    })
}
