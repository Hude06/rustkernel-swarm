//! The running process's memory and per-process state.
//!
//! Each task owns one `Proc`: its user address space with VMAs (`vm`), the
//! `brk` state `brk(2)` needs, the umask, and whatever per-process state the
//! syscalls add. The scheduler (`crate::task`) points the global at the
//! running task's `Proc` on every switch, so syscalls reach it through `with`.
//! `fork` clones the whole struct (`VmaSpace::clone` copies the pages), so
//! fields added here must be `Clone` plain data.

extern crate alloc;

use alloc::vec::Vec;
use crate::mm::vma::VmaSpace;
use crate::signal::SigState;

/// Where the program break starts: a fixed point above the non-PIE load
/// address (0x40_0000), so `brk` grows into free address space and the
/// generator's `brk(0x1000)` "low" case stays below the start and is
/// rejected, as Linux rejects it. Raised past the image if it is bigger.
pub const BRK_START: usize = 0x0100_0000;

/// Where `mmap` without a hint starts searching downward (below the stack).
pub const MMAP_BASE: usize = 0x0000_7fff_f7ff_1000;

#[derive(Clone)]
pub struct Proc {
    /// The user address space and its VMAs.
    pub vm: VmaSpace,
    /// The initial program break (Linux's `start_brk`).
    pub brk_start: usize,
    /// The current program break (Linux's `mm->brk`).
    pub brk_cur: usize,
    /// The file mode creation mask (Linux's `fs->umask`), low 9 bits.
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
    /// personality(2) domain; LINUX (0) as pid 1 starts.
    pub personality: u32,
    /// set_mempolicy(2)/get_mempolicy(2) state: mode and nodemask.
    pub mempolicy_mode: u32,
    pub mempolicy_mask: u64,
    /// Installed seccomp filter (SECCOMP_MODE_FILTER); empty = no filter.
    pub seccomp: Vec<crate::syscall::sys::seccomp::Filter>,
    /// ptrace(TRACEME) has marked this process traceable.
    pub traced: bool,
    /// `setpriority`/`getpriority` nice value (Linux's `mm->nice`).
    pub nice: i64,
    /// LDT slots occupied by a present descriptor written through
    /// modify_ldt; a not-present write frees the slot.
    pub ldt_used: Vec<u32>,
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

impl Proc {
    /// A process around a freshly loaded image whose segments end at `image_end`.
    pub fn new(vm: VmaSpace, image_end: usize) -> Proc {
        let brk = BRK_START.max(page_align_up(image_end));
        Proc {
            vm,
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
            personality: 0,
            mempolicy_mode: 2,
            mempolicy_mask: 1,
            seccomp: Vec::new(),
            traced: false,
            nice: 0,
            ldt_used: Vec::new(),
        }
    }

    /// Replace the image after a successful execve (umask and the other
    /// inherited state stay; the exec-reset state is reset).
    pub fn exec_replace(&mut self, vm: VmaSpace, image_end: usize, path: &str) {
        self.vm = vm;
        let brk = BRK_START.max(page_align_up(image_end));
        self.brk_start = brk;
        self.brk_cur = brk;
        self.reset_on_exec(path);
    }

    /// A fresh Proc for an exec that must NOT mutate a shared Proc (vfork /
    /// CLONE_VM share the parent's `Rc<Proc>`): it carries over the state exec
    /// keeps (umask, pgid, sid, rlimits, creds, ...) and resets the exec-state,
    /// around the new image `vm` whose segments end at `image_end`.
    pub fn exec_inherit(vm: VmaSpace, image_end: usize, other: &Proc, path: &str) -> Proc {
        let brk = BRK_START.max(page_align_up(image_end));
        let mut p = Proc {
            vm,
            brk_start: brk,
            brk_cur: brk,
            umask: other.umask,
            fs_base: 0,
            gs_base: 0,
            sig: SigState::new(),
            clear_child_tid: 0,
            robust_list: 0,
            rseq: (0, 0, 0),
            pgid: other.pgid,
            sid: other.sid,
            comm: [0u8; 16],
            rlimits: other.rlimits,
            dumpable: other.dumpable,
            no_new_privs: other.no_new_privs,
            child_subreaper: other.child_subreaper,
            pdeathsig: other.pdeathsig,
            keepcaps: other.keepcaps,
            cred: other.cred,
            groups: other.groups.clone(),
            personality: other.personality,
            mempolicy_mode: other.mempolicy_mode,
            mempolicy_mask: other.mempolicy_mask,
            seccomp: other.seccomp.clone(),
            traced: other.traced,
            nice: other.nice,
            ldt_used: other.ldt_used.clone(),
        };
        p.reset_on_exec(path);
        p
    }
}

static mut PROC: *mut Proc = core::ptr::null_mut();

/// Point the syscalls at `p` (the scheduler, on every switch).
pub fn set_current(p: *mut Proc) {
    // SAFETY: single CPU; only the scheduler writes this.
    unsafe { PROC = p };
}

/// Run `f` against the running process. Panics if none is installed (a
/// syscall before `/init` runs, which the checks never exercise).
pub fn with<T>(f: impl FnOnce(&mut Proc) -> T) -> T {
    // SAFETY: single CPU; the pointer is the running task's boxed `Proc`.
    let p = unsafe {
        if PROC.is_null() {
            panic!("proc::with before /init");
        }
        &mut *PROC
    };
    f(p)
}

/// Round `v` up to a page boundary.
pub fn page_align_up(v: usize) -> usize {
    (v + crate::mm::frame::FRAME_SIZE - 1) & !(crate::mm::frame::FRAME_SIZE - 1)
}
