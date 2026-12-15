//! Syscalls. `table::dispatch(nr, &args)` routes to `sys/<name>.rs`.
//!
//! Each syscall lives in its own file so agents working on different
//! syscalls never edit the same file. The return value follows the Linux
//! convention: a non-negative result, or `-errno`.
//!
//! The `syscall` instruction entry (MSRs, register save, user/kernel switch)
//! is not written yet: that is part of task `run-init`.

#![allow(dead_code)]

pub mod at;
pub mod errno;
pub mod proc;
pub mod sys;
pub mod table;

/// The six argument registers of the x86-64 syscall ABI: rdi, rsi, rdx, r10, r8, r9.
#[derive(Clone, Copy, Debug, Default)]
pub struct Args {
    pub a0: usize,
    pub a1: usize,
    pub a2: usize,
    pub a3: usize,
    pub a4: usize,
    pub a5: usize,
}

/// Debug: print every syscall (never on in a commit).
pub const TRACE: bool = false;
