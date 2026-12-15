//! shmget(2), x86-64 syscall 29. Linux: https://man7.org/linux/man-pages/man2/shmget.2.html
//!
//! Returns the id of the shared-memory segment with this key, creating it if
//! IPC_CREAT is set and it does not exist. Ids are never reused.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;

const IPC_CREAT: u32 = 0x100;

pub fn call(args: &Args) -> isize {
    let key = args.a0 as u32;
    let size = args.a1 as usize;
    let flag = args.a2 as u32;
    ipc::with(|ns| -> isize {
        if let Some(s) = ns.shms.iter().find(|s| s.key == key) {
            return s.id as isize;
        }
        if flag & IPC_CREAT == 0 {
            return -EINVAL as isize;
        }
        let id = ns.next_shm;
        ns.next_shm += 1;
        ns.shms.push(ipc::ShmSeg { id, key, size, attached: 0 });
        id as isize
    })
}
