//! membarrier(2), x86-64 syscall 324. Linux: https://man7.org/linux/man-pages/man2/membarrier.2.html
//!
//! Models the reference kernel's membarrier: a query that reports the supported
//! command bitmask, the global/expedited barriers, and the private barriers that
//! only succeed once their REGISTER_* command has been called. GET_REGISTRATIONS
//! returns the OR of the register-command bits seen so far. Every command takes
//! flags == 0 except PRIVATE_EXP_RSEQ, which also accepts MEMBARRIER_CMD_FLAG_CPU
//! (0x1); any other flags are EINVAL.

use crate::syscall::errno::{EINVAL, EPERM};
use crate::syscall::Args;

// Command bits (linux/membarrier.h).
const QUERY: u32 = 0;
const GLOBAL: u32 = 1;
const GLOBAL_EXPEDITED: u32 = 2;
const REGISTER_GLOBAL_EXP: u32 = 4;
const PRIVATE_EXPEDITED: u32 = 8;
const REGISTER_PRIVATE_EXP: u32 = 16;
const PRIVATE_EXP_SYNC_CORE: u32 = 32;
const REGISTER_SYNC_CORE: u32 = 64;
const PRIVATE_EXP_RSEQ: u32 = 128;
const REGISTER_EXP_RSEQ: u32 = 256;
const GET_REGISTRATIONS: u32 = 512;

// The query answer: the ten single-bit commands 0..=9 are supported (0x3FF).
const SUPPORTED: u32 = 0x3FF;

// Which REGISTER_* commands have been invoked, OR-ed together. Single-threaded
// kernel, so a plain static is the registration state.
static mut REGS: u32 = 0;

pub fn call(args: &Args) -> isize {
    let cmd = args.a0 as u32;
    let flags = args.a1 as u32;
    // MEMBARRIER_CMD_FLAG_CPU (0x1) is accepted only for the rseq private
    // barrier (PRIVATE_EXP_RSEQ); every other nonzero flag is EINVAL.
    if flags != 0 && !(cmd == PRIVATE_EXP_RSEQ && flags == 1) {
        return -EINVAL;
    }
    unsafe {
        match cmd {
            QUERY => SUPPORTED as isize,
            GLOBAL | GLOBAL_EXPEDITED => 0,
            REGISTER_GLOBAL_EXP => {
                REGS |= REGISTER_GLOBAL_EXP;
                0
            }
            PRIVATE_EXPEDITED => {
                if REGS & REGISTER_PRIVATE_EXP != 0 {
                    0
                } else {
                    -EPERM
                }
            }
            REGISTER_PRIVATE_EXP => {
                REGS |= REGISTER_PRIVATE_EXP;
                0
            }
            PRIVATE_EXP_SYNC_CORE => {
                if REGS & REGISTER_SYNC_CORE != 0 {
                    0
                } else {
                    -EPERM
                }
            }
            REGISTER_SYNC_CORE => {
                REGS |= REGISTER_SYNC_CORE;
                0
            }
            PRIVATE_EXP_RSEQ => {
                if REGS & REGISTER_EXP_RSEQ != 0 {
                    0
                } else {
                    -EPERM
                }
            }
            REGISTER_EXP_RSEQ => {
                REGS |= REGISTER_EXP_RSEQ;
                0
            }
            GET_REGISTRATIONS => REGS as isize,
            _ => -EINVAL,
        }
    }
}
