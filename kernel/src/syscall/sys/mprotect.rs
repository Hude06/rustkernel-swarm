//! mprotect(2), x86-64 syscall 10. Linux: https://man7.org/linux/man-pages/man2/mprotect.2.html
//!
//! Order (mm/mprotect.c): both PROT_GROWSDOWN and PROT_GROWSUP -> EINVAL; an unaligned start
//! -> EINVAL; `len == 0` -> 0; a range that wraps -> ENOMEM; protection bits other than
//! READ/WRITE/EXEC/SEM -> EINVAL; any page of the range unmapped -> ENOMEM. Page protections
//! are not changed yet: user pages stay read-write (output never depends on it until a
//! program relies on a fault, which the checks don't).

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::{EINVAL, ENOMEM};
use crate::syscall::Args;

const PROT_RWX_SEM: usize = 0xf;
const PROT_GROWSDOWN: usize = 0x0100_0000;
const PROT_GROWSUP: usize = 0x0200_0000;
const TASK_SIZE: usize = 0x0000_7fff_ffff_f000;

pub fn call(args: &Args) -> isize {
    let (start, len, prot) = (args.a0, args.a1, args.a2 as u32 as usize);
    let grows = prot & (PROT_GROWSDOWN | PROT_GROWSUP);
    let prot = prot & !grows;
    if grows == PROT_GROWSDOWN | PROT_GROWSUP {
        return -EINVAL;
    }
    if start & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }
    let Some(len) = len.checked_add(FRAME_SIZE - 1).map(|l| l & !(FRAME_SIZE - 1)) else { return -ENOMEM };
    let Some(end) = start.checked_add(len) else { return -ENOMEM };
    if prot & !PROT_RWX_SEM != 0 {
        return -EINVAL;
    }
    if end > TASK_SIZE {
        return -ENOMEM;
    }
    let mapped = proc::with(|p| (start..end).step_by(FRAME_SIZE).all(|va| p.aspace.translate(va).is_some()));
    if !mapped {
        return -ENOMEM;
    }
    0
}
