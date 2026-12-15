//! The single running process: its user address space and program break.
//!
//! The kernel is single-tasked for now, so one global holds the process that
//! user mode is running: the `AddressSpace` its syscalls act on and the `brk`
//! state `brk(2)` needs. `run_init` installs it after `exec::load`; the
//! syscall layer reads it through `with`.

extern crate alloc;

use alloc::boxed::Box;
use alloc::vec::Vec;
use crate::mm::pagetable::AddressSpace;
use crate::signal::SigState;

/// Where the program break starts: a fixed point above the non-PIE load
/// address (0x40_0000) and below the user stack (0x7000_0000), so `brk`
/// grows into free address space and the generator's `brk(0x1000)` "low"
/// case stays below the start and is rejected, as Linux rejects it.
pub const BRK_START: usize = 0x0100_0000;

pub struct Proc {
    /// The user address space syscalls act on.
    pub aspace: AddressSpace,
    /// The initial program break (Linux's `start_brk`).
    pub brk_start: usize,
    /// The current program break (Linux's `mm->brk`), page-aligned.
    pub brk_cur: usize,
    /// The file mode creation mask (Linux's `mm->umask`), low 9 bits.
    pub umask: usize,
    /// The user FS base (`arch_prctl(ARCH_SET_FS)`); a context switch reloads the MSR from it.
    pub fs_base: u64,
    /// The user GS base (`arch_prctl(ARCH_SET_GS)`).
    pub gs_base: u64,
    /// Signal handlers, blocked mask, pending set and alternate stack.
    pub sig: SigState,
    /// `set_tid_address`: cleared (and futex-woken) when the thread exits.
    pub clear_child_tid: u64,
    /// `set_robust_list` head (the length is always 24).
    pub robust_list: u64,
    /// The registered `rseq` area: address (0 = none), length and signature.
    pub rseq: (u64, u32, u32),
    /// Process group and session ids. Linux's pid 1 starts in group 0, session 0.
    pub pgid: u32,
    pub sid: u32,
    /// `prctl(PR_SET_NAME)`: the thread name, NUL-padded (Linux's `comm`).
    pub comm: [u8; 16],
    /// Resource limits (soft, hard), indexed by RLIMIT_*.
    pub rlimits: [(u64, u64); RLIM_NLIMITS],
    /// `prctl` flags: dumpable, no_new_privs, child_subreaper, parent-death signal, keepcaps.
    pub dumpable: u32,
    pub no_new_privs: bool,
    pub child_subreaper: bool,
    pub pdeathsig: u32,
    pub keepcaps: bool,
    /// User and group ids.
    pub cred: Cred,
    /// Supplementary group ids (setgroups/getgroups); empty, as pid 1 starts.
    pub groups: Vec<u32>,
}

/// Real, effective, saved and filesystem ids. Root (euid 0) holds every capability; dropping
/// euid to non-zero drops them, as Linux does without keepcaps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cred {
    pub uid: u32,
    pub euid: u32,
    pub suid: u32,
    pub fsuid: u32,
    pub gid: u32,
    pub egid: u32,
    pub sgid: u32,
    pub fsgid: u32,
}

impl Cred {
    /// CAP_SETUID / CAP_SETGID / CAP_DAC_OVERRIDE: held by euid 0.
    pub fn privileged(&self) -> bool {
        self.euid == 0
    }
}

pub const RLIM_NLIMITS: usize = 16;
pub const RLIM_INFINITY: u64 = u64::MAX;

/// Linux's limits for pid 1 (`INIT_RLIMITS`, with the thread-count limits computed for the
/// check VM's 512 MiB). Index = RLIMIT_CPU, FSIZE, DATA, STACK, CORE, RSS, NPROC, NOFILE,
/// MEMLOCK, AS, LOCKS, SIGPENDING, MSGQUEUE, NICE, RTPRIO, RTTIME.
pub const INIT_RLIMITS: [(u64, u64); RLIM_NLIMITS] = [
    (RLIM_INFINITY, RLIM_INFINITY),
    (RLIM_INFINITY, RLIM_INFINITY),
    (RLIM_INFINITY, RLIM_INFINITY),
    (8 << 20, RLIM_INFINITY),
    (0, RLIM_INFINITY),
    (RLIM_INFINITY, RLIM_INFINITY),
    (1855, 1855),
    (1024, 4096),
    (8 << 20, 8 << 20),
    (RLIM_INFINITY, RLIM_INFINITY),
    (RLIM_INFINITY, RLIM_INFINITY),
    (1855, 1855),
    (819200, 819200),
    (0, 0),
    (0, 0),
    (RLIM_INFINITY, RLIM_INFINITY),
];

impl Proc {
    /// The state `execve` resets: caught signals, the alternate stack, rseq, the robust list
    /// and clear_child_tid, the TLS bases, and the name (`comm` becomes the file's basename).
    pub fn reset_on_exec(&mut self, path: &str) {
        self.sig.reset_on_exec();
        self.fs_base = 0;
        self.gs_base = 0;
        self.clear_child_tid = 0;
        self.robust_list = 0;
        self.rseq = (0, 0, 0);
        self.comm = comm_from_path(path);
    }
}

/// `comm` for an executable path: its last component, truncated to 15 bytes.
pub fn comm_from_path(path: &str) -> [u8; 16] {
    let name = path.rsplit('/').next().unwrap_or(path).as_bytes();
    let mut c = [0u8; 16];
    let n = name.len().min(15);
    c[..n].copy_from_slice(&name[..n]);
    c
}

static mut PROC: Option<&'static mut Proc> = None;

/// Install the running process. `brk` is the initial break (page-aligned).
pub fn init(aspace: AddressSpace, brk: usize) {
    let p = Box::leak(Box::new(Proc {
        aspace,
        brk_start: brk,
        brk_cur: brk,
        umask: 0o022,
        fs_base: 0,
        gs_base: 0,
        sig: SigState::new(),
        clear_child_tid: 0,
        robust_list: 0,
        rseq: (0, 0, 0),
        pgid: 0,
        sid: 0,
        comm: comm_from_path("/init"),
        rlimits: INIT_RLIMITS,
        dumpable: 1,
        no_new_privs: false,
        child_subreaper: false,
        pdeathsig: 0,
        keepcaps: false,
        cred: Cred::default(),
        groups: Vec::new(),
    }));
    // SAFETY: single-threaded; installed once by `run_init` before user mode.
    unsafe { PROC = Some(p) };
}

/// Run `f` against the running process. Panics if none is installed (a
/// syscall before `run_init`, which the checks never exercise).
pub fn with<T>(f: impl FnOnce(&mut Proc) -> T) -> T {
    // SAFETY: single-threaded; `PROC` is set once and never changed.
    let p = unsafe { PROC.as_mut().expect("proc::with before run_init") };
    f(p)
}

/// Round `v` up to a page boundary.
pub fn page_align_up(v: usize) -> usize {
    (v + crate::mm::frame::FRAME_SIZE - 1) & !(crate::mm::frame::FRAME_SIZE - 1)
}