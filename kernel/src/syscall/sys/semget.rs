//! semget(2), x86-64 syscall 64. Linux: https://man7.org/linux/man-pages/man2/semget.2.html
//!
//! Returns the id of the semaphore set with this key, creating nsems
//! zero-valued semaphores if IPC_CREAT is set.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;

const IPC_CREAT: u32 = 0x100;

pub fn call(args: &Args) -> isize {
    let key = args.a0 as u32;
    let nsems = args.a1 as usize;
    let flag = args.a2 as u32;
    if nsems == 0 {
        return -EINVAL;
    }
    ipc::with(|ns| -> isize {
        if let Some(s) = ns.sems.iter().find(|s| s.key == key) {
            return s.id as isize;
        }
        if flag & IPC_CREAT == 0 {
            return -EINVAL as isize;
        }
        let live: alloc::vec::Vec<i32> = ns.sems.iter().map(|s| s.id).collect();
        let id = ipc::alloc_ipc_id(&live, &mut ns.id_sem);
        ns.sems.push(ipc::SemSet { id, key, vals: alloc::vec![0i32; nsems] });
        id as isize
    })
}
