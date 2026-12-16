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
/// IA32_FMASK: RFLAGS bits cleared on `syscall` entry (IF, TF, DF, NT, AC).
const IA32_FMASK: u32 = 0xc000_0084;
const RFLAGS_IF: u64 = 1 << 9;
const RFLAGS_TF: u64 = 1 << 8;
const RFLAGS_DF: u64 = 1 << 10;
const RFLAGS_NT: u64 = 1 << 14;
const RFLAGS_AC: u64 = 1 << 18;

/// STAR layout for our GDT (kernel CS 0x08, kernel DS 0x10, user data 0x18,
/// user code 0x20):
///   STAR[63:48] = user code | RPL3 = 0x23  -- `sysret` loads this as CS, and
///               its RPL becomes CPL 3;
///   STAR[47:32] = user data | RPL3 - 8 = 0x13 -- `sysret` loads SS from this;
///   STAR[31:16] = kernel CS (the sysenter CS; unused here).
const STAR_VALUE: u64 = ((USER_CS as u64) << 48) | (((USER_DS as u64) - 8) << 32) | (KERNEL_CS as u64);

/// The top of the running task's kernel stack: `syscall_entry` switches to
/// it (the `syscall` instruction does not change RSP), and the scheduler
/// updates it, together with TSS.rsp0, on every switch.
#[no_mangle]
static mut KSTACK_TOP: usize = 0;
/// The user RSP, parked for the two instructions between entry and the push.
#[no_mangle]
static mut USER_RSP_SCRATCH: usize = 0;

/// The user registers a `syscall` saved at the top of the task's kernel
/// stack, lowest address first. `fork` copies it, `execve` rewrites it, and
/// signal delivery will edit it; whatever it holds when the syscall returns is
/// what user mode resumes with (`rax` is overwritten by the return value).
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct UserFrame {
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
    /// User RFLAGS (restored by sysret from r11).
    pub rflags: u64,
    /// User RIP (restored by sysret from rcx).
    pub rip: u64,
    /// The syscall number on entry; the return value on exit.
    pub rax: u64,
    pub rsp: u64,
}

impl UserFrame {
    /// The twelve general registers in SigFrame order.
    pub fn gprs(&self) -> [u64; 12] {
        [self.r15, self.r14, self.r13, self.r12, self.rbx, self.rbp, self.rdi, self.rsi, self.rdx, self.r10, self.r8, self.r9]
    }
}

pub const USER_FRAME_SIZE: usize = core::mem::size_of::<UserFrame>();
const _: () = assert!(USER_FRAME_SIZE == 16 * 8);

global_asm!(
    r#"
    .section .text
    .global syscall_entry
    .type syscall_entry, @function
syscall_entry:
    /* The CPU has already: RCX<-RIP, R11<-RFLAGS, RFLAGS &= ~FMASK (IF
       clear), CS/SS<-STAR. It does NOT switch stacks: RSP is still the user
       stack. Park the user RSP, move to the ring-0 stack (single CPU, IF
       off, so one scratch slot is enough), and keep the user RSP at the top
       of the frame. Then build a uniform frame, call dispatch, restore, and
       sysret. The six argument registers are pushed so they form a
       contiguous Args block (a0 lowest). */
    mov [rip + {user_rsp}], rsp
    mov rsp, [rip + {kstack_top}]
    push qword ptr [rip + {user_rsp}]  /* user RSP           */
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
    mov [rip + {frame}], rsp /* frame base for rt_sigreturn */
    call {dispatch}
    mov [rsp + 112], rax   /* return value over the saved nr */
    call {sig_deliver}     /* run a ready signal handler before sysret */
    .global syscall_exit
syscall_exit:
    /* Also where a new task (fork child, /init) starts: RSP at its UserFrame. */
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
    pop rsp            /* user RSP     */
    sysretq

    /* context_switch(save: *mut usize, next_rsp: usize): save the callee-saved
       registers on this kernel stack, park RSP in *save, load next_rsp and
       resume whatever that stack was doing (another context_switch, or
       syscall_exit for a task that never ran). */
    .global context_switch
    .type context_switch, @function
context_switch:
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
    sig_deliver = sym crate::signal::deliver::deliver_exit_c,
    user_rsp = sym SYSCALL_USER_RSP,
    frame = sym SYSCALL_FRAME,
    kstack_top = sym SYSCALL_KSTACK_TOP,
);

/// The kernel frame `syscall_entry` built for the current syscall: the
/// saved user RIP is at +104 and the saved user RSP at +120. rt_sigreturn
/// patches them in place.
#[no_mangle]
static mut SYSCALL_FRAME: u64 = 0;

/// The current syscall's kernel frame base (see SYSCALL_FRAME).
pub fn syscall_frame() -> usize {
    // SAFETY: single CPU; only syscall_entry writes this, and we read it
    // while dispatch runs on that very frame.
    unsafe { SYSCALL_FRAME as usize }
}

/// The user RSP the current syscall trapped with.
pub fn user_rsp() -> u64 {
    // SAFETY: single CPU; only syscall_entry writes this.
    unsafe { SYSCALL_USER_RSP }
}

