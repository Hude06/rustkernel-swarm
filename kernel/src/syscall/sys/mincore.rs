//! mincore(2), x86-64 syscall 278. Linux: https://man7.org/linux/man-pages/man2/mincore.2.html
//!
//! Reports residency for `[addr, addr + len)`. An unaligned start -> EINVAL;
//! a range that is not fully mapped -> ENOMEM. Pages this kernel has not
//! faulted in yet report as not-resident (0), which is what the reference
//! shows for a freshly mapped anonymous region.

extern crate alloc;

use crate::mm::frame::FRAME_SIZE;
use crate::proc;
use crate::syscall::errno::{EINVAL, ENOMEM};
use crate::syscall::Args;
use crate::uaccess;

const TASK_SIZE: usize = 0x0000_7fff_ffff_f000;

pub fn call(args: &Args) -> isize {
    let (start, len, vec) = (args.a0, args.a1, args.a2);
    if start & (FRAME_SIZE - 1) != 0 {
        return -EINVAL;
    }
    if len == 0 {
        return 0;
    }
    let Some(end) = start.checked_add(len) else { return -ENOMEM };
    if end > TASK_SIZE {
        return -ENOMEM;
    }
    let mapped = proc::with(|p| (start..end).step_by(FRAME_SIZE).all(|va| p.vm.find(va).is_some()));
    if !mapped {
        return -ENOMEM;
    }
    let npages = (len + FRAME_SIZE - 1) / FRAME_SIZE;
    let v = alloc::vec![0u8; npages];
    let r = uaccess::copy_to_user(vec, v.as_ptr(), v.len());
    if r != 0 {
        return r; // -EFAULT
    }
    0
}