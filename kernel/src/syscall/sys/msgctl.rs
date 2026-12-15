//! msgctl(2), x86-64 syscall 71. Linux: https://man7.org/linux/man-pages/man2/msgctl.2.html
//!
//! IPC_RMID (0) destroys the queue; IPC_STAT (1) copies the msqid_ds to the
//! user buffer (NULL buffer -> -EFAULT).

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;
use crate::uaccess;

const IPC_RMID: u32 = 0;
const IPC_STAT: u32 = 1;

pub fn call(args: &Args) -> isize {
    let id = args.a0 as i32;
    let cmd = args.a1 as u32;
    let buf = args.a2 as usize;
    if ipc::with(|ns| ns.msgs.iter().position(|q| q.id == id)).is_none() {
        return -EINVAL;
    }
    match cmd {
        IPC_RMID => {
            ipc::with(|ns| ns.msgs.retain(|q| q.id != id));
            0
        }
        IPC_STAT => {
            // msqid_ds: twelve u64 fields; all zero here. NULL buffer -> EFAULT.
            let ds = [0u8; 96];
            if uaccess::copy_to_user(buf, ds.as_ptr(), ds.len()) != 0 {
                return -EFAULT;
            }
            0
        }
        _ => 0,
    }
}
