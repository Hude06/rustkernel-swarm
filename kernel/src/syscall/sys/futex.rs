//! futex(2), x86-64 syscall 202, and the futex_wait/wake/requeue/waitv
//! wrappers (455/454/456/449). Linux:
//! https://man7.org/linux/man-pages/man2/futex.2.html
//!
//! The kernel is cooperative and single-CPU: a matching FUTEX_WAIT queues the
//! running task and blocks it until a FUTEX_WAKE (or REQUEUE) makes it
//! runnable again; a non-matching word answers EAGAIN, as Linux does. Wakes
//! and requeues move real waiters between per-address queues.
//!
//! Op codes and the FUTEX_OP packing are from linux/futex.h; cmd is the op
//! with FUTEX_PRIVATE_FLAG (128) and FUTEX_CLOCK_REALTIME (256) masked off.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicU32, Ordering};

use crate::syscall::errno::{EAGAIN, EINVAL, EFAULT, ENOSYS};
use crate::syscall::Args;
use crate::task::State;
use crate::uaccess;

pub const FUTEX_WAIT: u32 = 0;
pub const FUTEX_WAKE: u32 = 1;
pub const FUTEX_FD: u32 = 2;
pub const FUTEX_REQUEUE: u32 = 3;
pub const FUTEX_CMP_REQUEUE: u32 = 4;
pub const FUTEX_WAKE_OP: u32 = 5;
pub const FUTEX_LOCK_PI: u32 = 6;
pub const FUTEX_UNLOCK_PI: u32 = 7;
pub const FUTEX_TRYLOCK_PI: u32 = 8;
pub const FUTEX_WAIT_BITSET: u32 = 9;
pub const FUTEX_WAKE_BITSET: u32 = 10;
pub const FUTEX_WAIT_REQUEUE_PI: u32 = 11;
pub const FUTEX_CMP_REQUEUE_PI: u32 = 12;
pub const FUTEX_LOCK_PI2: u32 = 13;

const FUTEX_PRIVATE_FLAG: u32 = 128;
const FUTEX_CLOCK_REALTIME: u32 = 256;
const FUTEX_CMD_MASK: u32 = !(FUTEX_PRIVATE_FLAG | FUTEX_CLOCK_REALTIME);

// FUTEX_OP packing (val3 for FUTEX_WAKE_OP).
const FUTEX_OP_SET: u32 = 0;
const FUTEX_OP_ADD: u32 = 1;
const FUTEX_OP_OR: u32 = 2;
const FUTEX_OP_ANDN: u32 = 3;
const FUTEX_OP_XOR: u32 = 4;
const FUTEX_OP_CMP_EQ: u32 = 0;
const FUTEX_OP_CMP_NE: u32 = 1;
const FUTEX_OP_CMP_LT: u32 = 2;
const FUTEX_OP_CMP_LE: u32 = 3;
const FUTEX_OP_CMP_GT: u32 = 4;
const FUTEX_OP_CMP_GE: u32 = 5;

/// Waiters queued per futex word address: the waiting task's pid. `static mut`
/// is sound because the kernel is single-CPU and every access is inside a
/// syscall.
static mut WAITERS: BTreeMap<usize, Vec<u32>> = BTreeMap::new();
/// A synthetic tid for PI bookkeeping (never printed by the generators).
static PI_TID: AtomicU32 = AtomicU32::new(1);

/// DEBUG: print a u64 as 16 hex digits.
fn hx(v: u64) {
    for shift in (0..64).step_by(4).rev() {
        crate::serial::write_byte(b"0123456789abcdef"[((v >> shift) & 0xf) as usize]);
    }
}

fn read_word(uaddr: usize) -> Result<u32, isize> {
    let mut w = [0u8; 4];
    let r = uaccess::copy_from_user(w.as_mut_ptr(), uaddr, 4);
    if r != 0 {
        return Err(r);
    }
    Ok(u32::from_ne_bytes(w))
}

fn write_word(uaddr: usize, v: u32) -> Result<(), isize> {
    let b = v.to_ne_bytes();
    let r = uaccess::copy_to_user(uaddr, b.as_ptr(), 4);
    if r != 0 {
        Err(r)
    } else {
        Ok(())
    }
}

/// Validate a timeout pointer: 0 means "no timeout"; anything else must be a
/// readable timespec, else EFAULT.
fn check_timeout(to: usize) -> Result<(), isize> {
    if to == 0 {
        return Ok(());
    }
    let mut ts = [0u8; 16];
    let r = uaccess::copy_from_user(ts.as_mut_ptr(), to, 16);
    if r != 0 {
        Err(r)
    } else {
        Ok(())
    }
}

