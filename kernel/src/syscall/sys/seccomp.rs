//! seccomp(2), x86-64 syscall 317. Linux: https://man7.org/linux/man-pages/man2/seccomp.2.html
//!
//! Supports SECCOMP_MODE_FILTER (a classic BPF program installed per process,
//! evaluated on every syscall by `table::dispatch`) and SECCOMP_GET_ACTION_AVAIL.

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

use crate::syscall::{errno::*, Args};

/// One classic BPF instruction (`struct sock_filter`).
#[derive(Clone, Copy)]
pub struct Filter {
    pub code: u16,
    pub jt: u8,
    pub jf: u8,
    pub k: u32,
}

/// SECCOMP_RET_* action words (Linux include/uapi/linux/seccomp.h).
const RET_KILL_PROCESS: u32 = 0x8000_0000;
const RET_KILL_THREAD: u32 = 0x0000_0000;
const RET_TRAP: u32 = 0x0003_0000;
const RET_ERRNO: u32 = 0x0005_0000;
const RET_ALLOW: u32 = 0x7fff_0000;
const RET_ACTION_MASK: u32 = 0xffff_0000;
const RET_DATA_MASK: u32 = 0x0000_ffff;

/// x86-64 AUDIT_ARCH number, as Linux puts it in `seccomp_data.arch`.
const AUDIT_ARCH_X86_64: u32 = 0xc000_003e;

/// Install a filter program (op 0) or query action availability (op 1).
pub fn call(args: &Args) -> isize {
    match args.a0 as u32 {
        0 => install_filter(args),
        1 => action_avail(args),
        _ => -EINVAL,
    }
}

fn install_filter(args: &Args) -> isize {
    if args.a1 != 0 {
        return -EINVAL; // flags must be 0
    }
    // struct sock_fprog { unsigned short len; struct sock_filter *filter; }
    // (8 bytes of padding after len on x86-64).
    let mut hdr = [0u8; 16];
    if crate::uaccess::copy_from_user(hdr.as_mut_ptr(), args.a2, 16) != 0 {
        return -EFAULT;
    }
    let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
    let ptr =
        u64::from_le_bytes([hdr[8], hdr[9], hdr[10], hdr[11], hdr[12], hdr[13], hdr[14], hdr[15]]);
    if len == 0 || len > 4096 || ptr == 0 {
        return -EINVAL;
    }
    let n = len * core::mem::size_of::<Filter>();
    let mut prog = vec![Filter { code: 0, jt: 0, jf: 0, k: 0 }; len];
    let bytes =
        unsafe { core::slice::from_raw_parts(ptr as *const u8, n) };
    for (i, f) in prog.iter_mut().enumerate() {
        let b = &bytes[i * 8..][..8];
        *f = Filter {
            code: u16::from_le_bytes([b[0], b[1]]),
            jt: b[2],
            jf: b[3],
            k: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
        };
    }
    crate::proc::with(|p| p.seccomp = prog);
    0
}

fn action_avail(args: &Args) -> isize {
    if args.a1 != 0 {
        return -EINVAL;
    }
    let mut action = 0u32;
    if crate::uaccess::copy_from_user(&mut action as *mut u32 as *mut u8, args.a2, 4) != 0 {
        return -EFAULT;
    }
    // No installed filter would block the action, so it is available.
    0
}

/// Evaluate the running process's filter for syscall `nr`. Returns
/// `Some(r)` when the filter decides the call (an errno action), `None` when
/// the call proceeds. A kill/trap action ends the task inside this call.
pub fn filter(nr: usize, args: &Args) -> Option<isize> {
    let prog: Vec<Filter> = crate::proc::with(|p| p.seccomp.clone());
    if prog.is_empty() {
        return None;
    }
    // struct seccomp_data { __u32 nr; __u32 arch; __u64 args[6]; }.
    let mut data = [0u8; 64];
    data[0..4].copy_from_slice(&(nr as u32).to_le_bytes());
    data[4..8].copy_from_slice(&AUDIT_ARCH_X86_64.to_le_bytes());
    for (i, a) in [args.a0, args.a1, args.a2, args.a3, args.a4, args.a5].into_iter().enumerate() {
        data[8 + i * 8..][..8].copy_from_slice(&(a as u64).to_le_bytes());
    }
    let action = run(&prog, &data);
    match action & RET_ACTION_MASK {
        RET_ALLOW => None,
        RET_ERRNO => Some(-((action & RET_DATA_MASK) as isize)),
        // TRAP would raise SIGSYS; with no delivery for it yet, kill.
        RET_TRAP | RET_KILL_THREAD | RET_KILL_PROCESS | _ => {
            crate::task::exit_current((action & RET_DATA_MASK) as i32);
        }
    }
}

