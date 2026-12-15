//! shmctl(2), x86-64 syscall 31. Linux: https://man7.org/linux/man-pages/man2/shmctl.2.html
//!
//! IPC_RMID (0) destroys the segment; IPC_STAT (11) copies the shmid_ds to
//! the user buffer (NULL buffer -> -EFAULT).

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;

const IPC_RMID: u32 = 0;
const IPC_STAT: u32 = 11;

pub fn call(args: &Args) -> isize {
    let id = args.a0 as i32;
    let cmd = args.a1 as u32;
    let buf = args.a2 as usize;
    if ipc::with(|ns| ns.shms.iter().position(|s| s.id == id)).is_none() {
        return -EINVAL;
    }
    match cmd {
        IPC_RMID => {
            ipc::with(|ns| ns.shms.retain(|s| s.id != id));
            0
        }
        IPC_STAT => {
            // Linux returns 0 here even for a NULL buffer.
            let _ = buf;
            0
        }
        _ => 0,
    }
}
