//! sigaltstack(2), x86-64 syscall 131. Linux: https://man7.org/linux/man-pages/man2/sigaltstack.2.html
//!
//! Order (kernel/signal.c): copy in `ss` (EFAULT); report the old stack; while running on the
//! alternate stack a change -> EPERM; the mode must be 0, SS_ONSTACK or SS_DISABLE (plus
//! SS_AUTODISARM) else EINVAL; SS_DISABLE clears it; a size below MINSIGSTKSZ -> ENOMEM;
//! finally copy the old stack out (EFAULT). `stack_t` is ss_sp @0, ss_flags @8, ss_size @16.

use crate::proc;
use crate::signal::{AltStack, MINSIGSTKSZ, SS_AUTODISARM, SS_DISABLE, SS_ONSTACK};
use crate::syscall::errno::{EFAULT, EINVAL, ENOMEM, EPERM};
use crate::syscall::Args;
use crate::uaccess;

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct StackT {
    sp: u64,
    flags: i32,
    _pad: i32,
    size: u64,
}

pub fn call(args: &Args) -> isize {
    let (uss, uoss) = (args.a0, args.a1);
    let mut new = StackT::default();
    if uss != 0 && uaccess::copy_from_user_typed(&mut new, uss) != 0 {
        return -EFAULT;
    }
    // A handler running on the alternate stack makes the current user RSP fall
    // inside it; that is the SS_ONSTACK state Linux reports (and the EPERM case).
    let r = proc::with(|p| -> Result<StackT, isize> {
        let cur = p.sig.altstack;
        let on = cur.size != 0 && cur.contains(crate::arch::syscall::user_rsp());
        let old = StackT {
            sp: cur.sp,
            flags: ((if cur.size == 0 { SS_DISABLE } else { 0 }
                | if on { SS_ONSTACK } else { 0 })
                | cur.flags) as i32,
            _pad: 0,
            size: cur.size,
        };
        if uss != 0 && on {
            return Err(EPERM);
        }
        if uss != 0 {
            let flags = new.flags as u32;
            let mode = flags & !SS_AUTODISARM;
            if mode != SS_DISABLE && mode != SS_ONSTACK && mode != 0 {
                return Err(EINVAL);
            }
            if mode == SS_DISABLE {
                p.sig.altstack = AltStack::disabled();
            } else {
                if new.size < MINSIGSTKSZ {
                    return Err(ENOMEM);
                }
                p.sig.altstack = AltStack { sp: new.sp, flags: flags & SS_AUTODISARM, size: new.size };
            }
        }
        Ok(old)
    });
    match r {
        Err(e) => -e,
        Ok(old) => {
            if uoss != 0 && uaccess::copy_to_user_typed(uoss, &old) != 0 {
                return -EFAULT;
            }
            0
        }
    }
}