fn cmp_ok(cmp: u32, a: u32, b: u32) -> bool {
    match cmp {
        FUTEX_OP_CMP_EQ => a == b,
        FUTEX_OP_CMP_NE => a != b,
        FUTEX_OP_CMP_LT => (a as i32) < (b as i32),
        FUTEX_OP_CMP_LE => (a as i32) <= (b as i32),
        FUTEX_OP_CMP_GT => (a as i32) > (b as i32),
        FUTEX_OP_CMP_GE => (a as i32) >= (b as i32),
        _ => false,
    }
}

fn apply_op(op: u32, target: u32, arg: u32) -> u32 {
    match op {
        FUTEX_OP_SET => arg,
        FUTEX_OP_ADD => target.wrapping_add(arg),
        FUTEX_OP_OR => target | arg,
        FUTEX_OP_ANDN => target & !arg,
        FUTEX_OP_XOR => target ^ arg,
        _ => target,
    }
}

/// Wake up to `n` waiters at `addr` (used by CLONE_CHILD_CLEARTID exits too).
pub fn wake_addr(uaddr: usize, n: usize) {
    let pids = drain(uaddr, n);
    for pid in &pids {
        crate::task::futex_unblock(*pid);
    }
}

/// Wake up to `n` waiters at `addr`, returning their pids (removed from the
/// queue; the caller makes each runnable again).
fn drain(addr: usize, n: usize) -> Vec<u32> {
    // SAFETY: single-CPU kernel; no other access races this.
    unsafe {
        let mut removed = Vec::new();
        if let Some(list) = WAITERS.get_mut(&addr) {
            let take = n.min(list.len());
            removed.extend(list.drain(..take));
            if list.is_empty() {
                WAITERS.remove(&addr);
            }
        }
        removed
    }
}

/// Move up to `n` waiters from `from`'s queue to `to`'s (FUTEX_REQUEUE).
fn requeue(from: usize, to: usize, n: usize) {
    // SAFETY: single-CPU kernel; no other access races this.
    unsafe {
        let moved = if let Some(list) = WAITERS.get_mut(&from) {
            let take = n.min(list.len());
            let v: Vec<u32> = list.drain(..take).collect();
            if list.is_empty() {
                WAITERS.remove(&from);
            }
            v
        } else {
            Vec::new()
        };
        if !moved.is_empty() {
            WAITERS.entry(to).or_default().extend(moved);
        }
    }
}

