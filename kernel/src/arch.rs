//! arch: the x86-64 protection machinery — GDT, TSS and IDT.
//!
//! `src/boot.rs` leaves the CPU in long mode with a GDT that has no user
//! segments, no TSS and no IDT. This module installs all three:
//!
//! * a GDT with kernel and user code and data segments (selectors
//!   0x08 / 0x10 / 0x1b / 0x23),
//! * a TSS whose RSP0 names the kernel stack to land on when ring 3 traps,
//! * an IDT of 256 interrupt gates, each of which reports the vector, the
//!   error code, RIP and CR2 on the serial console and then halts.
//!
//! `install` is the safe entry point; every `unsafe` operation sits behind it.
//! `selftest` drops to ring 3 and reads an unmapped page, so the whole
//! ring 3 -> TSS -> #PF path is exercised and its result printed.

use core::arch::{asm, global_asm};
use core::mem::size_of;
use core::ptr;

use crate::println;

/// Selectors into the GDT installed by `install`.
pub const SEL_KERNEL_CODE: u16 = 0x08;
pub const SEL_KERNEL_DATA: u16 = 0x10;
pub const SEL_USER_CODE: u16 = 0x1b;
pub const SEL_USER_DATA: u16 = 0x23;

/// Long-mode code and compatibility data descriptors, as `src/boot.rs` uses.
const DESC_KERNEL_CODE: u64 = 0x00af_9a00_0000_ffff;
const DESC_KERNEL_DATA: u64 = 0x00cf_9200_0000_ffff;
/// The same two segments with the user/supervisor bit set, so that ring 3 may
/// execute and read them.
const DESC_USER_CODE: u64 = 0x00af_fa00_0000_ffff;
const DESC_USER_DATA: u64 = 0x00cf_f200_0000_ffff;

/// The user/supervisor bit of a page-table entry.
const USER_BIT: u64 = 1 << 2;

/// The 64-bit TSS. RSP0 sits at byte offset 4, immediately after the 4 reserved
/// bytes, so the layout is packed rather than `repr(C)` with aligned fields.
#[repr(C, packed)]
struct Tss64 {
    reserved: u32,
    rsp0: u64,
    rsp1: u64,
    rsp2: u64,
    reserved2: u64,
    ist: [u64; 7],
    reserved3: u64,
    reserved4: u16,
    ioemap_base: u16,
}

impl Tss64 {
    const fn zeroed() -> Tss64 {
        Tss64 {
            reserved: 0,
            rsp0: 0,
            rsp1: 0,
            rsp2: 0,
            reserved2: 0,
            ist: [0; 7],
            reserved3: 0,
            reserved4: 0,
            ioemap_base: 0,
        }
    }
}

/// A 16-byte-aligned block of stack.
#[repr(align(16))]
struct Stack<const N: usize>([u8; N]);

/// Number of entries in each table, and the limits `lgdt`/`lidt` are given.
const GDT_ENTRIES: usize = 8;
const IDT_ENTRIES: usize = 256;
const GDT_LIMIT: u16 = (GDT_ENTRIES as u16) * 8 - 1;
const IDT_LIMIT: u16 = (IDT_ENTRIES as u16) * 16 - 1;

const KERNEL_STACK_SIZE: usize = 8192;
const USER_STACK_SIZE: usize = 4096;

static mut GDT: [u64; GDT_ENTRIES] = [0; GDT_ENTRIES];
static mut IDT: [u64; IDT_ENTRIES * 2] = [0; IDT_ENTRIES * 2];
static mut TSS: Tss64 = Tss64::zeroed();

/// The kernel stack the CPU lands on for a trap taken from ring 3.
static mut KERNEL_STACK: Stack<KERNEL_STACK_SIZE> = Stack([0; KERNEL_STACK_SIZE]);
static mut USER_STACK: Stack<USER_STACK_SIZE> = Stack([0; USER_STACK_SIZE]);

/// The 10-byte pseudo-descriptor `lgdt`, `lidt` and `ltr` read.
#[repr(C, packed)]
struct TablePointer {
    limit: u16,
    base: u64,
}

#[no_mangle]
static mut GDT_PTR: TablePointer = TablePointer { limit: 0, base: 0 };
#[no_mangle]
static mut IDT_PTR: TablePointer = TablePointer { limit: 0, base: 0 };

/// Selector of the TSS descriptor: GDT entry 5. `ltr [TSS_SEL]` reads it.
#[no_mangle]
static TSS_SEL: u16 = 0x28;

extern "C" {
    static exc_stubs: u8;
    static arch_ring3_probe: u8;
    static boot_pml4: [u64; 512];
}

