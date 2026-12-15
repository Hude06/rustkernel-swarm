//! The `syscall` instruction entry and the first jump to ring 3.
//!
//! `init` programs the four MSRs the fast system-call path needs --
//! `IA32_EFER.SCE` (enable `syscall`/`sysret`), `IA32_STAR` (the CS/SS the
//! `sysret` returns to), `IA32_LSTAR` (the entry stub) and `IA32_FMASK` (clear
//! IF on entry) -- and installs the entry stub, which switches to the ring-0
//! stack the TSS provides, saves the user registers, calls
//! `syscall::table::dispatch` and returns with `sysret`.
//!
//! `enter_user` is the one-time jump into user mode: an `iretq` to a ring-3
//! RIP/RSP with interrupts on, using the user segments the GDT provides.
//!
//! All `unsafe` stays in this module and in `mm`; callers get safe functions.

use core::arch::{asm, global_asm};

use super::gdt::{KERNEL_CS, USER_CS, USER_DS};

/// IA32_EFER: enable the syscall/sysret extensions (bit 0) and long mode (bit 11).
const IA32_EFER: u32 = 0xc000_0080;
const EFER_SCE: u64 = 1 << 0;
const EFER_LMA: u64 = 1 << 11;
/// IA32_STAR: CS/SS selectors for sysret.
const IA32_STAR: u32 = 0xc000_0081;
/// IA32_LSTAR: the 64-bit entry point for `syscall`.
const IA32_LSTAR: u32 = 0xc000_0082;
/// IA32_FMASK: RFLAGS bits cleared on `syscall` entry (IF).
const IA32_FMASK: u32 = 0xc000_0084;
const RFLAGS_IF: u64 = 1 << 9;

/// STAR layout for our GDT (kernel CS 0x08, kernel DS 0x10, user data 0x18,
/// user code 0x20):
///   STAR[63:48] = user code | RPL3 = 0x23  -- `sysret` loads this as CS, and
///               its RPL becomes CPL 3;
///   STAR[47:32] = user data | RPL3 - 8 = 0x13 -- `sysret` loads SS from this;
///   STAR[31:16] = kernel CS (the sysenter CS; unused here).
const STAR_VALUE: u64 = ((USER_CS as u64) << 48) | (((USER_DS as u64) - 8) << 32) | (KERNEL_CS as u64);

global_asm!(
    r#"
    .section .text
    .global syscall_entry
    .type syscall_entry, @function
syscall_entry:
    /* The CPU has already: RIP<-RCX, RFLAGS<-R11 & ~FMASK (IF clear), CS/SS
       <-STAR. RSP is still the user's: stash it and switch to the running
       task's kernel stack (one CPU, interrupts off, so a global scratch slot
       is safe). Then build a SyscallFrame, call dispatch, restore, sysret.
       The six argument registers are pushed so they form a contiguous Args
       block (a0 lowest). */
    mov [rip + {user_rsp}], rsp
    mov rsp, [rip + {kstack_top}]
    push qword ptr [rip + {user_rsp}] /* user RSP                 */
    push rax            /* nr                                */
    push rcx            /* user RIP                          */
    push r11            /* user RFLAGS                       */
    push r9             /* a5                                */
    push r8             /* a4                                */
    push r10            /* a3                                */
    push rdx            /* a2                                */
    push rsi            /* a1                                */
    push rdi            /* a0  <- &Args points here          */
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    /* offsets from rsp: r15+0 r14+8 r13+16 r12+24 rbx+32 rbp+40,
       a0+48 a1+56 a2+64 a3+72 a4+80 a5+88, rflags+96 rip+104 nr+112 rsp+120 */
    mov rdi, [rsp + 112]   /* nr   */
    lea rsi, [rsp + 48]    /* Args */
    cld
    call {dispatch}
    mov [rsp + 112], rax   /* return value over the saved nr */
    .global syscall_return
syscall_return:
    /* RSP points at a SyscallFrame (also where a forked child starts). */
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    /* Restore the six argument registers: the caller's inline asm treats them
       as live across the `syscall` (they are inputs, not clobbers), so a
       hoisted argument load must survive the trap. */
    pop rdi
    pop rsi
    pop rdx
    pop r10
    pop r8
    pop r9
    pop r11            /* user RFLAGS */
    pop rcx            /* user RIP    */
    pop rax            /* return value */
    mov rsp, [rsp]     /* user RSP    */
    sysretq

    /* switch_context(save: *mut usize, next: usize): save the callee-saved
       registers on this stack, store RSP in *save, load `next` and pop the
       next task's callee-saved registers; `ret` resumes it. */
    .global switch_context
switch_context:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    mov [rdi], rsp
    mov rsp, rsi
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
    "#,
    dispatch = sym crate::syscall::table::dispatch,
    user_rsp = sym USER_RSP_SCRATCH,
    kstack_top = sym KSTACK_TOP,
);

