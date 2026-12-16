//! Tasks: processes, the scheduler, fork, execve, exit and wait.
//!
//! Every task is a single-threaded process with its own kernel stack, saved
//! x87/SSE state and FS base, memory (`crate::proc::Proc`: address space,
//! brk, umask, ...) and files (`crate::syscall::proc::Proc`: fd table, cwd).
//! The CPU is shared cooperatively: a task runs until it blocks (`yield_now`
//! from a pipe read or write, `wait4`) or exits; there is no timer
//! preemption yet. A switch reloads CR3, points the syscall entry, the TSS and
//! the `with` accessors at the next task, swaps FPU state and FS base, then
//! swaps kernel stacks with `arch::syscall::switch`.
//!
//! A task that never ran starts at `syscall_exit` with a prepared
//! `UserFrame`, so a fork child "returns" from the same syscall with 0 and
//! `/init` starts at its entry point.

extern crate alloc;

use alloc::boxed::Box;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use crate::arch::syscall::{self as asys, FpuState, UserFrame};
use crate::syscall::errno::*;

/// Kernel stack per task.
const KSTACK_WORDS: usize = 32 * 1024 / 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Runnable,
    /// Blocked in a futex wait until a FUTEX_WAKE makes it runnable again.
    Blocked,
    /// Stopped by SIGSTOP; runs again on SIGCONT.
    Stopped,
    /// Exited; holds the wait status (`code << 8`, or the signal number).
    Zombie(i32),
    /// Auto-reaped on exit (clone(2) with exit_signal 0): not waitable, not
    /// schedulable. The task lingers (init never reaps it) but wait4/waitid
    /// skip it, so the parent sees ECHILD.
    Gone,
}

pub struct Task {
    /// The thread-group id (Linux's tgid): what getpid() and wait4 see.
    pub pid: u32,
    /// This task's thread id (Linux's tid): what gettid() and tgkill see.
    pub tid: u32,
    pub ppid: u32,
    pub state: State,
    kstack: Box<[u128; KSTACK_WORDS]>,
    /// The kernel RSP saved by `switch` while the task is not running.
    rsp: usize,
    fpu: Box<FpuState>,
    fs_base: u64,
    pub mem: Rc<crate::proc::Proc>,
    pub files: Rc<crate::syscall::proc::Proc>,
    /// The path the running image was exec'd from.
    pub exe: String,
    /// The argv of the current exec (Linux's `mm->arg_start`), for /proc/self/cmdline.
    pub argv: Vec<Vec<u8>>,
    /// CLONE_CHILD_CLEARTID: zeroed when the task exits.
    pub clear_child_tid: usize,
    /// set_tid_address's pointer (Linux's per-thread `set_child_tid`): zeroed
    /// and woken when THIS task exits. Per-task, not per-process: a thread's
    /// exit must not clear another thread's word.
    pub set_tid_ptr: usize,
    /// Debug: the futex word address this task is Blocked on (0 = none).
    pub futex_word: usize,
    /// ITIMER_REAL/alarm: microseconds left (0 = off), decremented by the
    /// timer interrupt; reaching 0 sends SIGALRM.
    pub timer_us: u64,
    /// A blocked syscall to re-run after the handler of an SA_RESTART signal
    /// returns (rt_sigreturn re-dispatches it).
    pub restart: Option<(u64, crate::syscall::Args)>,
    /// The tick at which a sleeping task wakes (0: not sleeping).
    pub sleep_ticks: u64,
    /// The signal sent to the parent when this task exits (clone(2)'s low
    /// flag bits). 0 means "no signal": the task is auto-reaped on exit and
    /// is not waitable, as Linux's clone(2) with exit_signal 0 behaves.
    pub exit_signal: i32,
    /// The registered `rseq` area for THIS task (Linux's rseq is per-task):
    /// address (0 = none), length and signature.
    pub rseq: (u64, u32, u32),
}

impl Task {
    fn kstack_top(&self) -> usize {
        self.kstack.as_ptr() as usize + KSTACK_WORDS * 16
    }
}

static mut TASKS: Vec<Box<Task>> = Vec::new();
/// Tid of the running task (0 before /init). Threads share a pid but not a
/// tid, so the scheduler tracks the running task by tid.
static mut CURRENT: u32 = 0;
static mut NEXT_PID: u32 = 1;
/// Where the boot context's RSP goes when /init first runs (never resumed).
static mut BOOT_RSP: usize = 0;
#[allow(static_mut_refs)]
fn tasks() -> &'static mut Vec<Box<Task>> {
    // SAFETY: single CPU, no preemption: only one kernel path runs at a time.
    unsafe { &mut TASKS }
}

fn index_of(pid: u32) -> Option<usize> {
    tasks().iter().position(|t| t.pid == pid)
}

/// The index of the task with this tid (unique; threads share a pid/tgid but
/// not a tid). The scheduler tracks the running task by tid.
fn index_of_tid(tid: u32) -> Option<usize> {
    tasks().iter().position(|t| t.tid == tid)
}

/// The running task's tid (what CURRENT stores). SAFETY: single CPU.
fn cur_tid() -> u32 {
    // SAFETY: plain read on a single CPU.
    unsafe { CURRENT }
}

/// True when a task with this pid exists.
pub fn has_pid(pid: u32) -> bool {
    index_of(pid).is_some()
}

