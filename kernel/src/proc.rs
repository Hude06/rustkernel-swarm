//! A process's memory: its user address space (with VMAs) and program break.
//!
//! Each task (see `task`) owns one `Proc`; the syscall layer reaches the
//! running task's through `with`. `run_init` builds the first one after
//! `exec::load`, `fork` copies it and `execve` replaces it.

use crate::mm::vma::VmaSpace;

/// Where the program break starts: a fixed point above the non-PIE load
/// address (0x40_0000) and below the user stack, so `brk` grows into free
/// address space and the generator's `brk(0x1000)` "low" case stays below
/// the start and is rejected, as Linux rejects it. It sits inside the low
/// user window (`mm::USER_LOW_START..USER_LOW_END`), whose physical frames
/// the kernel never uses.
pub const BRK_START: usize = 0x0100_0000;
/// The highest the break may grow: the end of the low user window.
pub const BRK_MAX: usize = crate::mm::USER_LOW_END;

pub struct Proc {
    /// The user address space and its VMAs.
    pub vm: VmaSpace,
    /// The initial program break (Linux's `start_brk`).
    pub brk_start: usize,
    /// The current program break (Linux's `mm->brk`).
    pub brk_cur: usize,
    /// The file mode creation mask (Linux's `fs->umask`), low 9 bits.
    pub umask: usize,
}

impl Proc {
    pub fn new(vm: VmaSpace, brk: usize, umask: usize) -> Proc {
        Proc { vm, brk_start: brk, brk_cur: brk, umask }
    }
}

/// Run `f` against the running task's memory. Panics if there is none (a
/// syscall before `run_init`, which the checks never exercise).
pub fn with<T>(f: impl FnOnce(&mut Proc) -> T) -> T {
    try_with(f).expect("proc::with before run_init")
}

/// Like `with`, or `None` when no task with memory is running.
pub fn try_with<T>(f: impl FnOnce(&mut Proc) -> T) -> Option<T> {
    crate::task::with_current_mm(f)
}

/// Round `v` up to a page boundary.
pub fn page_align_up(v: usize) -> usize {
    (v + crate::mm::frame::FRAME_SIZE - 1) & !(crate::mm::frame::FRAME_SIZE - 1)
}
