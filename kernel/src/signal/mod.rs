//! Signal state: the per-process handler table, the blocked mask and the alternate stack.
//!
//! Only the bookkeeping lives here (what `rt_sigaction`, `rt_sigprocmask` and `sigaltstack`
//! read and write); delivering a signal to a handler is done by the task code on the way back
//! to user mode. Everything is plain data so `fork` can copy it.

/// Number of signals (1..=64).
pub const NSIG: usize = 64;

pub mod deliver;

pub const SIGKILL: usize = 9;
pub const SIGSTOP: usize = 19;

pub const SIG_DFL: u64 = 0;
pub const SIG_IGN: u64 = 1;

/// The bit for signal `sig` in a 64-bit sigset.
pub const fn bit(sig: usize) -> u64 {
    1u64 << (sig - 1)
}

/// Signals that can be neither caught, blocked nor ignored.
pub const UNBLOCKABLE: u64 = bit(SIGKILL) | bit(SIGSTOP);

/// `struct kernel_sigaction` as x86-64 user space passes it: handler, flags, restorer, mask.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct SigAction {
    pub handler: u64,
    pub flags: u64,
    pub restorer: u64,
    pub mask: u64,
}

/// The alternate signal stack (`stack_t` minus padding).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AltStack {
    pub sp: u64,
    /// Only `SS_AUTODISARM` is remembered; SS_DISABLE/SS_ONSTACK are derived.
    pub flags: u32,
    pub size: u64,
}

pub const SS_ONSTACK: u32 = 1;
pub const SS_DISABLE: u32 = 2;
pub const SS_AUTODISARM: u32 = 1 << 31;
/// Linux's MINSIGSTKSZ on x86-64.
pub const MINSIGSTKSZ: u64 = 2048;

impl AltStack {
    pub const fn disabled() -> Self {
        AltStack { sp: 0, flags: 0, size: 0 }
    }

    /// Is `rsp` on this stack (Linux's `on_sig_stack`)?
    pub fn contains(&self, rsp: u64) -> bool {
        self.size != 0 && rsp > self.sp && rsp - self.sp <= self.size
    }
}

/// A process's signal state.
#[derive(Clone, Debug)]
pub struct SigState {
    pub actions: [SigAction; NSIG],
    /// Blocked signals (bit `sig - 1`).
    pub mask: u64,
    /// Pending, not yet delivered signals.
    pub pending: u64,
    /// si_code per signal (what the last send recorded).
    pub codes: [i32; NSIG],
    /// The sender of the last pending signal (si_pid).
    pub from: u32,
    /// Last SIGCHLD: the exiting child's pid and wait status.
    pub chld_pid: u32,
    pub chld_status: i32,
    pub altstack: AltStack,
}

impl SigState {
    pub fn new() -> Self {
        SigState { actions: [SigAction::default(); NSIG], mask: 0, pending: 0, codes: [0; NSIG], from: 0, chld_pid: 0, chld_status: 0, altstack: AltStack::disabled() }
    }

    /// What `execve` does: caught signals go back to SIG_DFL (ignored ones stay ignored, and
    /// the mask and pending set survive); the alternate stack is dropped.
    pub fn reset_on_exec(&mut self) {
        for a in self.actions.iter_mut() {
            let ign = a.handler == SIG_IGN;
            *a = SigAction::default();
            if ign {
                a.handler = SIG_IGN;
            }
        }
        self.altstack = AltStack::disabled();
    }
}
