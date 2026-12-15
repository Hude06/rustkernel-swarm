//! Signal delivery: picking a pending, unblocked signal, building the signal
//! frame on the user stack and entering the handler.
//!
//! Delivery happens in exactly two places:
//! - the syscall exit path (`syscall_entry` calls `deliver_exit_c` after
//!   dispatch), editing the saved `UserFrame` so `sysret` enters the handler;
//! - the timer interrupt (`arch::idt` vector 0x20) when the interrupted
//!   context was user mode, editing the interrupt `Frame` instead.
//!
//! Blocking syscalls (pipe read/write, wait4, pause, rt_sigsuspend) do not
//! deliver; they return -EINTR as soon as a signal is ready and let the exit
//! path run the handler. A handler returns through the per-process trampoline
//! page (`TRAMP_VA`), which executes `rt_sigreturn`; that restores the frame
//! and re-runs a restarted syscall.

use core::mem::size_of;

use crate::arch::syscall::{self as asys, UserFrame};
use crate::mm::vma::{PROT_EXEC, PROT_READ};
use crate::proc;
use crate::signal::{bit, AltStack, SigAction, NSIG, SIG_DFL, SIG_IGN};
use crate::syscall::errno::*;
use crate::uaccess;

/// sa_flags bits this kernel acts on.
pub const SA_ONSTACK: u64 = 0x0800_0000;
pub const SA_RESTART: u64 = 0x1000_0000;
pub const SA_RESETHAND: u64 = 0x8000_0000;
pub const SA_NODEFER: u64 = 0x4000_0000;
pub const SA_SIGINFO: u64 = 0x0000_0004;

/// si_code values.
pub const SI_USER: i32 = 0;
pub const SI_TKILL: i32 = -6;
pub const SI_KERNEL: i32 = 0x80;
pub const CLD_EXITED: i32 = 1;

/// Where the per-process signal trampoline is mapped: `mov eax,15; syscall`.
pub const TRAMP_VA: usize = 0x0000_0000_2000_0000;
const TRAMP_CODE: &[u8] = &[0xb8, 0x0f, 0x00, 0x00, 0x00, 0x0f, 0x05, 0xeb, 0xfe];

/// The signal frame: what the handler sees below its return address and what
/// `rt_sigreturn` restores. `siginfo` is a 128-byte siginfo_t; `gpr` holds the
/// twelve general registers in UserFrame order.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct SigFrame {
    pub restorer: u64,
    pub siginfo: [u64; 16],
    pub gpr: [u64; 12],
    pub rax: u64,
    pub rflags: u64,
    pub rip: u64,
    pub rsp: u64,
    pub oldmask: u64,
    pub mask_valid: u64,
}

const _: () = assert!(size_of::<SigFrame>() == 280);

/// Map the trampoline page into the running process if it is not there yet.
pub fn ensure_tramp() {
    proc::with(|p| {
        if p.vm.find(TRAMP_VA).is_none() {
            let _ = p.vm.map_anonymous(TRAMP_VA, 4096, PROT_READ | PROT_EXEC).is_ok() && p.vm.write_bytes(TRAMP_VA, TRAMP_CODE);
        }
    });
}

/// The lowest pending, unblocked signal number, or None.
fn pick() -> Option<usize> {
    if crate::task::current_pid() == 0 {
        return None; // no task yet (boot self-tests)
    }
    proc::with(|p| {
        let ready = p.sig.pending & !p.sig.mask;
        if ready == 0 {
            None
        } else {
            Some(ready.trailing_zeros() as usize + 1)
        }
    })
}

/// True when a pending, unblocked signal is waiting to be delivered.
pub fn sig_ready() -> bool {
    pick().is_some()
}

/// True when the lowest ready signal's handler would restart the interrupted
/// syscall (SA_RESTART).
pub fn would_restart() -> bool {
    match pick() {
        Some(sig) => proc::with(|p| p.sig.actions[sig - 1].flags & SA_RESTART != 0),
        None => false,
    }
}

/// Take the lowest ready signal out of the pending set and return its action,
/// si_code and (for SIGCHLD) the child's pid/status.
fn take(sig: usize) -> (SigAction, i32, u32, u32, i32) {
    proc::with(|p| {
        p.sig.pending &= !bit(sig);
        let act = p.sig.actions[sig - 1];
        (act, p.sig.codes[sig - 1], p.sig.from, p.sig.chld_pid, p.sig.chld_status)
    })
}