/// Add `sig` to task `pid`'s pending set (recording si_code and, for SIGCHLD,
/// the child's pid/status). SIGKILL on a task that is not running terminates
/// it at once, as Linux does.
pub fn add_pending(pid: u32, sig: usize, code: i32, chld: Option<(u32, i32)>) {
    let bit = 1u64 << (sig - 1);
    if sig == crate::signal::SIGKILL && pid != current_pid() {
        if let Some(i) = index_of(pid) {
            let t = &mut tasks()[i];
            t.state = State::Zombie(sig as i32);
            for t2 in tasks().iter_mut() {
                if t2.ppid == pid {
                    t2.ppid = 1;
                }
            }
        }
        return;
    }
    if let Some(i) = index_of(pid) {
        let t = &mut tasks()[i];
        // SAFETY: single CPU; the group's shared Proc is not otherwise mutated
        // during this call, and threads of the group share this same Rc.
        let m: &mut crate::proc::Proc = unsafe { &mut *(alloc::rc::Rc::as_ptr(&t.mem) as *mut crate::proc::Proc) };
        m.sig.pending |= bit;
        m.sig.codes[sig - 1] = code;
        m.sig.from = current_pid();
        if let Some((cpid, st)) = chld {
            m.sig.chld_pid = cpid;
            m.sig.chld_status = st;
        }
    }
}

/// The running task's restart block (SA_RESTART), taken.
pub fn take_restart() -> Option<(u64, crate::syscall::Args)> {
    current().restart.take()
}

/// Record a syscall to re-run after the next handler returns.
pub fn set_restart(nr: u64, args: crate::syscall::Args) {
    current().restart = Some((nr, args));
}

/// One timer tick (10 ms at the 100 Hz PIT): count every task's
/// ITIMER_REAL/alarm down and send SIGALRM when it reaches zero.
pub fn tick_timers() {
    for t in tasks().iter_mut() {
        if t.timer_us > 0 {
            t.timer_us = t.timer_us.saturating_sub(10_000);
            if t.timer_us == 0 {
                crate::signal::deliver::send(t.pid, 14, crate::signal::deliver::SI_USER, None).ok();
            }
        }
    }
}

/// Stop the running task (SIGSTOP default action); never returns until
/// SIGCONT.
pub fn stop_current() -> ! {
    current().state = State::Stopped;
    match pick_next() {
        Some(i) => switch_to(i),
        None => crate::halt(),
    }
    unreachable!("a stopped task is never resumed here")
}

/// Wake every task stopped on `sig == SIGCONT` delivery: called by kill.
pub fn wake_stopped(pid: u32) {
    if let Some(i) = index_of(pid) {
        if tasks()[i].state == State::Stopped {
            tasks()[i].state = State::Runnable;
        }
    }
}

/// kill(2) target selection: pid > 0 is that process, pid == 0 the caller's
/// process group, pid < 0 the group -pid. Empty when no task matches.
pub fn signal_group(pid: i64) -> Vec<u32> {
    let ts = tasks();
    if pid > 0 {
        return ts.iter().filter(|t| t.pid as i64 == pid).map(|t| t.pid).collect();
    }
    let want = if pid == 0 {
        index_of(current_pid()).map_or(0, |i| ts[i].mem.pgid)
    } else {
        (-pid) as u32
    };
    ts.iter().filter(|t| t.mem.pgid == want).map(|t| t.pid).collect()
}

/// The running task's pid (Linux's tgid; also its tid for a single-threaded
/// process).
pub fn current_pid() -> u32 {
    current().pid
}

/// The running task's tid (Linux's gettid).
pub fn current_tid() -> u32 {
    cur_tid()
}

/// Is there a live task with this tid in this thread group? (tgkill's lookup.)
pub fn task_exists(tid: u32, tgid: u32) -> bool {
    // SAFETY: single CPU.
    unsafe { tasks().iter().any(|t| t.tid == tid && t.pid == tgid) }
}

/// The running task.
pub fn current() -> &'static mut Task {
    let i = index_of_tid(cur_tid()).expect("no current task");
    &mut tasks()[i]
}

/// The running task's parent pid (0 for /init).
pub fn current_ppid() -> u32 {
    current().ppid
}

/// A snapshot of the per-process fields /proc needs for `pid` (0 = current).
/// Copied out so the caller can format without holding the task lock.
pub struct ProcInfo {
    pub pid: u32,
    pub comm: [u8; 16],
    pub argv: Vec<Vec<u8>>,
    pub exe: String,
    pub cwd: String,
    pub ppid: u32,
    pub pgid: u32,
    pub sid: u32,
    pub uid: u32,
    pub euid: u32,
    pub suid: u32,
    pub fsuid: u32,
    pub gid: u32,
    pub egid: u32,
    pub sgid: u32,
    pub fsgid: u32,
    pub state: State,
    pub nice: i64,
}

/// Snapshot the process `pid` (0 = the running task), or None if it is gone.
pub fn proc_info(pid: u32) -> Option<ProcInfo> {
    let target = if pid == 0 { current_pid() } else { pid };
    // SAFETY: single CPU, no preemption during the snapshot.
    unsafe {
        let i = index_of(target)?;
        let t = &tasks()[i];
        Some(ProcInfo {
            pid: t.pid,
            comm: t.mem.comm,
            argv: t.argv.clone(),
            exe: t.exe.clone(),
            cwd: t.files.cwd.clone(),
            ppid: t.ppid,
            pgid: t.mem.pgid,
            sid: t.mem.sid,
            uid: t.mem.cred.uid,
            euid: t.mem.cred.euid,
            suid: t.mem.cred.suid,
            fsuid: t.mem.cred.fsuid,
            gid: t.mem.cred.gid,
            egid: t.mem.cred.egid,
            sgid: t.mem.cred.sgid,
            fsgid: t.mem.cred.fsgid,
            state: t.state,
            nice: t.mem.nice,
        })
    }
}

/// The pids of every live (not auto-reaped) task, in creation order.
pub fn all_pids() -> Vec<u32> {
    // SAFETY: single CPU.
    unsafe { tasks().iter().filter(|t| !matches!(t.state, State::Gone)).map(|t| t.pid).collect() }
}

