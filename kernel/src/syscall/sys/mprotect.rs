//! mprotect(2), x86-64 syscall 10. Linux: https://man7.org/linux/man-pages/man2/mprotect.2.html
//!
//! Check order follows Linux's `do_mprotect_pkey`: an unaligned `addr` ->
//! EINVAL; `len == 0` -> 0; a wrapping range -> ENOMEM; protection bits
//! other than READ/WRITE/EXEC/SEM (after GROWSDOWN/GROWSUP) -> EINVAL; a
//! range with unmapped holes -> ENOMEM.

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::{EINVAL, ENOMEM};
use crate::syscall::Args;

const PROT_SEM: usize = 0x8;
const PROT_GROWSDOWN: usize = 0x0100_0000;
const PROT_GROWSUP: usize = 0x0200_0000;

pub fn call(args: &Args) -> isize {
    let start = args.a0;
    let len = args.a1;
    let mut prot = args.a2;
    let grows = prot & (PROT_GROWSDOWN | PROT_GROWSUP);
    if grows == PROT_GROWSDOWN | PROT_GROWSUP {
        return -EINVAL;
    }
    prot &= !grows;
    if start & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }
    let len = proc::page_align_up(len);
    let Some(end) = start.checked_add(len) else { return -ENOMEM };
    if prot & !(7 | PROT_SEM) != 0 {
        return -EINVAL;
    }
    match proc::with(|p| p.vm.protect(start, end, (prot & 7) as u64)) {
        Ok(()) => 0,
        Err(()) => -ENOMEM,
    }
}