/// Fill the 128-byte siginfo for `sig`.
fn fill_siginfo(f: &mut SigFrame, sig: usize, code: i32, from: u32, chld_pid: u32, chld_status: i32) {
    let si = &mut f.siginfo;
    si[0] = sig as u64; // ssi_signo (int) + ssi_errno (int) = 0
    si[1] = code as u32 as u64; // ssi_code (int) at byte 8
    if sig == 17 {
        // SIGCHLD: _sifields._sigchld at byte 16: si_pid, si_uid, si_status.
        si[2] = chld_pid as u64; // si_pid (u32) | si_uid (u32) = 0
        si[3] = chld_status as u64;
    } else {
        si[2] = from as u64; // si_pid (u32) | si_uid (u32) = 0
    }
}

/// Build the frame for `sig`/`act` below `sp` and return its address, or None
/// if the user stack would not take it.
fn build(sig: usize, act: SigAction, code: i32, from: u32, chld_pid: u32, chld_status: i32, kf: &UserFrame, sp: u64, mask: u64) -> Option<(u64, SigFrame)> {
    let mut f = SigFrame {
        restorer: TRAMP_VA as u64,
        ..Default::default()
    };
    for (i, v) in kf.gprs().iter().enumerate() {
        f.gpr[i] = *v;
    }
    f.rflags = kf.rflags;
    f.rip = kf.rip;
    f.rsp = kf.rsp;
    f.rax = kf.rax;
    if act.flags & SA_SIGINFO != 0 {
        fill_siginfo(&mut f, sig, code, from, chld_pid, chld_status);
    }
    if act.flags & SA_NODEFER == 0 {
        f.oldmask = mask;
        f.mask_valid = 1;
    }
    Some((sp, f))
}

/// The stack pointer a frame for `act` goes on (alternate stack when
/// SA_ONSTACK and not already on it).
fn frame_sp(act: &SigAction, kf: &UserFrame) -> u64 {
    let mut sp = kf.rsp.wrapping_sub(8) & !0xf;
    if act.flags & SA_ONSTACK != 0 {
        let alt: AltStack = proc::with(|p| p.sig.altstack);
        if alt.size != 0 && !alt.contains(kf.rsp) {
            sp = (alt.sp + alt.size) & !0xf;
        }
    }
    sp.wrapping_sub(size_of::<SigFrame>() as u64) & !0xf
}

/// The default action for an uncaught signal: terminate (the exit status is
/// the signal number), except SIGCONT and SIGCHLD (ignored) and SIGSTOP (stop).
fn default_action(sig: usize) {
    match sig {
        crate::signal::SIGKILL => crate::task::exit_current(sig as i32),
        crate::signal::SIGSTOP => crate::task::stop_current(),
        17 | 18 => {} // SIGCHLD, SIGCONT: default ignore
        _ => crate::task::exit_current(sig as i32),
    }
}

/// The shared body: take the signal, apply RESETHAND/NODEFER, write the frame
/// and point `kf` at the handler. Returns false when nothing was delivered.
fn deliver_to(kf: &mut UserFrame) -> bool {
    let Some(sig) = pick() else {
        return false;
    };
    let (act, code, from, chld_pid, chld_status) = take(sig);
    if act.handler == SIG_IGN {
        return true;
    }
    if act.handler == SIG_DFL {
        default_action(sig);
        return false;
    }
    ensure_tramp();
    let sp = frame_sp(&act, kf);
    let mask = proc::with(|p| p.sig.mask);
    let Some((sp, f)) = build(sig, act, code, from, chld_pid, chld_status, kf, sp, mask) else {
        return false;
    };
    let bytes = unsafe {
        core::slice::from_raw_parts((&f as *const SigFrame).cast::<u8>(), size_of::<SigFrame>())
    };
    if uaccess::copy_to_user(sp as usize, bytes.as_ptr(), bytes.len()) != 0 {
        // The user stack would not take the frame: put the signal back.
        proc::with(|p| p.sig.pending |= bit(sig));
        return false;
    }
    proc::with(|p| {
        if f.mask_valid == 1 {
            p.sig.mask |= bit(sig);
        }
        if act.flags & SA_RESETHAND != 0 {
            p.sig.actions[sig - 1] = SigAction::default();
        }
    });
    kf.rip = act.handler;
    kf.rsp = sp;
    kf.rdi = sig as u64;
    kf.rsi = sp + 8; // siginfo lives at frame + 8
    kf.rdx = sp; // ucontext pointer
    kf.rflags = (kf.rflags & !0x100) | 0x202; // clear TF, set IF + reserved bit
    true
}

/// The syscall exit path: deliver any ready signal before sysret.
extern "C" fn deliver_exit() {
    // SAFETY: called from syscall_entry with the running task's UserFrame at
    // the top of its kernel stack and no task switch in flight.
    let kf = unsafe { asys::user_frame() };
    deliver_to(kf);
}