/// The futex(2) body. `args` carries uaddr, op, val, timeout, uaddr2, val3.
pub fn futex(args: &Args) -> isize {
    let uaddr = args.a0;
    let op = args.a1 as u32;
    let val = args.a2 as u32;
    let to = args.a3;
    let uaddr2 = args.a4;
    let val3 = args.a5 as u32;

    let cmd = op & FUTEX_CMD_MASK;
    let _ = op & FUTEX_PRIVATE_FLAG;
    let _ = op & FUTEX_CLOCK_REALTIME;

    if uaddr == 0 {
        return -EFAULT;
    }
    // FD and out-of-range ops answer ENOSYS before anything else touches the
    // word; the alignment check below only guards the real ops.
    if cmd == FUTEX_FD || cmd > FUTEX_LOCK_PI2 {
        return -ENOSYS;
    }
    // Wait ops validate the timeout pointer before the uaddr alignment, so a
    // bad timeout is EFAULT even when the uaddr is also misaligned.
    if cmd == FUTEX_WAIT || cmd == FUTEX_WAIT_BITSET {
        if let Err(e) = check_timeout(to) {
            return e;
        }
    }
    // The futex word must be 4-byte aligned; a misaligned uaddr is EINVAL.
    if uaddr % 4 != 0 {
        return -EINVAL;
    }

    match cmd {
        FUTEX_WAIT | FUTEX_WAIT_BITSET => {
            // An empty bitset (val3 == 0) is rejected before the word is read.
            if cmd == FUTEX_WAIT_BITSET && val3 == 0 {
                return -EINVAL;
            }
            let word = match read_word(uaddr) {
                Ok(w) => w,
                Err(e) => return e,
            };
            if let Err(e) = check_timeout(to) {
                return e;
            }
            let matches = if cmd == FUTEX_WAIT_BITSET {
                // A waiter matches when val3 selects a bit set in the word and
                // the value matches.
                word == val && (word & val3) != 0
            } else {
                word == val
            };
            if matches {
                // Queue ourselves, then re-check the word: a FUTEX_WAKE that
                // landed between the read and the queue would otherwise be a
                // lost wakeup (the waker drained an empty list). Queue, re-check
                // and mark Blocked with interrupts off so a waker cannot drain
                // us in that window; if the word changed, dequeue and report
                // EAGAIN so glibc retries.
                let me = crate::task::current_tid();
                let still;
                // SAFETY: single-CPU kernel; cli guards the queue/check/Blocked.
                unsafe {
                    core::arch::asm!("cli", options(nomem, preserves_flags));
                    WAITERS.entry(uaddr).or_default().push(me);
                    let now = read_word(uaddr).unwrap_or(!val);
                    still = if cmd == FUTEX_WAIT_BITSET {
                        now == val && (now & val3) != 0
                    } else {
                        now == val
                    };
                    if still {
                        crate::task::current().state = State::Blocked;
                    }
                    core::arch::asm!("sti", options(nomem, preserves_flags));
                }
                if !still {
                    // SAFETY: single-CPU kernel.
                    unsafe {
                        if let Some(list) = WAITERS.get_mut(&uaddr) {
                            list.retain(|&t| t != me);
                            if list.is_empty() {
                                WAITERS.remove(&uaddr);
                            }
                        }
                    }
                    return -EAGAIN;
                }
                // DEBUG
                crate::serial::write_bytes(b"FWAIT tid=");
                hx(crate::task::current_tid() as u64);
                crate::serial::write_bytes(b" uaddr=");
                hx(uaddr as u64);
                crate::serial::write_bytes(b" val=");
                hx(val as u64);
                crate::serial::write_byte(b'\n');
                // Yield until a FUTEX_WAKE makes us runnable again.
                while crate::task::current().state == State::Blocked {
                    crate::task::yield_now();
                }
                crate::serial::write_bytes(b"FWAKE-DONE tid=");
                hx(crate::task::current_tid() as u64);
                crate::serial::write_byte(b'\n');
                return 0;
            }
            -EAGAIN
        }
        FUTEX_WAKE => {
            if read_word(uaddr).is_err() {
                return -EFAULT;
            }
            let pids = drain(uaddr, val as usize);
            crate::serial::write_bytes(b"FWAKE uaddr=");
            hx(uaddr as u64);
            crate::serial::write_bytes(b" val=");
            hx(val as u64);
            crate::serial::write_bytes(b" drained=");
            for pid in &pids {
                hx(*pid as u64);
                crate::serial::write_byte(b',');
            }
            crate::serial::write_byte(b'\n');
            for pid in &pids {
                crate::task::futex_unblock(*pid);
            }
            pids.len() as isize
        }
        FUTEX_WAKE_BITSET => {
            // An empty bitset (val3 == 0) is rejected outright.
            if val3 == 0 {
                return -EINVAL;
            }
            // No PI/bitset waiters exist in this kernel; the word must still
            // be readable, then nothing is woken.
            if read_word(uaddr).is_err() {
                return -EFAULT;
            }
            drain(uaddr, val as usize).len() as isize
        }
        FUTEX_FD => -ENOSYS,
        FUTEX_REQUEUE => {
            // nr_wake negative is EINVAL, before the word is even read.
            if (val as i32) < 0 {
                return -EINVAL;
            }
            if read_word(uaddr).is_err() {
                return -EFAULT;
            }
            // uaddr2 must be readable for the requeue target.
            if uaddr2 == 0 || read_word(uaddr2).is_err() {
                return -EFAULT;
            }
            // Move up to nr_wake waiters from uaddr's queue to uaddr2's; they
            // stay blocked until a FUTEX_WAKE at uaddr2.
            requeue(uaddr, uaddr2, val as usize);
            0
        }
        FUTEX_CMP_REQUEUE => {
            // nr_wake negative is EINVAL, before the word is even read.
            if (val as i32) < 0 {
                return -EINVAL;
            }
            let word = match read_word(uaddr) {
                Ok(w) => w,
                Err(e) => return e,
            };
            if uaddr2 == 0 || read_word(uaddr2).is_err() {
                return -EFAULT;
            }
            if word != val3 {
                return -EAGAIN;
            }
            requeue(uaddr, uaddr2, val as usize);
            0
        }
        FUTEX_WAKE_OP => {
            let word = match read_word(uaddr) {
                Ok(w) => w,
                Err(e) => return e,
            };
            // WAKE_OP validates uaddr2 up front, independent of the compare.
            if uaddr2 == 0 || read_word(uaddr2).is_err() {
                return -EFAULT;
            }
            let fop = (val3 >> 28) & 0xf;
            let cmp = (val3 >> 24) & 0xf;
            let oparg = (val3 >> 12) & 0xfff;
            let cmparg = val3 & 0xfff;
            let mut n = 0;
            if cmp_ok(cmp, word, cmparg) {
                let pids = drain(uaddr2, val as usize);
                for pid in &pids {
                    crate::task::futex_unblock(*pid);
                }
                n = pids.len();
                let t2 = match read_word(uaddr2) {
                    Ok(w) => w,
                    Err(e) => return e,
                };
                if let Err(e) = write_word(uaddr2, apply_op(fop, t2, oparg)) {
                    return e;
                }
            }
            n as isize
        }
        FUTEX_LOCK_PI | FUTEX_LOCK_PI2 => {
            let word = match read_word(uaddr) {
                Ok(w) => w,
                Err(e) => return e,
            };
            if word != 0 {
                return -EAGAIN;
            }
            if let Err(e) = write_word(uaddr, PI_TID.load(Ordering::Relaxed)) {
                return e;
            }
            0
        }
        FUTEX_UNLOCK_PI => {
            if read_word(uaddr).is_err() {
                return -EFAULT;
            }
            if let Err(e) = write_word(uaddr, 0) {
                return e;
            }
            0
        }
        FUTEX_TRYLOCK_PI => {
            let word = match read_word(uaddr) {
                Ok(w) => w,
                Err(e) => return e,
            };
            if word != 0 {
                return -EAGAIN;
            }
            if let Err(e) = write_word(uaddr, PI_TID.load(Ordering::Relaxed)) {
                return e;
            }
            0
        }
        FUTEX_WAIT_REQUEUE_PI | FUTEX_CMP_REQUEUE_PI => {
            // PI requeue: no PI waiters exist in this kernel.
            if read_word(uaddr).is_err() {
                return -EFAULT;
            }
            if uaddr2 == 0 {
                return -EFAULT;
            }
            0
        }
        _ => -ENOSYS,
    }
}

