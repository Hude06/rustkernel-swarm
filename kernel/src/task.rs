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
use alloc::string::String;
use alloc::vec::Vec;

use crate::arch::syscall::{self as asys, FpuState, UserFrame};
use crate::syscall::errno::*;

/// Kernel stack per task.
const KSTACK_WORDS: usize = 32 * 1024 / 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Runnable,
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
    pub pid: u32,
    pub ppid: u32,
    pub state: State,
    kstack: Box<[u128; KSTACK_WORDS]>,
    /// The kernel RSP saved by `switch` while the task is not running.
    rsp: usize,
    fpu: Box<FpuState>,
    fs_base: u64,
    pub mem: Box<crate::proc::Proc>,
    pub files: Box<crate::syscall::proc::Proc>,
    /// The path the running image was exec'd from.
    pub exe: String,
    /// The argv of the current exec (Linux's `mm->arg_start`), for /proc/self/cmdline.
    pub argv: Vec<Vec<u8>>,
    /// CLONE_CHILD_CLEARTID: zeroed when the task exits.
    pub clear_child_tid: usize,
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
    /// CPU affinity mask (bit per CPU; all ones = every CPU).
    pub affinity: u64,
    /// The CPU index this task runs on (u32::MAX = not running anywhere).
    pub cpu: u32,
}

impl Task {
    fn kstack_top(&self) -> usize {
        self.kstack.as_ptr() as usize + KSTACK_WORDS * 16
    }
}

static mut TASKS: Vec<Box<Task>> = Vec::new();
/// Pid of the task running per CPU (0 before that CPU has a task); see
/// `crate::arch::smp::Cpu::current`.
static mut NEXT_PID: u32 = 1;
/// Where the boot context's RSP goes when /init first runs (never resumed).
static mut BOOT_RSP: usize = 0;
/// The global task-list lock. Held with interrupts off (see `with_tasks`);
/// `DEPTH` makes it recursive for same-CPU nesting (the timer handler calls
/// into signal delivery inside a locked section).
static TLK: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static mut TLK_DEPTH: usize = 0;

#[inline]
fn tlock() {
    // SAFETY: callers hold interrupts off (with_tasks) or are the single CPU.
    unsafe {
        if TLK_DEPTH == 0 {
            while TLK.swap(true, core::sync::atomic::Ordering::Acquire) {
                core::hint::spin_loop();
            }
        }
        TLK_DEPTH += 1;
    }
}

#[inline]
fn tunlock() {
    // SAFETY: as `tlock`.
    unsafe {
        TLK_DEPTH -= 1;
        if TLK_DEPTH == 0 {
            TLK.store(false, core::sync::atomic::Ordering::Release);
        }
    }
}

/// Run `f` on the task list with the lock held and interrupts off, restoring
/// the caller's IF state afterwards.
fn with_tasks<R>(f: impl FnOnce(&mut Vec<Box<Task>>) -> R) -> R {
    let flags: u64;
    // SAFETY: pushfq/pop and cli/sti around the critical section.
    unsafe {
        core::arch::asm!("pushfq", "pop {0:x}", out(reg) flags, options(nomem, nostack, preserves_flags));
        core::arch::asm!("cli", options(nomem, preserves_flags));
    }
    tlock();
    let r = f(tasks());
    tunlock();
    // SAFETY: restore IF if the caller had it on.
    unsafe {
        if flags & (1 << 9) != 0 {
            core::arch::asm!("sti", options(nomem, preserves_flags));
        }
    }
    r
}
#[allow(static_mut_refs)]
fn tasks() -> &'static mut Vec<Box<Task>> {
    // SAFETY: every access goes through `with_tasks` (lock + interrupts off)
    // or runs on the one CPU that owns the task being touched.
    unsafe { &mut TASKS }
}

fn index_of(pid: u32) -> Option<usize> {
    tasks().iter().position(|t| t.pid == pid)
}

/// True when a task with this pid exists.
pub fn has_pid(pid: u32) -> bool {
    with_tasks(|ts| ts.iter().any(|t| t.pid == pid))
}

