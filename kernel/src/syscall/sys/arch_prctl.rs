//! arch_prctl(2), x86-64 syscall 158. Linux: https://man7.org/linux/man-pages/man2/arch_prctl.2.html
//!
//! ARCH_SET_FS/ARCH_SET_GS: the base must be below TASK_SIZE_MAX (EPERM); it is stored in the
//! process and loaded into the MSR. ARCH_GET_FS/ARCH_GET_GS write the base to `*addr`
//! (EFAULT). ARCH_GET_CPUID reports 1 (cpuid is not faulting). Anything else -> EINVAL.

use crate::arch::msr;
use crate::proc;
use crate::syscall::errno::{EFAULT, EINVAL, EPERM};
use crate::syscall::Args;
use crate::uaccess;

const ARCH_SET_GS: usize = 0x1001;
const ARCH_SET_FS: usize = 0x1002;
const ARCH_GET_FS: usize = 0x1003;
const ARCH_GET_GS: usize = 0x1004;
const ARCH_GET_CPUID: usize = 0x1011;
/// Linux's TASK_SIZE_MAX on 4-level paging: the top user page is left unmapped.
const TASK_SIZE_MAX: u64 = 0x0000_7fff_ffff_f000;

pub fn call(args: &Args) -> isize {
    let (code, addr) = (args.a0 as u32 as usize, args.a1 as u64);
    match code {
        ARCH_SET_FS | ARCH_SET_GS => {
            if addr >= TASK_SIZE_MAX {
                return -EPERM;
            }
            proc::with(|p| if code == ARCH_SET_FS { p.fs_base = addr } else { p.gs_base = addr });
            if code == ARCH_SET_FS {
                msr::set_fs_base(addr);
            } else {
                msr::set_gs_base(addr);
            }
            0
        }
        ARCH_GET_FS | ARCH_GET_GS => {
            let v = proc::with(|p| if code == ARCH_GET_FS { p.fs_base } else { p.gs_base });
            if uaccess::copy_to_user_typed(addr as usize, &v) != 0 {
                return -EFAULT;
            }
            0
        }
        ARCH_GET_CPUID => 1,
        _ => -EINVAL,
    }
}
