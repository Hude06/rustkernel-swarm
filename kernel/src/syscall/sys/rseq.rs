//! rseq(2), x86-64 syscall 334. Linux: kernel/rseq.c (6.12).
//!
//! Unregister (`flags == RSEQ_FLAG_UNREGISTER`): the same area, length and signature must be
//! registered (EINVAL, EINVAL, EPERM). Register (`flags == 0`): a registered area answers
//! EINVAL (different area/length), EPERM (different signature) or EBUSY; the length must be 32
//! with a 32-byte aligned area, or at least 28 with a 32-byte aligned area (EINVAL); the area
//! must be writable user memory (EFAULT). On registration `cpu_id_start`, `cpu_id`, `node_id`
//! and `mm_cid` are set to 0: there is one CPU, so they never change.


use crate::syscall::errno::{EBUSY, EFAULT, EINVAL, EPERM};
use crate::syscall::Args;
use crate::uaccess;

const RSEQ_FLAG_UNREGISTER: u32 = 1;
const ORIG_RSEQ_SIZE: u32 = 32;
/// offsetof(struct rseq, end) in 6.12.
const RSEQ_END: u32 = 28;
/// __alignof__(struct rseq).
const RSEQ_ALIGN: u64 = 32;

pub fn call(args: &Args) -> isize {
    let (area, len, flags, sig) = (args.a0 as u64, args.a1 as u32, args.a2 as i32 as u32, args.a3 as u32);
    let tid = crate::task::current_tid();
    let res = rseq_call(area, len, flags, sig);
    crate::serial::write_bytes(b"RSEQ tid=");
    crate::serial::write_byte(0x30 + (tid % 10) as u8);
    crate::serial::write_bytes(b" a=");
    for sh in (0..64).step_by(4).rev() { crate::serial::write_byte(b"0123456789abcdef"[((area >> sh) & 15) as usize]); }
    crate::serial::write_bytes(b" res=");
    crate::serial::write_byte(0x30 + ((res.unsigned_abs() % 100) / 10) as u8);
    crate::serial::write_byte(0x30 + (res.unsigned_abs() % 10) as u8);
    crate::serial::write_bytes(b"\n");
    res
}

fn rseq_call(area: u64, len: u32, flags: u32, sig: u32) -> isize {
    // rseq is per-task (Linux), not per-process: each thread registers its own
    // area, so this reads/writes the running task's registration.
    let (cur, cur_len, cur_sig) = crate::task::current().rseq;
    if flags & RSEQ_FLAG_UNREGISTER != 0 {
        if flags & !RSEQ_FLAG_UNREGISTER != 0 || cur == 0 || cur != area || len != cur_len {
            return -EINVAL;
        }
        if sig != cur_sig {
            return -EPERM;
        }
        crate::task::current().rseq = (0, 0, 0);
        return 0;
    }
    if flags != 0 {
        return -EINVAL;
    }
    if cur != 0 {
        if cur != area || len != cur_len {
            return -EINVAL;
        }
        if sig != cur_sig {
            return -EPERM;
        }
        return -EBUSY;
    }
    if len < ORIG_RSEQ_SIZE
        || (len == ORIG_RSEQ_SIZE && area % ORIG_RSEQ_SIZE as u64 != 0)
        || (len != ORIG_RSEQ_SIZE && (area % RSEQ_ALIGN != 0 || len < RSEQ_END))
    {
        return -EINVAL;
    }
    // The area must be writable user memory. It may be demand-paged, so a
    // not-present page is faulted in (as copy_to_user does) rather than
    // rejected; only a range with no VMA (or not writable) is EFAULT.
    if !crate::mm::vma::fault_in_user(area as usize, len as usize, true) {
        return -EFAULT;
    }
    // cpu_id_start @0, cpu_id @4; node_id @20, mm_cid @24.
    let zero = [0u8; 8];
    if uaccess::copy_to_user(area as usize, zero.as_ptr(), 8) != 0
        || uaccess::copy_to_user(area as usize + 20, zero.as_ptr(), 8) != 0
    {
        return -EFAULT;
    }
    crate::task::current().rseq = (area, len, sig);
    0
}