/// DEBUG helpers.
#[allow(dead_code)]
fn hx32(v: u32) {
    for shift in (0..32).step_by(4).rev() {
        crate::serial::write_byte(b"0123456789abcdef"[((v >> shift) & 0xf) as usize]);
    }
}
#[allow(dead_code)]
fn hx64(v: u64) {
    for shift in (0..64).step_by(4).rev() {
        crate::serial::write_byte(b"0123456789abcdef"[((v >> shift) & 0xf) as usize]);
    }
}

fn new_kstack() -> Box<[u128; KSTACK_WORDS]> {
    // Built on the heap directly: a 32 KiB array would not fit the boot stack.
    let v: Vec<u128> = alloc::vec![0u128; KSTACK_WORDS];
    let b: Box<[u128]> = v.into_boxed_slice();
    // SAFETY: the slice has exactly KSTACK_WORDS elements.
    unsafe { Box::from_raw(Box::into_raw(b) as *mut [u128; KSTACK_WORDS]) }
}

/// Make `next` the running task: everything but the stack swap.
fn install(next: &mut Task) {
    next.mem.vm.space().activate();
    // SAFETY: the Rc interiors live as long as the task; single CPU.
    unsafe {
        let pm = Rc::as_ptr(&next.mem) as *mut crate::proc::Proc;
        crate::mm::vma::set_current_ptr(&raw mut (*pm).vm);
        crate::proc::set_current(pm);
        crate::syscall::proc::set_current(Rc::as_ptr(&next.files) as *mut crate::syscall::proc::Proc);
    }
    asys::set_kernel_stack(next.kstack_top());
    next.fpu.restore();
    asys::write_fs_base(next.fs_base);
    // SAFETY: single CPU.
    unsafe { CURRENT = next.tid };
}

/// Switch from the running task (if any) to the task at index `ni`.
fn switch_to(ni: usize) {
    let save: *mut usize = match index_of_tid(cur_tid()) {
        Some(ci) => {
            if ci == ni {
                return;
            }
            let c = &mut tasks()[ci];
            c.fpu.save();
            c.fs_base = asys::read_fs_base();
            &mut c.rsp
        }
        // SAFETY: only the address of the static is taken.
        None => unsafe { &raw mut BOOT_RSP },
    };
    let next = &mut tasks()[ni];
    install(next);
    let rsp = next.rsp;
    // SAFETY: `rsp` was saved by `switch` or built by `prepare_stack` on the
    // next task's live kernel stack; `save` points into a live Task (or BOOT_RSP).
    unsafe { asys::switch(save, rsp) };
}

/// The next runnable task after the running one, round robin. Sleeping tasks
/// (sleep_ticks in the future) are skipped.
fn pick_next() -> Option<usize> {
    let ts = tasks();
    let n = ts.len();
    let now = ticks();
    let start = index_of_tid(cur_tid()).map_or(0, |i| i + 1);
    (0..n)
        .map(|k| (start + k) % n)
        .find(|&i| ts[i].state == State::Runnable && ts[i].sleep_ticks <= now)
}

/// Let another runnable task run; returns when this task is picked again.
/// Blocking waits loop on this. With nothing runnable, halt until the next
/// timer tick.
pub fn yield_now() {
    loop {
        // cli spans pick_next AND switch_to so the timer cannot preempt
        // between them. Otherwise a task picked here could exit (become a
        // zombie) before we switch to it, and we would resume a zombie and
        // hit the "never resumed" unreachable. The target re-enables IF when
        // it is switched back to (right after its own switch_to returns).
        unsafe { core::arch::asm!("cli", options(nomem, preserves_flags)) };
        let picked = pick_next();
        if let Some(i) = picked {
            switch_to(i);
            unsafe { core::arch::asm!("sti", options(nomem, preserves_flags)) };
            return;
        }
        unsafe { core::arch::asm!("sti", options(nomem, preserves_flags)) };
        // SAFETY: interrupts on so the PIT wakes us; hlt returns on any IRQ.
        unsafe { core::arch::asm!("hlt", options(nomem, preserves_flags)) };
    }
}

/// The current tick count (100 Hz PIT ticks).
fn ticks() -> u64 {
    // SAFETY: single CPU; only the timer handler and syscall context touch it.
    unsafe { TICKS }
}

/// The monotonic millisecond clock derived from the 100 Hz PIT ticks; the
/// nanosleep/clock_nanosleep deadlines are measured against it.
pub fn ticks_ms() -> u64 {
    ticks() * 10
}

/// Sleep for `n` ticks (the timer wakes the task).
pub fn sleep(n: u64) {
    let t = current();
    t.sleep_ticks = ticks() + n;
    yield_now();
}

/// Ticks per scheduling slice.
const SLICE_N: u64 = 3;

/// The PIT timer tick: wake sleepers whose deadline passed and, every slice,
/// switch to the next runnable task.
pub fn timer_tick() {
    // SAFETY: single CPU; the timer handler is the only writer.
    unsafe {
        TICKS += 1;
        SLICE -= 1;
    }
    tick_timers();
    let now = ticks();
    let ts = tasks();
    for t in ts.iter_mut() {
        if t.sleep_ticks != 0 && t.sleep_ticks <= now {
            t.sleep_ticks = 0;
        }
    }
    // SAFETY: single CPU; the timer handler is the only writer.
    let slice = unsafe { SLICE };
    if slice == 0 {
        unsafe { SLICE = SLICE_N };
        hang_dump();
        // Only preempt a runnable task: switching away from a task that is
        // exiting (Zombie/Gone) would resume it later and hit the
        // "never resumed" unreachable.
        if current().state == State::Runnable {
            if let Some(i) = pick_next() {
                switch_to(i);
            }
        }
    }
}