/// Add `sig` to task `pid`'s pending set (recording si_code and, for SIGCHLD,
/// the child's pid/status). SIGKILL on a task that is not running terminates
/// it at once, as Linux does.
pub fn add_pending(pid: u32, sig: usize, code: i32, chld: Option<(u32, i32)>) {
    let bit = 1u64 << (sig - 1);
    with_tasks(|ts| {
        if sig == crate::signal::SIGKILL && pid != current_pid() {
            if let Some(i) = ts.iter().position(|t| t.pid == pid) {
                let t = &mut ts[i];
                t.state = State::Zombie(sig as i32);
                for t2 in ts.iter_mut() {
                    if t2.ppid == pid {
                        t2.ppid = 1;
                    }
                }
            }
            return;
        }
        if let Some(i) = ts.iter().position(|t| t.pid == pid) {
            ts[i].mem.sig.pending |= bit;
            ts[i].mem.sig.codes[sig - 1] = code;
            ts[i].mem.sig.from = current_pid();
            if let Some((cpid, st)) = chld {
                ts[i].mem.sig.chld_pid = cpid;
                ts[i].mem.sig.chld_status = st;
            }
        }
    });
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
    let cpu = crate::arch::smp::this().index as usize;
    match with_tasks(|_| pick_raw(cpu)) {
        Some(i) => switch_to(i),
        None => crate::halt(),
    }
    unreachable!("a stopped task is never resumed here")
}

/// Wake every task stopped on `sig == SIGCONT` delivery: called by kill.
pub fn wake_stopped(pid: u32) {
    with_tasks(|ts| {
        if let Some(i) = ts.iter().position(|t| t.pid == pid) {
            if ts[i].state == State::Stopped {
                ts[i].state = State::Runnable;
            }
        }
    });
    crate::arch::smp::kick(crate::arch::smp::cpu_mask());
}

/// kill(2) target selection: pid > 0 is that process, pid == 0 the caller's
/// process group, pid < 0 the group -pid. Empty when no task matches.
pub fn signal_group(pid: i64) -> Vec<u32> {
    with_tasks(|ts| {
        if pid > 0 {
            return ts.iter().filter(|t| t.pid as i64 == pid).map(|t| t.pid).collect();
        }
        let want = if pid == 0 {
            index_of(current_pid()).map_or(0, |i| ts[i].mem.pgid)
        } else {
            (-pid) as u32
        };
        ts.iter().filter(|t| t.mem.pgid == want).map(|t| t.pid).collect()
    })
}

/// The running task's pid (Linux's tgid; also its tid), per CPU.
pub fn current_pid() -> u32 {
    // SAFETY: plain read of this CPU's slot.
    crate::arch::smp::this().current
}

/// Set the CPU affinity mask of task `pid` (0 = the running task). False
/// when the task does not exist.
pub fn set_affinity(pid: u32, mask: u64) -> bool {
    with_tasks(|ts| {
        let i = if pid == 0 { index_of(current_pid()) } else { index_of(pid) };
        match i {
            Some(i) => {
                ts[i].affinity = mask;
                true
            }
            None => false,
        }
    })
}

/// The CPU affinity mask of task `pid` (0 = the running task).
pub fn get_affinity(pid: u32) -> Option<u64> {
    with_tasks(|ts| {
        let i = if pid == 0 { index_of(current_pid()) } else { index_of(pid) };
        i.map(|i| ts[i].affinity)
    })
}

/// The running task.
pub fn current() -> &'static mut Task {
    let i = index_of(current_pid()).expect("no current task");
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
    with_tasks(|ts| {
        let i = index_of(target)?;
        let t = &ts[i];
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
    })
}

/// The pids of every live (not auto-reaped) task, in creation order.
pub fn all_pids() -> Vec<u32> {
    with_tasks(|ts| ts.iter().filter(|t| !matches!(t.state, State::Gone)).map(|t| t.pid).collect())
}

fn new_kstack() -> Box<[u128; KSTACK_WORDS]> {
    // Built on the heap directly: a 32 KiB array would not fit the boot stack.
    let v: Vec<u128> = alloc::vec![0u128; KSTACK_WORDS];
    let b: Box<[u128]> = v.into_boxed_slice();
    // SAFETY: the slice has exactly KSTACK_WORDS elements.
    unsafe { Box::from_raw(Box::into_raw(b) as *mut [u128; KSTACK_WORDS]) }
}