/// Deliver a ready signal to the current task's user frame now. rt_sigsuspend
/// uses this so the signal that woke it is delivered before it restores the
/// blocked mask (otherwise the woken signal would stay blocked and the handler
/// would run a syscall later, out of order).
pub fn deliver_now() {
    // SAFETY: the running task's UserFrame is at the top of its kernel stack.
    let kf = unsafe { asys::user_frame() };
    deliver_to(kf);
}

/// Called from the syscall entry stub after dispatch.
#[no_mangle]
pub extern "C" fn deliver_exit_c() {
    deliver_exit();
}

/// The timer interrupt path: deliver when the interrupted context was user
/// mode (`f` is the interrupt Frame; its rip/rsp/rflags/rdi/rsi/rdx slots are
/// what iretq and the handler entry consume).
pub fn deliver_isr(f: &mut crate::arch::idt::Frame) {
    let Some(sig) = pick() else {
        return;
    };
    let (act, code, from, chld_pid, chld_status) = take(sig);
    if act.handler == SIG_IGN {
        return;
    }
    if act.handler == SIG_DFL {
        default_action(sig);
        return;
    }
    ensure_tramp();
    // Build a temporary UserFrame view of the interrupt context.
    let mut view = UserFrame {
        r15: f.r15,
        r14: f.r14,
        r13: f.r13,
        r12: f.r12,
        rbx: f.rbx,
        rbp: f.rbp,
        rdi: f.rdi,
        rsi: f.rsi,
        rdx: f.rdx,
        r10: f.r10,
        r8: f.r8,
        r9: f.r9,
        rflags: f.rflags,
        rip: f.rip,
        rax: 0,
        rsp: f.rsp,
    };
    let mask = proc::with(|p| p.sig.mask);
    let sp = frame_sp(&act, &view);
    let Some((sp, fr)) = build(sig, act, code, from, chld_pid, chld_status, &view, sp, mask) else {
        return;
    };
    let bytes = unsafe {
        core::slice::from_raw_parts((&fr as *const SigFrame).cast::<u8>(), size_of::<SigFrame>())
    };
    if uaccess::copy_to_user(sp as usize, bytes.as_ptr(), bytes.len()) != 0 {
        proc::with(|p| p.sig.pending |= bit(sig));
        return;
    }
    proc::with(|p| {
        if fr.mask_valid == 1 {
            p.sig.mask |= bit(sig);
        }
        if act.flags & SA_RESETHAND != 0 {
            p.sig.actions[sig - 1] = SigAction::default();
        }
    });
    f.rip = act.handler;
    f.rsp = sp;
    f.rdi = sig as u64;
    f.rsi = sp + 8;
    f.rdx = sp;
    f.rflags = (f.rflags & !0x100) | 0x202;
}

/// `rt_sigreturn`: restore the frame the trampoline points at and re-run a
/// restarted syscall.
pub fn sigreturn() -> isize {
    let base = (asys::user_rsp() as usize).wrapping_sub(8);
    let mut f = SigFrame::default();
    if uaccess::copy_from_user(&mut f as *mut SigFrame as *mut u8, base, size_of::<SigFrame>()) != 0 {
        return -EFAULT;
    }
    let kf = unsafe { asys::user_frame() };
    kf.r15 = f.gpr[0];
    kf.r14 = f.gpr[1];
    kf.r13 = f.gpr[2];
    kf.r12 = f.gpr[3];
    kf.rbx = f.gpr[4];
    kf.rbp = f.gpr[5];
    kf.rdi = f.gpr[6];
    kf.rsi = f.gpr[7];
    kf.rdx = f.gpr[8];
    kf.r10 = f.gpr[9];
    kf.r8 = f.gpr[10];
    kf.r9 = f.gpr[11];
    kf.rflags = f.rflags;
    kf.rip = f.rip;
    kf.rsp = f.rsp;
    kf.rax = f.rax;
    if f.mask_valid == 1 {
        proc::with(|p| p.sig.mask = f.oldmask);
    }
    let restart = crate::task::take_restart();
    match restart {
        Some((nr, args)) => {
            let r = crate::syscall::table::dispatch(nr as usize, &args);
            kf.rax = r as u64;
            r
        }
        // No restart: return the saved rax so an interrupted syscall's return
        // value (e.g. sigsuspend's -EINTR) survives the handler.
        None => f.rax as isize,
    }
}

/// Send `sig` to task `pid` (by pid). Returns ESRCH when the task does not
/// exist. `code` is the si_code; for SIGCHLD, `chld` is (pid, status).
pub fn send(pid: u32, sig: usize, code: i32, chld: Option<(u32, i32)>) -> Result<(), isize> {
    if sig == 0 || sig > NSIG {
        return Err(EINVAL);
    }
    if !crate::task::has_pid(pid) {
        return Err(ESRCH);
    }
    crate::task::add_pending(pid, sig, code, chld);
    Ok(())
}
