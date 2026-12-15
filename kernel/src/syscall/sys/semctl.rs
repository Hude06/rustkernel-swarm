//! semctl(2), x86-64 syscall 66. Linux: https://man7.org/linux/man-pages/man2/semctl.2.html
//!
//! GETVAL (12) returns a semaphore's value, SETVAL (2) sets it (the value is
//! the fourth argument), IPC_RMID (0) destroys the set.

use crate::ipc;
use crate::syscall::errno::*;
use crate::syscall::Args;

const IPC_RMID: u32 = 0;
const IPC_SETVAL: u32 = 2;
const IPC_GETVAL: u32 = 12;

pub fn call(args: &Args) -> isize {
    let id = args.a0 as i32;
    let semnum = args.a1 as usize;
    let cmd = args.a2 as u32;
    let arg = args.a3 as i32;
    match cmd {
        IPC_RMID => {
            if ipc::with(|ns| ns.sems.iter().position(|s| s.id == id)).is_none() {
                return -EINVAL;
            }
            ipc::with(|ns| ns.sems.retain(|s| s.id != id));
            0
        }
        IPC_SETVAL => {
            let n = match ipc::with(|ns| ns.sems.iter().find(|s| s.id == id).map(|s| s.vals.len())) {
                Some(n) => n,
                None => return -EINVAL,
            };
            if semnum >= n {
                return -EINVAL;
            }
            ipc::with(|ns| ns.sems.iter_mut().find(|s| s.id == id).unwrap().vals[semnum] = arg);
            0
        }
        IPC_GETVAL => {
            let n = match ipc::with(|ns| ns.sems.iter().find(|s| s.id == id).map(|s| s.vals.len())) {
                Some(n) => n,
                None => return -EINVAL,
            };
            if semnum >= n {
                return -EINVAL;
            }
            ipc::with(|ns| ns.sems.iter().find(|s| s.id == id).unwrap().vals[semnum]) as isize
        }
        _ => 0,
    }
}