const BOOT_KSTACK_SIZE: usize = 16 * 1024;
#[repr(C, align(16))]
struct BootStack([u8; BOOT_KSTACK_SIZE]);
static mut BOOT_KSTACK: BootStack = BootStack([0; BOOT_KSTACK_SIZE]);

/// The user RSP between `syscall` and the switch to the kernel stack.
#[no_mangle]
static mut USER_RSP_SCRATCH: u64 = 0;
/// Top of the running task's kernel stack (the syscall entry loads it).
#[no_mangle]
static mut KSTACK_TOP: u64 = 0;

/// What the syscall entry saves on the kernel stack, lowest address first.
/// A forked child starts at `syscall_return` with one of these at its RSP.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct SyscallFrame {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub rbx: u64,
    pub rbp: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub r10: u64,
    pub r8: u64,
    pub r9: u64,
    pub rflags: u64,
    pub rip: u64,
    pub rax: u64,
    pub rsp: u64,
}

pub const FRAME_SIZE: usize = core::mem::size_of::<SyscallFrame>();
const _: () = assert!(FRAME_SIZE == 128);

/// RFLAGS for a fresh user context: IF plus the always-one bit 1.
pub const USER_RFLAGS: u64 = RFLAGS_IF | 0x2;

/// Make `top` the kernel stack for the next syscall or ring-3 interrupt.
pub fn set_kernel_stack(top: usize) {
    // SAFETY: single CPU; read only by the syscall entry with interrupts off.
    unsafe { KSTACK_TOP = top as u64 };
    super::gdt::set_rsp0(top as u64);
}

/// The syscall frame of the running task: at the top of its kernel stack.
/// Only meaningful while handling a syscall.
pub fn current_frame() -> &'static mut SyscallFrame {
    // SAFETY: inside a syscall the entry stub built exactly this frame just
    // below KSTACK_TOP, and nothing else aliases it while dispatch runs.
    unsafe { &mut *((KSTACK_TOP as usize - FRAME_SIZE) as *mut SyscallFrame) }
}

/// Lay out a new task's kernel stack so that `switch_context` into it lands
/// in `syscall_return` with `frame` popped into the user registers. Returns
/// the RSP to hand to `switch_context`. `stack` must be 16-byte aligned at
/// its end and at least a page.
pub fn prepare_fork_stack(stack: &mut [u128], frame: &SyscallFrame) -> usize {
    let top = stack.as_ptr() as usize + stack.len() * 16;
    assert!(top % 16 == 0 && stack.len() * 16 >= FRAME_SIZE + 64);
    let fptr = top - FRAME_SIZE;
    // switch_context pops r15 r14 r13 r12 rbx rbp, then rets.
    let sp = fptr - 7 * 8;
    // SAFETY: both writes land inside `stack`, checked above.
    unsafe {
        core::ptr::write(fptr as *mut SyscallFrame, *frame);
        for i in 0..6 {
            core::ptr::write((sp + i * 8) as *mut u64, 0);
        }
        core::ptr::write((sp + 6 * 8) as *mut u64, &raw const syscall_return as u64);
    }
    sp
}

/// Save the running context in `*save` and resume the one at `next`.
pub fn switch(save: &mut usize, next: usize) {
    // SAFETY: `next` came from a previous `switch` save or `prepare_fork_stack`.
    unsafe { switch_context(save as *mut usize, next) }
}

const IA32_FS_BASE: u32 = 0xc000_0100;

/// Set the user FS base (TLS pointer).
pub fn set_fs_base(v: u64) {
    wrmsr(IA32_FS_BASE, v);
}

extern "C" {
    /// The `syscall` entry stub (address goes into IA32_LSTAR).
    static syscall_entry: u8;
    /// Where a forked child first runs: pops a SyscallFrame and sysrets.
    static syscall_return: u8;
    fn switch_context(save: *mut usize, next: usize);
}

fn wrmsr(msr: u32, value: u64) {
    // SAFETY: writing a model-specific register; `value` fits the 64-bit MSR.
    unsafe {
        asm!("wrmsr", in("ecx") msr, in("eax") (value as u32) as u32, in("edx") (value >> 32) as u32,
             options(nomem, nostack, preserves_flags));
    }
}

fn rdmsr(msr: u32) -> u64 {
    let lo: u32;
    let hi: u32;
    // SAFETY: reading a model-specific register.
    unsafe {
        asm!("rdmsr", in("ecx") msr, out("eax") lo, out("edx") hi,
             options(nomem, nostack, preserves_flags));
    }
    ((hi as u64) << 32) | lo as u64
}