global_asm!(
    r#"
    .section .text.exc, "ax"

    // One 16-byte stub per vector: push the vector number, then fall into the
    // common handler.
    .set exc_vec, 0
    .p2align 4
    .global exc_stubs
exc_stubs:
    .rept 256
    push exc_vec
    jmp exc_common
    .p2align 4
    .set exc_vec, exc_vec + 1
    .endr

exc_common:
    pop rdi                 // the vector, pushed by the stub
    mov rsi, rdi
    and rsi, 63             // only vectors 0..=63 can carry an error code
    mov rax, 0x7d00         // bits 8, 10, 11, 12, 13, 14
    bt rax, rsi
    jnc 1f
    pop rsi                 // the error code the CPU pushed
    jmp 2f
1:  xor esi, esi
2:  pop rdx                 // RIP
    pop rax                 // CS
    pop rax                 // RFLAGS
    pop r9                  // the faulting RSP
    pop rax                 // SS
    mov rcx, cr2
    mov r8, rsp             // RSP0: the CPU switched to the TSS stack
    and rsp, -16
    call exc_handler
3:  cli
4:  hlt
    jmp 4b

    .p2align 4
    .global arch_ring3_probe
arch_ring3_probe:
    mov rcx, 0x100000000    // past the identity-mapped first 4 GiB
    mov rax, [rcx]          // #PF: not present, read, user
5:  cli
6:  hlt
    jmp 6b
    "#
);

/// Reports an exception and halts. `exc_common` hands it the first six
/// arguments in rdi, rsi, rdx, rcx, r8, r9.
#[no_mangle]
extern "C" fn exc_handler(
    vector: u64,
    error: u64,
    rip: u64,
    cr2: u64,
    kernel_rsp: u64,
    user_rsp: u64,
) -> ! {
    println!(
        "rustkernel: EXCEPTION vec={} err={:#x} rip={:#x} cr2={:#x} \
         kernel_rsp={:#x} user_rsp={:#x}",
        vector, error, rip, cr2, kernel_rsp, user_rsp
    );
    crate::halt()
}

/// Mark the boot page tables user-accessible so that ring 3 can execute the
/// kernel text and read the kernel data it is about to jump through.
///
/// The boot tables map the first 4 GiB as supervisor-only. Every level on the
/// path to those 4 GiB needs the user/supervisor bit set; the entries are
/// updated with volatile accesses because a read-modify-write through a raw
/// pointer would be narrowed to a single byte.
unsafe fn enable_user_access() {
    let pml4 = ptr::addr_of!(boot_pml4) as *mut u64;
    let pdpt = (ptr::read_volatile(pml4) & !0xfff) as *mut u64;
    for i in 0..4 {
        let entry = ptr::read_volatile(pdpt.add(i));
        ptr::write_volatile(pdpt.add(i), entry | USER_BIT);
        let pd = (entry & !0xfff) as *mut u64;
        for j in 0..512 {
            let leaf = ptr::read_volatile(pd.add(j));
            ptr::write_volatile(pd.add(j), leaf | USER_BIT);
        }
    }
    let entry = ptr::read_volatile(pml4);
    ptr::write_volatile(pml4, entry | USER_BIT);
}

unsafe fn write_gdt() {
    GDT[0] = 0; // null
    GDT[1] = DESC_KERNEL_CODE; // 0x08
    GDT[2] = DESC_KERNEL_DATA; // 0x10
    GDT[3] = DESC_USER_CODE; // 0x1b
    GDT[4] = DESC_USER_DATA; // 0x23
    GDT[5] = 0; // the TSS, filled in by write_tss
    GDT[6] = 0; // bits 63:32 of the TSS base, filled in by write_tss
    GDT[7] = 0;
}

/// Fill in the TSS and its GDT descriptor, and return the RSP0 the CPU will
/// use for a trap taken from ring 3.
unsafe fn write_tss() -> u64 {
    let tss = ptr::addr_of!(TSS) as u64;
    let rsp0 = ptr::addr_of!(KERNEL_STACK) as u64 + size_of::<Stack<KERNEL_STACK_SIZE>>() as u64;
    TSS.rsp0 = rsp0;

    // A 64-bit available TSS: limit 0x7f, so a 128-byte TSS, and access byte
    // 0x89 = present, DPL 0, system descriptor (S = 0), type 9 (64-bit TSS).
    GDT[5] = 0x7f
        | ((tss & 0x00ff_ffff) << 16)
        | (0x89 << 40)
        | ((tss >> 24) << 56);
    // Bits 63:32 of the TSS base live in the entry after the descriptor.
    GDT[6] = (tss >> 32) & 0xffff_ffff;

    rsp0
}