/// Make `next` the running task: everything but the stack swap.
fn install(next: &mut Task, cpu: usize) {
    next.mem.vm.space().activate();
    crate::mm::vma::set_current_ptr(&mut next.mem.vm);
    crate::proc::set_current(&mut *next.mem);
    crate::syscall::proc::set_current(&mut *next.files);
    asys::set_kernel_stack(next.kstack_top());
    next.fpu.restore();
    asys::write_fs_base(next.fs_base);
    // SAFETY: this CPU's slot; the task now runs here.
    let c = crate::arch::smp::this();
    c.current = next.pid;
    next.cpu = cpu as u32;
}

/// Switch from the running task (if any) to the task at index `ni`.
fn switch_to(ni: usize) {
    let cpu = crate::arch::smp::this();
    let ci = cpu.index as usize;
    let save: *mut usize = match index_of(cpu.current) {
        Some(cur_i) => {
            if cur_i == ni {
                return;
            }
            let c = &mut tasks()[cur_i];
            c.fpu.save();
            c.fs_base = asys::read_fs_base();
            c.cpu = u32::MAX;
            &mut c.rsp
        }
        // No task on this CPU yet: park the RSP in this CPU's own slot.
        None => &raw mut cpu.save_slot,
    };
    let next = &mut tasks()[ni];
    install(next, ci);
    let rsp = next.rsp;
    // SAFETY: `rsp` was saved by `switch` or built by `prepare_stack` on the
    // next task's live kernel stack; `save` points into a live Task (or this
    // CPU's slot).
    unsafe { asys::switch(save, rsp) };
}

/// The next runnable task for `cpu`, round robin after the one running on
/// it. Sleeping tasks and tasks already running on another CPU are skipped;
/// a task whose affinity mask excludes `cpu` is skipped too. Call with the
/// task lock held.
fn pick_raw(cpu: usize) -> Option<usize> {
    let ts = tasks();
    let n = ts.len();
    let now = unsafe { TICKS };
    let cur = crate::arch::smp::this().current;
    let start = index_of(cur).map_or(0, |i| i + 1);
    (0..n)
        .map(|k| (start + k) % n)
        .find(|&i| {
            let t = &ts[i];
            t.state == State::Runnable
                && t.sleep_ticks <= now
                && t.cpu == u32::MAX
                && (t.affinity & (1u64 << cpu)) != 0
        })
}

/// Pick a task for `cpu` and switch to it, atomically. Returns false when
/// nothing is runnable for this CPU.
pub fn pick_and_switch(cpu: usize) -> bool {
    with_tasks(|_| {
        match pick_raw(cpu) {
            Some(i) => { switch_to(i); true }
            None => false,
        }
    })
}

/// Let another runnable task run; returns when this task is picked again.
/// Blocking waits loop on this. With nothing runnable for this CPU, the CPU
/// goes idle (hlt) until a timer tick or a reschedule IPI.
pub fn yield_now() {
    let cpu = crate::arch::smp::this().index as usize;
    loop {
        if pick_and_switch(cpu) {
            return;
        }
        crate::arch::smp::this().idle = true;
        // SAFETY: hlt with IF set wakes on the next timer tick or IPI.
        unsafe { core::arch::asm!("sti", "hlt", options(nomem, nostack)) };
        crate::arch::smp::this().idle = false;
        // The loop retries the pick; a reschedule IPI only needs to wake us.
    }
}

/// The current tick count (100 Hz ticks, advanced by any CPU's timer).
fn ticks() -> u64 {
    // SAFETY: only the timer handlers write it, under the task lock.
    unsafe { TICKS }
}

/// The monotonic millisecond clock derived from the 100 Hz ticks; the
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

/// The timer tick for `cpu`: wake sleepers whose deadline passed and, every
/// slice, switch to the next runnable task on this CPU.
pub fn timer_tick(cpu: usize) {
    let c = crate::arch::smp::this();
    c.ticks += 1;
    c.slice -= 1;
    let woke = with_tasks(|ts| {
        unsafe { TICKS += 1; }
        tick_timers();
        let now = ticks();
        let mut woke = false;
        for t in ts.iter_mut() {
            if t.sleep_ticks != 0 && t.sleep_ticks <= now {
                t.sleep_ticks = 0;
                woke = true;
            }
        }
        if c.slice == 0 {
            c.slice = super::arch::timer::SLICE_N;
            // Only preempt a runnable task: switching away from a task that is
            // exiting (Zombie/Gone) would resume it later and hit the
            // "never resumed" unreachable.
            if c.current != 0 {
                if let Some(ci) = index_of(c.current) {
                    if ts[ci].state == State::Runnable {
                        if let Some(j) = pick_raw(cpu) {
                            switch_to(j);
                        }
                    }
                }
            }
        }
        woke
    });
    if woke {
        // Wake any idle CPU so a woken task is picked up at once.
        crate::arch::smp::kick(crate::arch::smp::cpu_mask());
    }
}

