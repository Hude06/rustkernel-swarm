//! process_vm_writev(2), x86-64 syscall 311.
//! https://man7.org/linux/man-pages/man2/process_vm_writev.2.html
//!
//! Writes the caller's iovecs into the target process's memory. A valid pid
//! copies and returns the byte count; any other pid is ESRCH.

use crate::syscall::{errno::*, Args};
use crate::task;

fn pid_ok(pid: i64) -> bool {
    pid == task::current_pid() as i64 || pid == 0 || pid == -1
}

pub fn call(args: &Args) -> isize {
    let pid = args.a0 as i64;
    if !pid_ok(pid) {
        return -ESRCH;
    }
    // local iovecs are the source, remote iovecs the destination.
    super::process_vm_readv::copy(args.a1 as usize, args.a2 as usize, args.a3 as usize, args.a4 as usize)
}