/// One interrupt gate per vector. IST 0 means a trap taken from ring 3 lands
/// on the TSS RSP0 stack; the gate selector is kernel code, so the new CPL is
/// 0.
unsafe fn write_idt() {
    let base = ptr::addr_of!(exc_stubs) as u64;
    for n in 0..256 {
        let addr = base + (n as u64) * 16;
        IDT[2 * n] = (addr & 0xffff)
            | ((SEL_KERNEL_CODE as u64) << 16)
            | (0x8e << 40)
            | (((addr >> 16) & 0xffff) << 48);
        IDT[2 * n + 1] = (addr >> 32) & 0xffff_ffff;
    }
}

/// Move the two 8259 PICs off vectors 0..=15 and mask every line.
///
/// The vectors 0..=15 are the CPU's own exceptions, and vector 8 is #DF, so a
/// PIC left on its reset vector would collide with an exception and `exc_common`
/// would pop an error code that was never pushed. Remapping to 0x20..=0x2f keeps
/// the two apart. Masking matters here too: the PICs come out of reset with
/// every line enabled, so an unmasked timer would trap through the IDT at an
/// arbitrary point and the report would not be the fault that was meant.
unsafe fn pic_init() {
    // Wait long enough for the controller to accept the next byte. Reading the
    // "free running" output of the PIT is the usual way to burn a few microseconds.
    let mut spin = 0u32;
    loop {
        if crate::serial::inb(0x61) & 0x80 != 0 {
            break;
        }
        spin += 1;
        if spin > 100_000 {
            break;
        }
    }

    // ICW1: edge triggered, single mode, call for ICW4.
    crate::serial::outb(0x20, 0x11);
    crate::serial::outb(0xa0, 0x11);
    // ICW2: the interrupt vector base of the master and the slave.
    crate::serial::outb(0x21, 0x20);
    crate::serial::outb(0xa1, 0x28);
    // ICW3: which line of the master the slave hangs off, and the slave's own id.
    crate::serial::outb(0x21, 0x04);
    crate::serial::outb(0xa1, 0x02);
    // ICW4: 8086 mode, automatic EOI, static nested mode.
    crate::serial::outb(0x21, 0x01);
    crate::serial::outb(0xa1, 0x01);
    // OCW1: mask every line until something asks for a specific one.
    crate::serial::outb(0x21, 0xff);
    crate::serial::outb(0xa1, 0xff);
}

/// Install the GDT, the TSS and the IDT, and make the boot page tables
/// user-accessible. Call once, after the console works.
pub fn install() {
    unsafe {
        enable_user_access();
        pic_init();
        write_gdt();
        let rsp0 = write_tss();
        write_idt();

        GDT_PTR = TablePointer {
            limit: GDT_LIMIT,
            base: ptr::addr_of!(GDT) as u64,
        };
        IDT_PTR = TablePointer {
            limit: IDT_LIMIT,
            base: ptr::addr_of!(IDT) as u64,
        };

        asm!("lgdt [GDT_PTR]", options(nostack, preserves_flags));
        asm!("ltr [TSS_SEL]", options(nostack, preserves_flags));
        asm!("lidt [IDT_PTR]", options(nostack, preserves_flags));

        println!(
            "rustkernel: arch: gdt {} entries (kernel {:#x}/{:#x}, user {:#x}/{:#x}), tss rsp0 {:#x}, idt 256 gates",
            GDT_ENTRIES,
            SEL_KERNEL_CODE,
            SEL_KERNEL_DATA,
            SEL_USER_CODE,
            SEL_USER_DATA,
            rsp0
        );
    }
}

/// Drop to ring 3 and read a page that is not mapped. The #PF that takes is
/// the proof that the TSS stack switch works: the `kernel_rsp` in the report
/// must be the RSP0 `install` printed.
pub fn selftest() -> ! {
    unsafe {
        let user_rsp =
            ptr::addr_of!(USER_STACK) as u64 + size_of::<Stack<USER_STACK_SIZE>>() as u64;
        let probe = ptr::addr_of!(arch_ring3_probe) as u64;
        println!(
            "rustkernel: arch: selftest, iretq to ring 3 at {:#x} with rsp {:#x}",
            probe, user_rsp
        );
        asm!(
            "push {ss}",
            "push {sp}",
            "push {fl}",
            "push {cs}",
            "push {ip}",
            "iretq",
            ss = in(reg) SEL_USER_DATA as u64,
            sp = in(reg) user_rsp,
            fl = in(reg) 0x202u64,
            cs = in(reg) SEL_USER_CODE as u64,
            ip = in(reg) probe,
            options(noreturn),
        )
    }
}