static mut TICKS: u64 = 0;

/// Create /init (pid 1) from a loaded image and run it. Never returns.
pub fn start_init(vm: crate::mm::vma::VmaSpace, loaded: &crate::exec::Loaded, files: crate::syscall::proc::Proc) -> ! {
    let mem = Box::new(crate::proc::Proc::new(vm, loaded.image_end));
    let frame = UserFrame { rip: loaded.entry as u64, rsp: loaded.rsp as u64, rflags: 0x202, ..Default::default() };
    let pid = alloc_pid();
    let mut t = Box::new(Task {
        pid,
        ppid: 0,
        state: State::Runnable,
        kstack: new_kstack(),
        rsp: 0,
        fpu: Box::new(FpuState::initial()),
        fs_base: 0,
        mem,
        files: Box::new(files),
        exe: String::from("/init"),
        argv: alloc::vec![Vec::from("/init")],
        clear_child_tid: 0,
        timer_us: 0,
        restart: None,
        sleep_ticks: 0,
        exit_signal: SIGCHLD as i32,
        affinity: u64::MAX,
        cpu: u32::MAX,
    });
    t.rsp = asys::prepare_stack(t.kstack_top(), &frame);
    let i = with_tasks(|ts| {
        ts.push(t);
        ts.len() - 1
    });
    switch_to(i);
    unreachable!("the boot context is never resumed")
}