/// Program SCE, STAR, LSTAR and FMASK. Call once, after `arch::init`.
pub fn init() {
    let efer = rdmsr(IA32_EFER);
    wrmsr(IA32_EFER, efer | EFER_SCE | EFER_LMA);
    wrmsr(IA32_STAR, STAR_VALUE);
    wrmsr(IA32_LSTAR, &raw const syscall_entry as u64);
    wrmsr(IA32_FMASK, RFLAGS_IF | (1 << 10)); // IF, and DF so `cld` holds
    // Until the first task exists, syscalls (the ring-3 self-test) use a
    // static boot stack.
    set_kernel_stack(&raw const BOOT_KSTACK as usize + BOOT_KSTACK_SIZE);
    // The IDT has no gates for external interrupts yet. Mask both PICs so the
    // ring-3 self-test can run with IF set without a spurious interrupt hitting
    // an empty gate and double-faulting.
    // SAFETY: programming the two 8259s' mask registers; interrupts are off here.
    unsafe {
        asm!("out 0x21, al", in("al") 0xffu8, options(nomem, nostack, preserves_flags));
        asm!("out 0xa1, al", in("al") 0xffu8, options(nomem, nostack, preserves_flags));
    }
}

/// Jump to ring 3 at `rip`/`rsp` with interrupts on, via `iretq`. This is the
/// one-time entry into user mode; after it, the program runs until it traps.
///
/// # Safety
/// `rip` must be a valid ring-3 code address and `rsp` a valid ring-3 stack.
pub unsafe fn enter_user(rip: usize, rsp: usize) -> ! {
    // iretq frame, high to low: SS, RSP, RFLAGS, CS, RIP. RFLAGS = IF set.
    // Disable interrupts first so nothing fires between the pushes and the iretq.
    asm!(
        "cli",
        "push {ss}",
        "push {rsp}",
        "push {rflags}",
        "push {cs}",
        "push {rip}",
        "iretq",
        ss = in(reg) USER_DS as u64,
        rsp = in(reg) rsp,
        rflags = in(reg) (RFLAGS_IF | 0x2u64),
        cs = in(reg) USER_CS as u64,
        rip = in(reg) rip,
        options(noreturn),
    )
}
// ---------------------------------------------------------------- self-test

/// User virtual addresses the self-test maps: code, the message and a stack.
const CODE_VA: usize = 0x0000_0000_4000_0000;
const MSG_VA: usize = 0x0000_0000_4000_1000;
const STK_VA: usize = 0x0000_0000_5000_0000;

const MSG: &[u8] = b"hello from ring 3\n";

/// The ring-3 stub: write(1, MSG, len) then exit_group(0), then spin.
/// Hand-assembled: mov eax,1 / mov edi,1 / mov esi,MSG / mov edx,len /
/// syscall / mov eax,231 / xor edi,edi / syscall / cli / jmp $.
const STUB: &[u8] = &[
    0xb8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1 (write)
    0xbf, 0x01, 0x00, 0x00, 0x00, // mov edi, 1 (fd)
    0xbe, 0x00, 0x10, 0x00, 0x40, // mov esi, MSG_VA
    0xba, 0x11, 0x00, 0x00, 0x00, // mov edx, len
    0x0f, 0x05, // syscall
    0xb8, 0xe7, 0x00, 0x00, 0x00, // mov eax, 231 (exit_group)
    0x31, 0xff, // xor edi, edi
    0x0f, 0x05, // syscall
    0xfa, // cli
    0xeb, 0xfe, // jmp $
];

/// Drop to ring 3, run the stub (which writes a line through the `write`
/// syscall and then exits the group), proving the whole path: `syscall` entry,
/// dispatch, `sysret` and the first `iretq` into user mode.
pub fn selftest() {
    use crate::mm::frame::{alloc_frame, FRAME_SIZE};
    use crate::mm::pagetable::{AddressSpace, PageFlags};

    let mut aspace = match AddressSpace::new_user() {
        Ok(a) => a,
        Err(_) => return,
    };
    let exec = PageFlags::USER;
    let Some(code) = alloc_frame() else { return };
    if aspace.map_page(CODE_VA, code, exec).is_err() {
        return;
    }
    let Some(msg) = alloc_frame() else { return };
    if aspace.map_page(MSG_VA, msg, PageFlags::READ_WRITE).is_err() {
        return;
    }
    let Some(stk) = alloc_frame() else { return };
    if aspace.map_page(STK_VA, stk, PageFlags::READ_WRITE).is_err() {
        return;
    }
    aspace.activate();
    // SAFETY: the three frames are mapped at the VAs above and sized a frame.
    unsafe {
        core::ptr::copy_nonoverlapping(STUB.as_ptr(), CODE_VA as *mut u8, STUB.len());
        core::ptr::copy_nonoverlapping(MSG.as_ptr(), MSG_VA as *mut u8, MSG.len());
    }
    crate::println!("rustkernel: syscall: entering ring 3 at {CODE_VA:#x}");
    // SAFETY: CODE_VA holds the stub, STK_VA + FRAME_SIZE is a mapped stack.
    unsafe { enter_user(CODE_VA, STK_VA + FRAME_SIZE) };
}