/// Debug: after 4000 ticks (40 s) with the program still running, dump every
/// task's state and the word each Blocked task waits on, once.
static mut HANG_DUMPED: bool = false;
fn hang_dump() {
    // SAFETY: single CPU; timer handler context.
    unsafe {
        if HANG_DUMPED || TICKS < 1500 {
            return;
        }
        HANG_DUMPED = true;
        crate::serial::write_bytes(b"\n@@HANGDUMP\n");
        dec(tasks().len() as u32);
        crate::serial::write_bytes(b" cur=");
        dec(unsafe { CURRENT });
        crate::serial::write_bytes(b" next=");
        dec(unsafe { NEXT_PID });
        for t in tasks().iter() {
            crate::serial::write_bytes(b"T pid=");
            dec(t.pid);
            crate::serial::write_bytes(b" tid=");
            dec(t.tid);
            crate::serial::write_bytes(b" st=");
            dec(match t.state {
                State::Runnable => 0,
                State::Blocked => 1,
                State::Stopped => 2,
                State::Zombie(_) => 3,
                State::Gone => 4,
            });
            crate::serial::write_bytes(b" fw=");
            hex64(t.futex_word as u64);
            if t.state == State::Blocked && t.futex_word != 0 {
                let mut w = [0u8; 4];
                if crate::uaccess::copy_from_user(w.as_mut_ptr(), t.futex_word, 4) == 0 {
                    crate::serial::write_bytes(b" word=");
                    hex(u32::from_ne_bytes(w));
                }
                if t.futex_word >= 8 {
                    let mut b = [0u8; 16];
                    if crate::uaccess::copy_from_user(b.as_mut_ptr(), t.futex_word - 8, 16) == 0 {
                        crate::serial::write_bytes(b" ctx=");
                        for i in 0..4 {
                            let mut ww = [0u8; 4];
                            ww.copy_from_slice(&b[i * 4..i * 4 + 4]);
                            hex64(u32::from_ne_bytes(ww) as u64);
                            crate::serial::write_byte(b' ');
                        }
                    }
                }
            }
            crate::serial::write_bytes(b"\n");
            // The task's saved user frame lives at the top of its kernel stack.
            let f = unsafe {
                &*((t.kstack_top() - crate::arch::syscall::USER_FRAME_SIZE) as *const crate::arch::syscall::UserFrame)
            };
            crate::serial::write_bytes(b" rip=");
            hex64(f.rip);
            crate::serial::write_bytes(b" rsp=");
            hex64(f.rsp);
        }
        crate::syscall::sys::futex::dump_waiters();
    }
}