fn alloc_pid() -> u32 {
    with_tasks(|_| {
        // SAFETY: under the task lock.
        unsafe {
            let p = NEXT_PID;
            NEXT_PID += 1;
            p
        }
    })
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

/// fork/vfork/clone: a new process copying the running one. Memory is copied
/// eagerly (CLONE_VM is treated as a copy too: vfork children only exec or
/// exit, so they cannot tell). Returns the child's pid to the parent; the
/// child returns 0 from the same syscall.
pub fn fork(flags: u64, exit_signal: i32, newsp: usize, ptid: usize, ctid: usize, tls: u64) -> isize {
    if flags & CLONE_THREAD != 0 {
        return -EINVAL; // threads come later
    }
    let pid = alloc_pid();
    let parent = current();
    let mut frame = *asys::user_frame();
    frame.rax = 0;
    if newsp != 0 {
        frame.rsp = newsp as u64;
    }
    let mut fpu = Box::new(FpuState::initial());
    fpu.save();
    let fs_base = if flags & CLONE_SETTLS != 0 { tls } else { asys::read_fs_base() };
    let mut mem = Box::new((*parent.mem).clone());
    if flags & CLONE_CHILD_SETTID != 0 && ctid != 0 {
        mem.vm.write_bytes(ctid, &(pid as i32).to_le_bytes());
    }
    let files = Box::new(parent.files.fork_clone());
    let mut t = Box::new(Task {
        pid,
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
        timer_us: 0,
        restart: None,
        sleep_ticks: 0,
        exit_signal,
        affinity: parent.affinity,
        cpu: u32::MAX,
    });
    t.rsp = asys::prepare_stack(t.kstack_top(), &frame);
    with_tasks(|ts| ts.push(t));
    if flags & CLONE_PARENT_SETTID != 0 && ptid != 0 {
        let v = pid as i32;
        crate::uaccess::copy_to_user(ptid, &v as *const i32 as *const u8, 4);
    }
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
    }
    // Close every fd now so pipe readers see EOF; memory goes when reaped
    // (its page tables are still loaded in CR3 until the switch below).
    me.files.fds = crate::fs::vfs::FdTable::new();
    let my_pid = me.pid;
    let parent_pid = me.ppid;
    let exit_signal = me.exit_signal;
    let auto_reap = exit_signal == 0;
    let cpu = crate::arch::smp::this().index as usize;
    // The Gone/Zombie transition and the switch away happen under the task
    // lock with interrupts off, so the timer cannot resume the exiting task
    // and hit the "never resumed" unreachable.
    let switched = with_tasks(|ts| {
        for t in ts.iter_mut() {
            if t.ppid == my_pid {
                t.ppid = 1;
            }
        }
        if auto_reap {
            // clone(2) with exit_signal 0: no signal, not waitable by the
            // parent. Mark it Gone: wait4/waitid skip it (parent sees ECHILD)
            // and the scheduler never picks it. It is never freed.
            current().state = State::Gone;
            match pick_raw(cpu) {
                Some(i) => { switch_to(i); return true; }
                None => return false,
            }
        }
        current().state = State::Zombie(status);
        if exit_signal != 0 {
            // SIGCHLD to the parent (Linux's wake_up_parent after change_pid).
            add_pending(parent_pid, exit_signal as usize, crate::signal::deliver::CLD_EXITED, Some((my_pid, status)));
        }
        match pick_raw(cpu) {
            Some(i) => { switch_to(i); true }
            None => false,
        }
    });
    if !switched {
        // Nothing left to run on this CPU; other CPUs may still have work.
        crate::arch::smp::kick(crate::arch::smp::cpu_mask());
        crate::halt();
    }
    unreachable!("an exiting task is never resumed")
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
    let cpu = crate::arch::smp::this().index as usize;
    loop {
        let r = with_tasks(|ts| {
            let matches = |t: &Task| t.ppid == me && !matches!(t.state, State::Gone) && (pid <= 0 || t.pid as i64 == pid);
            if !ts.iter().any(|t| matches(t)) {
                return Err(-ECHILD);
            }
            if let Some(i) = ts.iter().position(|t| matches(t) && matches!(t.state, State::Zombie(_))) {
                let State::Zombie(status) = ts[i].state else { unreachable!() };
                let cpid = ts[i].pid;
                if wstatus != 0 && crate::uaccess::copy_to_user(wstatus, &status as *const i32 as *const u8, 4) != 0 {
                    return Err(-EFAULT);
                }
                if rusage != 0 {
                    let z = [0u8; 144];
                    if crate::uaccess::copy_to_user(rusage, z.as_ptr(), z.len()) != 0 {
                        return Err(-EFAULT);
                    }
                }
                // Reap: frees its memory, page tables and kernel stack.
                let t = ts.remove(i);
                drop(t);
                return Ok(cpid as isize);
            }
            Ok(0)
        });
        match r {
            Err(e) => return e,
            Ok(0) => {}
            Ok(cpid) => return cpid,
        }
        if options & WNOHANG != 0 {
            return 0;
        }
        if crate::signal::deliver::sig_ready() {
            return -EINTR;
        }
        if with_tasks(|ts| pick_raw(cpu).map_or(true, |i| ts[i].pid == me)) {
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
    let cpu = crate::arch::smp::this().index as usize;
    loop {
        let r = with_tasks(|ts| {
            let matches = |t: &Task| t.ppid == me && !matches!(t.state, State::Gone) && (which != 1 || t.pid as i32 == upid);
            if !ts.iter().any(|t| matches(t)) {
                return Err(-ECHILD);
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
                    return Err(-EFAULT);
                }
            }
                if ru != 0 {
                    let z = [0u8; 144];
                    if crate::uaccess::copy_to_user(ru, z.as_ptr(), z.len()) != 0 {
                        return Err(-EFAULT);
                    }
                }
                // Reap: frees its memory, page tables and kernel stack.
                let t = ts.remove(i);
                drop(t);
                return Ok(0);
            }
            Ok(0)
        });
        match r {
            Err(e) => return e,
            Ok(0) => {}
            Ok(_) => return 0,
        }
        if options & WNOHANG != 0 {
            return 0;
        }
        if crate::signal::deliver::sig_ready() {
            return -EINTR;
        }
        if with_tasks(|ts| pick_raw(cpu).map_or(true, |i| ts[i].pid == me)) {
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
    t.mem.exec_replace(vm, loaded.image_end, name);
    crate::mm::vma::set_current_ptr(&mut t.mem.vm);
    for fd in t.files.fds.cloexec_fds() {
        t.files.fds.close(fd);
    }
    t.exe = String::from(name);
    t.argv = argv;
    t.clear_child_tid = 0;
    t.fs_base = 0;
    asys::write_fs_base(0);
    FpuState::initial().restore();
    let f = asys::user_frame();
    *f = UserFrame { rip: loaded.entry as u64, rsp: loaded.rsp as u64, rflags: 0x202, ..Default::default() };
    Ok(())
}