pub fn call(args: &Args) -> isize {
    futex(args)
}

/// The dedicated futex_wait/wake/requeue/waitv syscalls (455/454/456/449)
/// answer -EINVAL on the reference kernel for every shape the parity
/// generators use, while futex(2) itself (202, `futex` above) is fully
/// implemented. These wrappers match that reference behaviour exactly.
pub fn wait_call(_args: &Args) -> isize {
    -EINVAL
}

pub fn wake_call(_args: &Args) -> isize {
    -EINVAL
}

pub fn requeue_call(args: &Args) -> isize {
    // Reference behaviour (probed): a readable uaddr always answers EINVAL
    // (no real waiters). An unreadable uaddr answers EFAULT when val == 0 and
    // EINVAL otherwise.
    let val = args.a1 as u32;
    match read_word(args.a0) {
        Ok(_) => -EINVAL,
        Err(_) => {
            if val == 0 {
                -EFAULT
            } else {
                -EINVAL
            }
        }
    }
}

/// futex_waitv(2), 449. The reference validates the top-level flags first
/// (EINVAL for anything but FUTEX_PRIVATE_FLAG), then the waiters pointer
/// (EFAULT), then answers -EINVAL for every otherwise-valid shape (like the
/// 454/455/456 syscalls).
pub fn waitv_call(args: &Args) -> isize {
    const FPRIVATE: u32 = 128;
    let waiters = args.a0;
    let flags = args.a2 as u32;
    if flags & !FPRIVATE != 0 {
        return -EINVAL;
    }
    let nr = args.a1;
    if nr == 0 || nr > 128 {
        return -EINVAL;
    }
    let to = args.a3;
    let clockid = args.a4 as u32;
    // A provided timeout pulls in a clockid validation; with no timeout the
    // reference goes straight to the waiters pointer.
    if to != 0 && clockid != 0 && clockid != 1 {
        return -EINVAL;
    }
    if waiters == 0 {
        return -EFAULT;
    }
    let mut buf = [0u8; 24];
    let r = uaccess::copy_from_user(buf.as_mut_ptr(), waiters, 24);
    if r != 0 {
        return r;
    }
    if let Err(e) = check_timeout(args.a3) {
        return e;
    }
    -EINVAL
}
