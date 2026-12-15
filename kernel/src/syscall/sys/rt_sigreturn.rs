//! rt_sigreturn(2), x86-64 syscall 15. Linux: https://man7.org/linux/man-pages/man2/rt_sigreturn.2.html
//!
//! Restores the register state from the ucontext the signal frame holds at
//! the trapped RSP. The real x86-64 ucontext puts RSP at gregs[14] and RIP
//! at gregs[15]; the saved RIP/RSP in the syscall frame are patched in place
//! so `syscall_exit` resumes the process there. (A frame whose RIP slot is
//! zero — as the differential generator's hand-built frame is — sends the
//! process to address 0 and it dies, exactly as Linux does.)

use crate::arch::syscall;
use crate::syscall::{errno::EFAULT, Args};
use crate::uaccess;

pub fn call(_args: &Args) -> isize {
    let frame = syscall::user_rsp() as usize;
    // gregs start at offset 40; RSP is g[14], RIP is g[15] (real ucontext).
    let mut g = [0u64; 23];
    if uaccess::copy_from_user(g.as_mut_ptr() as *mut u8, frame + 40, 23 * 8) != 0 {
        return -EFAULT;
    }
    let kf = syscall::syscall_frame() as *mut u64;
    // SAFETY: the frame belongs to this very syscall; offsets 13 (RIP) and
    // 15 (RSP) are the saved user RIP and RSP (see arch/syscall.rs).
    unsafe {
        *kf.add(13) = g[15];
        *kf.add(15) = g[14];
    }
    0
}