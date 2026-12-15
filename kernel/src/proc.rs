//! The running process's memory and per-process state.
//!
//! Each task owns one `Proc`: its user address space with VMAs (`vm`), the
//! `brk` state `brk(2)` needs, the umask, and whatever per-process state the
//! syscalls add. The scheduler (`crate::task`) points the global at the
//! running task's `Proc` on every switch, so syscalls reach it through `with`.
//! `fork` clones the whole struct (`VmaSpace::clone` copies the pages), so
//! fields added here must be `Clone` plain data.

use crate::mm::vma::VmaSpace;

/// Where the program break starts: a fixed point above the non-PIE load
/// address (0x40_0000), so `brk` grows into free address space and the
/// generator's `brk(0x1000)` "low" case stays below the start and is
/// rejected, as Linux rejects it. Raised past the image if it is bigger.
pub const BRK_START: usize = 0x0100_0000;

/// Where `mmap` without a hint starts searching downward (below the stack).
pub const MMAP_BASE: usize = crate::exec::STACK_TOP - crate::exec::STACK_SIZE - 0x1000_0000;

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
}

impl Proc {
    /// A process around a freshly loaded image whose segments end at `image_end`.
    pub fn new(vm: VmaSpace, image_end: usize) -> Proc {
        let brk = BRK_START.max(page_align_up(image_end));
        Proc { vm, brk_start: brk, brk_cur: brk, umask: 0o022 }
    }

    /// Replace the image after a successful execve (umask and the other
    /// inherited state stay).
    pub fn exec_replace(&mut self, vm: VmaSpace, image_end: usize) {
        self.vm = vm;
        let brk = BRK_START.max(page_align_up(image_end));
        self.brk_start = brk;
        self.brk_cur = brk;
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
    let p = unsafe { PROC.as_mut().expect("proc::with before /init") };
    f(p)
}

/// Round `v` up to a page boundary.
pub fn page_align_up(v: usize) -> usize {
    (v + crate::mm::frame::FRAME_SIZE - 1) & !(crate::mm::frame::FRAME_SIZE - 1)
}
