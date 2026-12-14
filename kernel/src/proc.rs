//! The single running process: its user address space and program break.
//!
//! The kernel is single-tasked for now, so one global holds the process that
//! user mode is running: the `AddressSpace` its syscalls act on and the `brk`
//! state `brk(2)` needs. `run_init` installs it after `exec::load`; the
//! syscall layer reads it through `with`.

extern crate alloc;

use alloc::boxed::Box;
use crate::mm::pagetable::AddressSpace;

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
}

static mut PROC: Option<&'static mut Proc> = None;

/// Install the running process. `brk` is the initial break (page-aligned).
pub fn init(aspace: AddressSpace, brk: usize) {
    let p = Box::leak(Box::new(Proc { aspace, brk_start: brk, brk_cur: brk, umask: 0o022 }));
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