/// The classic BPF interpreter over the 64-byte `data` window: A and X are
/// 64-bit registers; loads are ABS byte/half/word from `data`.
fn run(prog: &[Filter], data: &[u8; 64]) -> u32 {
    let mut a: u64 = 0;
    let mut x: u64 = 0;
    let mut pc = 0usize;
    let load = |k: u32, size: u16| -> u64 {
        let off = k as usize;
        match size {
            0x08 => {
                // B
                if off < 64 { data[off] as u64 } else { 0 }
            }
            0x04 => {
                // H
                if off + 1 < 64 {
                    u16::from_le_bytes([data[off], data[off + 1]]) as u64
                } else {
                    0
                }
            }
            _ => {
                // W (and anything else): 4 bytes
                if off + 3 < 64 {
                    u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]])
                        as u64
                } else {
                    0
                }
            }
        }
    };
    while pc < prog.len() {
        let f = prog[pc];
        let class = f.code & 0x07;
        match class {
            0x00 => {
                // BPF_LD: ABS loads into A.
                let size = f.code & 0x08 | (f.code & 0x04);
                a = load(f.k, size);
                pc += 1;
            }
            0x01 => {
                // BPF_LDX: ABS loads into X.
                let size = f.code & 0x08 | (f.code & 0x04);
                x = load(f.k, size);
                pc += 1;
            }
            0x04 => {
                // BPF_ALU, immediate only.
                let op = f.code & 0xf0;
                match op {
                    0x00 => a = a.wrapping_add(f.k as u64),
                    0x10 => a = a.wrapping_sub(f.k as u64),
                    0x20 => a = a.wrapping_mul(f.k as u64),
                    0x30 => a = if f.k != 0 { a / f.k as u64 } else { 0 },
                    0x40 => a = if f.k != 0 { a as i64 % f.k as i64 } else { 0 } as u64,
                    0x50 => a &= f.k as u64,
                    0x60 => a |= f.k as u64,
                    0x70 => a ^= f.k as u64,
                    0x80 => a = a.rotate_left(f.k as u32),
                    0x90 => a = a.rotate_right(f.k as u32),
                    0xa0 => a = if f.k >= 64 { 0 } else { a >> f.k },
                    0xb0 => a = if f.k >= 64 { 0 } else { a << f.k },
                    0xc0 => a = f.k as u64, // MOV
                    _ => {}
                }
                pc += 1;
            }
            0x05 => {
                // BPF_JMP.
                let op = f.code & 0xf0;
                let mut next = pc + 1;
                match op {
                    0x00 => {} // ja falls through? no: 0x05 is ja
                    0x05 => next = pc + 1 + f.k as usize, // ja
                    0x15 => {
                        // jEQ
                        if a == f.k as u64 {
                            next = pc + 1 + f.jt as usize
                        } else {
                            next = pc + 1 + f.jf as usize
                        }
                    }
                    0x25 => {
                        // jGT
                        if a > f.k as u64 {
                            next = pc + 1 + f.jt as usize
                        } else {
                            next = pc + 1 + f.jf as usize
                        }
                    }
                    0x35 => {
                        // jGE
                        if a >= f.k as u64 {
                            next = pc + 1 + f.jt as usize
                        } else {
                            next = pc + 1 + f.jf as usize
                        }
                    }
                    0x45 => {
                        // jSET
                        if a & f.k as u64 != 0 {
                            next = pc + 1 + f.jt as usize
                        } else {
                            next = pc + 1 + f.jf as usize
                        }
                    }
                    _ => {}
                }
                pc = next;
            }
            0x06 => return a as u32, // BPF_RET
            _ => pc += 1,
        }
    }
    RET_ALLOW
}