fn hex(v: u32) {
    for shift in (28..32).rev() {
        crate::serial::write_byte(b"0123456789abcdef"[((v >> shift) & 0xf) as usize]);
    }
}
fn dec(v: u32) {
    if v == 0 {
        crate::serial::write_byte(b'0');
        return;
    }
    let mut b = [0u8; 10];
    let mut i = 10;
    let mut v = v;
    while v > 0 {
        i -= 1;
        b[i] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    crate::serial::write_bytes(&b[i..]);
}
fn hex64(v: u64) {
    for shift in (0..16).rev() {
        crate::serial::write_byte(b"0123456789abcdef"[((v >> (shift * 4)) & 0xf) as usize]);
    }
}
pub fn hex64_pub(v: u64) {
    hex64(v);
}
pub fn dec_pub(v: u32) {
    dec(v);
}

/// Make a blocked task runnable again (FUTEX_WAKE). Waiters are identified by
/// tid (threads share a tgid, so pid would be ambiguous).
pub fn futex_unblock(tid: u32) {
    // SAFETY: single CPU.
    unsafe {
        if let Some(t) = tasks().iter_mut().find(|t| t.tid == tid) {
            if t.state == State::Blocked {
                t.state = State::Runnable;
            }
        }
    }
}

static mut TICKS: u64 = 0;
static mut SLICE: u64 = SLICE_N;

/// Create /init (pid 1) from a loaded image and run it. Never returns.
pub fn start_init(vm: crate::mm::vma::VmaSpace, loaded: &crate::exec::Loaded, files: crate::syscall::proc::Proc) -> ! {
    let mem = Rc::new(crate::proc::Proc::new(vm, loaded.image_end));
    let frame = UserFrame { rip: loaded.entry as u64, rsp: loaded.rsp as u64, rflags: 0x202, ..Default::default() };
    let pid = alloc_pid();
    let mut t = Box::new(Task {
        pid,
        tid: pid,
        ppid: 0,
        state: State::Runnable,
        kstack: new_kstack(),
        rsp: 0,
        fpu: Box::new(FpuState::initial()),
        fs_base: 0,
        mem,
        files: Rc::new(files),
        exe: String::from("/init"),
        argv: alloc::vec![Vec::from("/init")],
        clear_child_tid: 0,
        set_tid_ptr: 0,
        futex_word: 0,
        timer_us: 0,
        restart: None,
        sleep_ticks: 0,
        exit_signal: SIGCHLD as i32,
        rseq: (0, 0, 0),
    });
    t.rsp = asys::prepare_stack(t.kstack_top(), &frame);
    tasks().push(t);
    let i = tasks().len() - 1;
    switch_to(i);
    unreachable!("the boot context is never resumed")
}

fn alloc_pid() -> u32 {
    // SAFETY: single CPU.
    unsafe {
        let p = NEXT_PID;
        NEXT_PID += 1;
        p
    }
}

pub const CLONE_VM: u64 = 0x100;
pub const CLONE_VFORK: u64 = 0x4000;
pub const CLONE_THREAD: u64 = 0x10000;
pub const CLONE_SETTLS: u64 = 0x80000;
pub const CLONE_PARENT_SETTID: u64 = 0x100000;
pub const CLONE_CHILD_CLEARTID: u64 = 0x200000;
pub const CLONE_CHILD_SETTID: u64 = 0x1000000;
/// SIGCHLD: the exit signal fork(2)/vfork(2) give their child (clone(2) carries
/// it in the low flag bits instead).
pub const SIGCHLD: u64 = 17;

/// fork/vfork/clone: a new task. CLONE_VM (threads) shares the address space
/// and file table with the parent and joins its thread group (tgid = parent's
/// pid, new tid); a plain fork copies both eagerly. Returns the child's tid
/// to the parent; the child returns 0 from the same syscall.
pub fn fork(flags: u64, exit_signal: i32, newsp: usize, ptid: usize, ctid: usize, tls: u64) -> isize {
    let pid = alloc_pid();
    let parent = current();
    // A thread joins the parent's thread group: tgid = parent's pid, tid = new.
    let is_thread = flags & CLONE_THREAD != 0;
    let tgid = if is_thread { parent.pid } else { pid };
    let mut frame = *asys::user_frame();
    frame.rax = 0;
    if newsp != 0 {
        frame.rsp = newsp as u64;
    }
    let mut fpu = Box::new(FpuState::initial());
    fpu.save();
    let fs_base = if flags & CLONE_SETTLS != 0 { tls } else { asys::read_fs_base() };
    // CLONE_VM (threads) shares the address space and the file table with the
    // parent; a plain fork copies both.
    let (mem, files) = if flags & CLONE_VM != 0 {
        (Rc::clone(&parent.mem), Rc::clone(&parent.files))
    } else {
        (Rc::new((*parent.mem).clone()), Rc::new(parent.files.fork_clone()))
    };
    if flags & CLONE_CHILD_SETTID != 0 && ctid != 0 {
        // SAFETY: single CPU; the space is shared but nothing else runs here.
        unsafe { (*vm_ptr(&mem)).write_bytes(ctid, &(pid as i32).to_le_bytes()) };
    }
    if flags & CLONE_PARENT_SETTID != 0 && ptid != 0 {
        let v = pid as i32;
        crate::uaccess::copy_to_user(ptid, &v as *const i32 as *const u8, 4);
    }
    let mut t = Box::new(Task {
        pid: tgid,
        tid: pid,
        ppid: parent.pid,
        state: State::Runnable,
        kstack: new_kstack(),
        rsp: 0,
        fpu,
        fs_base,
        mem,
        files,
        exe: parent.exe.clone(),
        argv: parent.argv.clone(),
        clear_child_tid: if flags & CLONE_CHILD_CLEARTID != 0 { ctid } else { 0 },
        set_tid_ptr: 0,
        futex_word: 0,
        timer_us: 0,
        restart: None,
        sleep_ticks: 0,
        // Threads are never wait4-able (Linux without __WALL), whatever
        // exit_signal glibc passed.
        exit_signal: if is_thread { 0 } else { exit_signal },
        rseq: (0, 0, 0),
    });
    t.rsp = asys::prepare_stack(t.kstack_top(), &frame);
    tasks().push(t);
    if flags & CLONE_VFORK != 0 {
        // The parent sleeps until the child execs or exits; running the child
        // until it blocks or finishes is close enough (it exec's at once).
        if let Some(i) = index_of(pid) {
            switch_to(i);
        }
    }
    pid as isize
}

/// End the running task with wait status `status` (`code << 8` for exit,
/// the signal number for a fatal signal). Never returns.
pub fn exit_current(status: i32) -> ! {
    let me = current();
    if me.pid == 1 {
        // Linux panics when init exits; the checks have stopped reading by now.
        crate::halt();
    }
    if me.clear_child_tid != 0 {
        let z = 0i32;
        crate::uaccess::copy_to_user(me.clear_child_tid, &z as *const i32 as *const u8, 4);
        // pthread_join waits on this word: wake it (CLONE_CHILD_CLEARTID).
        crate::syscall::sys::futex::wake_addr(me.clear_child_tid, 1);
    }
    // set_tid_address's word (this task's own set_child_tid), if any: same
    // zero-and-wake. Per-task: a thread's exit must not clear another's word.
    if me.set_tid_ptr != 0 {
        let z = 0i32;
        crate::uaccess::copy_to_user(me.set_tid_ptr, &z as *const i32 as *const u8, 4);
        crate::syscall::sys::futex::wake_addr(me.set_tid_ptr, 1);
    }
    // Close every fd now so pipe readers see EOF; a thread (shared file table)
    // leaves the descriptors open, as Linux does. Memory goes when reaped
    // (its page tables are still loaded in CR3 until the switch below).
    if Rc::strong_count(&me.files) == 1 {
        // SAFETY: unique owner; single CPU.
        unsafe { Rc::get_mut(&mut me.files).unwrap_unchecked().fds = crate::fs::vfs::FdTable::new() };
    }
    let my_pid = me.pid;
    let parent_pid = me.ppid;
    let exit_signal = me.exit_signal;
    let auto_reap = exit_signal == 0;
    for t in tasks().iter_mut() {
        if t.ppid == my_pid {
            t.ppid = 1;
        }
    }
    // SAFETY: the Gone/Zombie transition and the switch away must not be
    // preempted by the timer, or the exiting task can be resumed later and
    // hit the "never resumed" unreachable. The task we switch to re-enables
    // IF in its own yield_now.
    unsafe { core::arch::asm!("cli", options(nomem, preserves_flags)) };
    if auto_reap {
        // clone(2) with exit_signal 0: no signal, not waitable by the parent.
        // Mark it Gone: wait4/waitid skip it (parent sees ECHILD) and the
        // scheduler never picks it. It is never freed (init does not reap).
        current().state = State::Gone;
        match pick_next() {
            Some(i) => switch_to(i),
            None => crate::halt(),
        }
        unreachable!("a gone task is never resumed")
    }
    current().state = State::Zombie(status);
    if exit_signal != 0 {
        // SIGCHLD to the parent (Linux's wake_up_parent after change_pid).
        add_pending(parent_pid, exit_signal as usize, crate::signal::deliver::CLD_EXITED, Some((my_pid, status)));
    }
    match pick_next() {
        Some(i) => switch_to(i),
        None => crate::halt(), // nothing left to run
    }
    unreachable!("a zombie is never resumed")
}

/// exit_group(2): end every task of the calling thread group. The group stays
/// waitable by its parent: the group-leader task becomes a reapable zombie and
/// the other threads go Gone. The machine stops when /init's group goes.
pub fn exit_group(status: i32) -> ! {
    let tgid = current().pid;
    let parent_pid = current().ppid;
    let exit_signal = current().exit_signal;
    if tgid == 1 {
        // Linux panics when init exits; the checks have stopped reading by now.
        crate::halt();
    }
    // Wake anyone waiting on this group's clear_child_tid / set_tid_address.
    {
        let me = current();
        if me.clear_child_tid != 0 {
            let z = 0i32;
            crate::uaccess::copy_to_user(me.clear_child_tid, &z as *const i32 as *const u8, 4);
            crate::syscall::sys::futex::wake_addr(me.clear_child_tid, 1);
        }
        if me.set_tid_ptr != 0 {
            let z = 0i32;
            crate::uaccess::copy_to_user(me.set_tid_ptr, &z as *const i32 as *const u8, 4);
            crate::syscall::sys::futex::wake_addr(me.set_tid_ptr, 1);
        }
    }
    // Reparent the group's children to init, as exit_current does for one task.
    // SAFETY: the Gone/Zombie transition, the SIGCHLD send and the switch away
    // must not be preempted by the timer; the task we switch to re-enables IF.
    unsafe { core::arch::asm!("cli", options(nomem, preserves_flags)) };
    for t in tasks().iter_mut() {
        if t.ppid == tgid {
            t.ppid = 1;
        }
    }
    // End every thread of the group. The group must stay waitable by its
    // parent: the group-leader task (tid == tgid) becomes a reapable zombie;
    // the other threads go Gone (never resumed, never separately reaped, as
    // Linux's non-leader threads are without __WALL).
    let mut leader = false;
    for t in tasks().iter_mut() {
        if t.pid == tgid {
            if t.tid == tgid {
                t.state = State::Zombie(status);
                leader = true;
            } else {
                t.state = State::Gone;
            }
        }
    }
    if !leader {
        // The leader task is already gone/reaped: make the caller the reapable
        // zombie so the parent still observes the group's exit.
        current().state = State::Zombie(status);
    }
    if exit_signal != 0 {
        // SIGCHLD to the parent (Linux's wake_up_parent after change_pid).
        add_pending(parent_pid, exit_signal as usize, crate::signal::deliver::CLD_EXITED, Some((tgid, status)));
    }
    // Close the shared fd table if this group uniquely owned it (a thread with
    // shared descriptors leaves them open, as Linux does).
    {
        let me = current();
        if Rc::strong_count(&me.files) == 1 {
            // SAFETY: unique owner; single CPU.
            unsafe { Rc::get_mut(&mut me.files).unwrap_unchecked().fds = crate::fs::vfs::FdTable::new() };
        }
    }
    match pick_next() {
        Some(i) => switch_to(i),
        None => crate::halt(), // nothing left to run
    }
    unreachable!("an exit_group task is never resumed")
}

const WNOHANG: usize = 1;
const WUNTRACED: usize = 2;
const WSTOPPED: usize = 2;
const WEXITED: usize = 4;
const WCONTINUED: usize = 8;
const WNOTHREAD: usize = 0x2000_0000;
const WALL: usize = 0x4000_0000;
const WCLONE: usize = 0x8000_0000;

/// wait4(pid, wstatus, options, rusage).
pub fn wait4(pid: i64, wstatus: usize, options: usize, rusage: usize) -> isize {
    if options & !(WNOHANG | WUNTRACED | WCONTINUED | WNOTHREAD | WALL | WCLONE) != 0 {
        return -EINVAL;
    }
    if pid == i32::MIN as i64 {
        return -ESRCH;
    }
    let me = current_pid();
    loop {
        let matches = |t: &Task| t.ppid == me && !matches!(t.state, State::Gone) && (pid <= 0 || t.pid as i64 == pid);
        let ts = tasks();
        if !ts.iter().any(|t| matches(t)) {
            return -ECHILD;
        }
        if let Some(i) = ts.iter().position(|t| matches(t) && matches!(t.state, State::Zombie(_))) {
            let State::Zombie(status) = ts[i].state else { unreachable!() };
            let cpid = ts[i].pid;
            if wstatus != 0 && crate::uaccess::copy_to_user(wstatus, &status as *const i32 as *const u8, 4) != 0 {
                return -EFAULT;
            }
            if rusage != 0 {
                let z = [0u8; 144];
                if crate::uaccess::copy_to_user(rusage, z.as_ptr(), z.len()) != 0 {
                    return -EFAULT;
                }
            }
            // Reap: frees its memory, page tables and kernel stack.
            let t = ts.remove(i);
            drop(t);
            return cpid as isize;
        }
        if options & WNOHANG != 0 {
            return 0;
        }
        if crate::signal::deliver::sig_ready() {
            return -EINTR;
        }
        if pick_next().map_or(true, |i| tasks()[i].pid == me) {
            // Nobody else can run: the children are all blocked forever.
            return -ECHILD;
        }
        yield_now();
    }
}

/// waitid(which, upid, infop, options, ru). Returns 0 after reaping one
/// matching zombie and filling `infop` with a SIGCHLD/CLD_EXITED siginfo.
pub fn waitid(which: i32, upid: i32, infop: usize, options: usize, ru: usize) -> isize {
    if which != 0 && which != 1 && which != 2 {
        return -EINVAL;
    }
    if options & !(WNOHANG | WUNTRACED | WCONTINUED | WEXITED | WALL) != 0 {
        return -EINVAL;
    }
    if options & (WEXITED | WSTOPPED | WCONTINUED) == 0 {
        return -EINVAL;
    }
    let me = current_pid();
    loop {
        let matches = |t: &Task| t.ppid == me && !matches!(t.state, State::Gone) && (which != 1 || t.pid as i32 == upid);
        let ts = tasks();
        if !ts.iter().any(|t| matches(t)) {
            return -ECHILD;
        }
        if let Some(i) = ts.iter().position(|t| matches(t) && matches!(t.state, State::Zombie(_))) {
            let State::Zombie(status) = ts[i].state else { unreachable!() };
            if infop != 0 {
                // x86-64 siginfo: ssi_signo@0, ssi_errno@4, ssi_code@8,
                // then _sifields at 16 (8-aligned): si_pid@16, si_uid@20,
                // si_status@24. 128 bytes, zeroed like clear_siginfo().
                let mut si = [0u8; 128];
                si[0..4].copy_from_slice(&17i32.to_le_bytes()); // SIGCHLD
                si[8..12].copy_from_slice(&1i32.to_le_bytes()); // CLD_EXITED
                si[16..20].copy_from_slice(&(ts[i].pid as i32).to_le_bytes());
                si[20..24].copy_from_slice(&0i32.to_le_bytes()); // reporter uid
                let code = if status & 0x7f != 0 { status & 0x7f } else { (status >> 8) & 0xff };
                si[24..28].copy_from_slice(&(code as i32).to_le_bytes());
                if crate::uaccess::copy_to_user(infop, si.as_ptr(), si.len()) != 0 {
                    return -EFAULT;
                }
            }
            if ru != 0 {
                let z = [0u8; 144];
                if crate::uaccess::copy_to_user(ru, z.as_ptr(), z.len()) != 0 {
                    return -EFAULT;
                }
            }
            // Reap: frees its memory, page tables and kernel stack.
            let t = ts.remove(i);
            drop(t);
            return 0;
        }
        if options & WNOHANG != 0 {
            return 0;
        }
        if crate::signal::deliver::sig_ready() {
            return -EINTR;
        }
        if pick_next().map_or(true, |i| tasks()[i].pid == me) {
            // Nobody else can run: the children are all blocked forever.
            return -ECHILD;
        }
        yield_now();
    }
}

/// Copy a NULL-terminated array of user string pointers (argv/envp).
fn user_strings(ptr: usize) -> Result<Vec<Vec<u8>>, isize> {
    let mut out = Vec::new();
    if ptr == 0 {
        return Ok(out);
    }
    let mut total = 0usize;
    loop {
        let mut p: u64 = 0;
        if crate::uaccess::copy_from_user(&mut p as *mut u64 as *mut u8, ptr + out.len() * 8, 8) != 0 {
            return Err(EFAULT);
        }
        if p == 0 {
            return Ok(out);
        }
        let s = exec_string(p as usize)?;
        total += s.len() + 1 + 8;
        if total > 2 * 1024 * 1024 {
            return Err(E2BIG);
        }
        out.push(s);
    }
}

/// One exec argv/envp string: Linux allows up to MAX_ARG_STRLEN (32 pages);
/// a longer single string is E2BIG, not ENAMETOOLONG.
fn exec_string(ptr: usize) -> Result<Vec<u8>, isize> {
    const MAX_ARG_STRLEN: usize = 32 * 4096;
    let mut v = Vec::new();
    let mut i = 0;
    loop {
        let mut b = [0u8; 1];
        let r = crate::uaccess::copy_from_user(b.as_mut_ptr(), ptr + i, 1);
        if r != 0 {
            return Err(EFAULT);
        }
        if b[0] == 0 {
            return Ok(v);
        }
        v.push(b[0]);
        i += 1;
        if i > MAX_ARG_STRLEN {
            return Err(E2BIG);
        }
    }
}

/// execve(path, argv, envp): replace the running image.
pub fn execve(path_ptr: usize, argv_ptr: usize, envp_ptr: usize) -> isize {
    let path = match crate::syscall::proc::user_path(path_ptr) {
        Ok(p) => p,
        Err(e) => return -e,
    };
    let argv = match user_strings(argv_ptr) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    let envp = match user_strings(envp_ptr) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    if path.is_empty() {
        return -ENOENT;
    }
    match exec_path(&path, argv, &envp, 0) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}

/// Look up `path`, check it can be executed and return its bytes.
fn read_executable(path: &str) -> Result<Vec<u8>, isize> {
    let ino = crate::syscall::proc::with(|p| {
        let full = crate::syscall::proc::absolute(p, path);
        crate::fs::vfs::resolve_e(&p.root, &full)
    })?;
    exec_bytes(&ino)
}

/// The executable bytes of an already-resolved inode: a directory or a file
/// without any execute bit is EACCES, as Linux reports for exec.
fn exec_bytes(ino: &crate::fs::vfs::InodeRef) -> Result<Vec<u8>, isize> {
    use crate::fs::vfs::InodeKind;
    let i = ino.borrow();
    match i.kind {
        InodeKind::Dir => return Err(EACCES),
        InodeKind::File => {}
        _ => return Err(EACCES),
    }
    if i.mode & 0o111 == 0 {
        return Err(EACCES);
    }
    Ok(i.data.clone())
}

/// execveat(dfd, pathname, argv, envp, flags): like execve but the path is
/// resolved against `dfd` (or, with AT_EMPTY_PATH and an empty pathname, the
/// fd itself — e.g. a memfd).
pub fn execveat(dfd: i64, path_ptr: usize, argv_ptr: usize, envp_ptr: usize, flags: u32) -> isize {
    const AT_EMPTY_PATH: u32 = 0x1000;
    let pathname = match crate::syscall::proc::user_path(path_ptr) {
        Ok(p) => p,
        Err(e) => return -e,
    };
    let argv = match user_strings(argv_ptr) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    let envp = match user_strings(envp_ptr) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    if flags & !AT_EMPTY_PATH != 0 {
        return -EINVAL;
    }
    let (data, name) = match crate::syscall::proc::with(|p| -> Result<(Vec<u8>, String), isize> {
        if pathname.is_empty() {
            if flags & AT_EMPTY_PATH == 0 {
                return Err(ENOENT);
            }
            let of = p.fds.get(dfd as u32).ok_or(EBADF)?;
            let ino = of.inode.clone();
            return Ok((exec_bytes(&ino)?, String::from("<execveat>")));
        }
        if pathname.starts_with('/') {
            let ino = crate::fs::vfs::resolve_e(&p.root, &pathname)?;
            return Ok((exec_bytes(&ino)?, pathname));
        }
        if crate::syscall::proc::dirfd_is_cwd(dfd) {
            let full = crate::syscall::proc::absolute(p, &pathname);
            let ino = crate::fs::vfs::resolve_e(&p.root, &full)?;
            return Ok((exec_bytes(&ino)?, full));
        }
        let of = p.fds.get(dfd as u32).ok_or(EBADF)?;
        let base = of.inode.clone();
        let ino = crate::fs::vfs::resolve_e(&base, &pathname)?;
        Ok((exec_bytes(&ino)?, pathname))
    }) {
        Ok(v) => v,
        Err(e) => return -e,
    };
    match exec_data(&data, &name, argv, &envp, 0) {
        Ok(()) => 0,
        Err(e) => -e,
    }
}

fn exec_path(path: &str, argv: Vec<Vec<u8>>, envp: &[Vec<u8>], depth: usize) -> Result<(), isize> {
    let data = read_executable(path)?;
    exec_data(&data, path, argv, envp, depth)
}

/// The shared body of execve/execveat once the executable bytes are in hand:
/// expand a `#!` script, else load the ELF and switch to it. `name` becomes
/// the new image's path.
fn exec_data(data: &[u8], name: &str, argv: Vec<Vec<u8>>, envp: &[Vec<u8>], depth: usize) -> Result<(), isize> {
    if data.starts_with(b"#!") {
        if depth >= 4 {
            return Err(ELOOP);
        }
        // "#!interp [arg]": argv becomes interp [arg] path argv[1..].
        let line_end = data.iter().position(|&b| b == b'\n').unwrap_or(data.len()).min(256);
        let line = core::str::from_utf8(&data[2..line_end]).map_err(|_| ENOEXEC)?.trim();
        let (interp, arg) = match line.find([' ', '\t']) {
            Some(k) => (&line[..k], Some(line[k..].trim())),
            None => (line, None),
        };
        if interp.is_empty() {
            return Err(ENOEXEC);
        }
        let mut nargv: Vec<Vec<u8>> = Vec::new();
        nargv.push(interp.as_bytes().to_vec());
        if let Some(a) = arg.filter(|a| !a.is_empty()) {
            nargv.push(a.as_bytes().to_vec());
        }
        nargv.push(name.as_bytes().to_vec());
        nargv.extend(argv.into_iter().skip(1));
        let interp = String::from(interp);
        return exec_path(&interp, nargv, envp, depth + 1);
    }
    if !crate::exec::is_elf(&data) {
        return Err(ENOEXEC);
    }
    // A dynamic binary: read its PT_INTERP loader (if any) and pass it on.
    let interp = match crate::exec::interp_path(&data) {
        Some(p) => {
            let path = match core::str::from_utf8(&p) {
                Ok(s) => s,
                Err(_) => return Err(ENOEXEC),
            };
            let bytes = read_executable(path)?;
            Some(bytes)
        }
        None => None,
    };
    let mut vm = crate::mm::vma::VmaSpace::new().map_err(|_| ENOMEM)?;
    let av: Vec<&[u8]> = argv.iter().map(|v| v.as_slice()).collect();
    let ev: Vec<&[u8]> = envp.iter().map(|v| v.as_slice()).collect();
    let loaded = crate::exec::load(&mut vm, &data, interp.as_deref(), &av, &ev, name.as_bytes()).map_err(|e| match e {
        crate::exec::LoadError::OutOfMemory => ENOMEM,
        _ => ENOEXEC,
    })?;
    // Point of no return: switch to the new image.
    let t = current();
    vm.space().activate();
    // SAFETY: single CPU; the task owns its Proc.
    unsafe {
        Rc::get_mut(&mut t.mem).unwrap_unchecked().exec_replace(vm, loaded.image_end, name);
        crate::mm::vma::set_current_ptr(vm_ptr(&t.mem));
    }
    // SAFETY: single CPU; the task owns its file table (or shares it, and
    // exec from a non-main thread is out of scope for the checks).
    unsafe {
        let pf = Rc::as_ptr(&t.files) as *mut crate::syscall::proc::Proc;
        for fd in (*pf).fds.cloexec_fds() {
            (*pf).fds.close(fd);
        }
    }
    t.exe = String::from(name);
    t.argv = argv;
    t.clear_child_tid = 0;
    t.set_tid_ptr = 0;
    t.rseq = (0, 0, 0);
    t.fs_base = 0;
    asys::write_fs_base(0);
    FpuState::initial().restore();
    let f = asys::user_frame();
    *f = UserFrame { rip: loaded.entry as u64, rsp: loaded.rsp as u64, rflags: 0x202, ..Default::default() };
    Ok(())
}

/// Raw pointer to a shared Proc's VMA list (single CPU).
fn vm_ptr(rc: &Rc<crate::proc::Proc>) -> *mut crate::mm::vma::VmaSpace {
    // SAFETY: single CPU; the Rc interior outlives the call.
    unsafe { &raw mut (*(Rc::as_ptr(rc) as *mut crate::proc::Proc)).vm }
}