/// Scratch slot for the user RSP between `syscall` and the switch to the
/// ring-0 stack. Only touched by `syscall_entry`, with IF clear.
#[no_mangle]
static mut SYSCALL_USER_RSP: u64 = 0;
/// The stack `syscall_entry` runs dispatch on (the TSS rsp0 stack), set by `init`.
#[no_mangle]
static mut SYSCALL_KSTACK_TOP: u64 = 0;

extern "C" {
    static syscall_exit: u8;
    fn context_switch(save: *mut usize, next_rsp: usize);
}

/// Point `syscall_entry` and the TSS at a task's kernel stack top.
pub fn set_kernel_stack(top: usize) {
    // SAFETY: single CPU, interrupts off in the kernel; plain stores.
    unsafe { KSTACK_TOP = top };
    // `syscall_entry` loads RSP from SYSCALL_KSTACK_TOP, so it must be the same
    // stack `user_frame()` reads (KSTACK_TOP). Otherwise a task's syscall frame
    // lands on the boot ring-0 stack while fork/execve read the task's own,
    // and the child resumes with the wrong (initial) frame.
    unsafe { SYSCALL_KSTACK_TOP = top as u64 };
    super::gdt::set_rsp0(top as u64);
}

/// The running task's saved user registers (the top of its kernel stack).
/// Only meaningful inside a syscall.
pub fn user_frame() -> &'static mut UserFrame {
    // SAFETY: KSTACK_TOP is the running task's stack top and syscall_entry put
    // a UserFrame right below it; nothing else aliases it during the syscall.
    unsafe { &mut *((KSTACK_TOP - USER_FRAME_SIZE) as *mut UserFrame) }
}

/// Lay out a never-run task's kernel stack so that switching to it returns
/// to user mode with `frame`: the frame at the top, below it the address of
/// `syscall_exit` and six zeroed callee-saved slots for `context_switch` to
/// pop. Returns the RSP to switch to. `top` must be 16-byte aligned.
pub fn prepare_stack(top: usize, frame: &UserFrame) -> usize {
    let f = top - USER_FRAME_SIZE;
    let ret = f - 8;
    let rsp = ret - 6 * 8;
    // SAFETY: the caller owns [top - 4096, top) of a fresh kernel stack.
    unsafe {
        core::ptr::write(f as *mut UserFrame, *frame);
        core::ptr::write(ret as *mut u64, &raw const syscall_exit as u64);
        core::ptr::write_bytes(rsp as *mut u8, 0, 6 * 8);
    }
    rsp
}

/// Switch kernel stacks: save this context's RSP into `*save` and resume `next`.
///
/// # Safety
/// `next` must be an RSP saved by `context_switch` or made by `prepare_stack`,
/// on a stack that is still alive.
pub unsafe fn switch(save: *mut usize, next: usize) {
    context_switch(save, next)
}

/// IA32_FS_BASE: the user TLS base.
const IA32_FS_BASE: u32 = 0xc000_0100;

pub fn read_fs_base() -> u64 {
    rdmsr(IA32_FS_BASE)
}

pub fn write_fs_base(v: u64) {
    wrmsr(IA32_FS_BASE, v)
}

/// The 512-byte FXSAVE area holding a task's x87/SSE state.
#[repr(C, align(16))]
#[derive(Clone)]
pub struct FpuState(pub [u8; 512]);

impl FpuState {
    /// The power-on state: x87 initialised, MXCSR 0x1f80 (all exceptions masked).
    pub fn initial() -> FpuState {
        let mut s = FpuState([0; 512]);
        // FCW 0x037f, MXCSR 0x1f80 (offset 24), MXCSR_MASK left 0.
        s.0[0] = 0x7f;
        s.0[1] = 0x03;
        s.0[24..28].copy_from_slice(&0x1f80u32.to_le_bytes());
        s
    }

    /// Save the CPU's current x87/SSE registers here.
    pub fn save(&mut self) {
        // SAFETY: a 16-byte-aligned 512-byte area; CR4.OSFXSR is set at boot.
        unsafe { asm!("fxsave64 [{}]", in(reg) self.0.as_mut_ptr(), options(nostack, preserves_flags)) };
    }

    /// Load the x87/SSE registers from here.
    pub fn restore(&self) {
        // SAFETY: as in `save`; the area holds a valid FXSAVE image.
        unsafe { asm!("fxrstor64 [{}]", in(reg) self.0.as_ptr(), options(nostack, preserves_flags)) };
    }
}

extern "C" {
    /// The `syscall` entry stub (address goes into IA32_LSTAR).
    static syscall_entry: u8;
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
    // Clear IF, and like Linux also TF, DF, NT and AC: the kernel's Rust code
    // assumes DF=0 (rep movs/stos) and must not single-step or alignment-check.
    // Blocking waits (pause, timer waits) re-enable IF around their loop.
    wrmsr(IA32_FMASK, RFLAGS_IF | RFLAGS_TF | RFLAGS_DF | RFLAGS_NT | RFLAGS_AC);
    // SAFETY: written once here, before the first `syscall`; read only by
    // `syscall_entry`.
    unsafe { SYSCALL_KSTACK_TOP = super::gdt::ring0_stack_top() };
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
