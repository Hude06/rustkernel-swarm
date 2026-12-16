//! Symmetric multiprocessing: per-CPU state, AP bring-up (INIT-SIPI-SIPI),
//! the per-CPU LAPIC (TSC-deadline timer + reschedule IPIs) and the GS-based
//! `this()` accessor every per-CPU static hangs off.
//!
//! The boot CPU (index 0) is the one QEMU's PVH loader entered. `boot` runs
//! after the PIT is up: it calibrates the TSC against the 100 Hz PIT, parses
//! the ACPI MADT for the LAPIC ids, brings every AP up on a trampoline at
//! physical 0x8000 and starts the per-CPU LAPIC timers. Each CPU's `Cpu`
//! struct holds its ring-0 stack, GDT, TSS and the per-CPU syscall slots;
//! `IA32_GS_BASE` points at it, so `this()` is one `rdmsr` away.

use alloc::vec::Vec;
use core::arch::{asm, global_asm};
use core::sync::atomic::{AtomicBool, Ordering};

use super::gdt::{self, Tss};

/// The most CPUs the kernel brings up (q35 -smp 4 today; eight is the cap).
pub const MAX_CPUS: usize = 8;
/// Physical address of the AP trampoline (below the kernel's 1 MiB load).
const TRAMP_PADDR: u32 = 0x8000;
/// LAPIC MMIO base.
const LAPIC_BASE: usize = 0xfee0_0000;
/// IA32_GS_BASE: the per-CPU pointer.
const IA32_GS_BASE: u32 = 0xc000_0101;
/// IA32_TSC_DEADLINE.
const IA32_TSC_DEADLINE: u32 = 0x0000_06e0;
/// IDT vectors: 128 = per-CPU LAPIC timer, 129 = reschedule IPI.
pub const VEC_TIMER: u64 = 128;
pub const VEC_IPI: u64 = 129;
/// Spurious-interrupt vector (LAPIC SVR bits 7:0); must be 0x80..=0xff.
const SPURIOUS_VEC: u8 = 0xff;

/// Per-CPU ring-0 stack (TSS.rsp0), double-fault stack and AP trampoline
/// stack sizes.
const RING0_SIZE: usize = 64 * 1024;
const DF_SIZE: usize = 16 * 1024;
const AP_STACK_SIZE: usize = 16 * 1024;

/// The per-CPU state. The first five fields are the hot syscall slots the
/// `syscall_entry` stub reaches through GS with fixed displacements (see the
/// offset asserts below); the rest is reached through `this()`.
#[repr(C)]
pub struct Cpu {
    // --- hot slots, GS-relative in the entry stub (offsets asserted) ---
    /// User RSP parked by `syscall_entry` (offset 0).
    pub user_rsp: u64,
    /// The running task's kernel stack top (offset 8).
    pub kstack_top: u64,
    /// The current syscall's kernel frame base (offset 16).
    pub syscall_frame: u64,
    /// The stack `syscall_entry` runs dispatch on (offset 24).
    pub syscall_kstack_top: u64,
    /// Scratch for the user RSP between entry and the switch (offset 32).
    pub user_rsp_scratch: u64,
    // --- scheduler state ---
    /// This CPU's index (0 = boot CPU).
    pub index: u32,
    /// This CPU's LAPIC id.
    pub lapic_id: u32,
    /// Pid of the task running on this CPU (0 = none yet).
    pub current: u32,
    /// This CPU's timer ticks (100 Hz).
    pub ticks: u64,
    /// Ticks left in the current scheduling slice.
    pub slice: u64,
    /// True while this CPU sits in its idle hlt loop.
    pub idle: bool,
    /// Set by a reschedule IPI that landed on a busy CPU.
    pub resched: bool,
    /// Where `switch_to` parks this CPU's RSP when no task is current.
    pub save_slot: usize,
    /// AP has finished `ap_main`'s setup and joined the scheduler loop.
    pub ap_ready: AtomicBool,
    // --- per-task current pointers (set by `install` on every switch) ---
    pub proc_mem: *mut crate::proc::Proc,
    pub proc_files: *mut crate::syscall::proc::Proc,
    pub vma: Option<*mut crate::mm::vma::VmaSpace>,
    // --- per-CPU descriptor tables ---
    pub gdt: [u64; 7],
    pub tss: Tss,
    pub ring0: [u8; RING0_SIZE],
    pub dfstack: [u8; DF_SIZE],
    pub ap_stack: [u8; AP_STACK_SIZE],
}

// The entry stub uses these fixed GS displacements; keep them in sync.
const _: () = assert!(core::mem::offset_of!(Cpu, user_rsp) == 0);
const _: () = assert!(core::mem::offset_of!(Cpu, kstack_top) == 8);
const _: () = assert!(core::mem::offset_of!(Cpu, syscall_frame) == 16);
const _: () = assert!(core::mem::offset_of!(Cpu, syscall_kstack_top) == 24);
const _: () = assert!(core::mem::offset_of!(Cpu, user_rsp_scratch) == 32);

const fn zero_cpu(i: usize) -> Cpu {
    Cpu {
        user_rsp: 0,
        kstack_top: 0,
        syscall_frame: 0,
        syscall_kstack_top: 0,
        user_rsp_scratch: 0,
        index: i as u32,
        lapic_id: 0,
        current: 0,
        ticks: 0,
        slice: super::timer::SLICE_N,
        idle: false,
        resched: false,
        save_slot: 0,
        ap_ready: AtomicBool::new(false),
        proc_mem: core::ptr::null_mut(),
        proc_files: core::ptr::null_mut(),
        vma: None,
        gdt: [0; 7],
        tss: Tss::EMPTY,
        ring0: [0; RING0_SIZE],
        dfstack: [0; DF_SIZE],
        ap_stack: [0; AP_STACK_SIZE],
    }
}

static mut CPUS: [Cpu; MAX_CPUS] = [zero_cpu(0), zero_cpu(1), zero_cpu(2), zero_cpu(3),
                                      zero_cpu(4), zero_cpu(5), zero_cpu(6), zero_cpu(7)];

/// Number of CPUs brought up (set by `boot`).
static mut NCPUS: usize = 1;
/// TSC ticks per 10 ms (the PIT period), calibrated in `boot`.
static mut TSC10: u64 = 0;
/// LAPIC ids in boot order (index 0 = BSP), for the trampoline lookup.
static mut LAPIC_IDS: [u32; MAX_CPUS] = [0; MAX_CPUS];

/// The Cpu struct of the CPU this code runs on (GS base).
#[inline]
pub fn this() -> &'static mut Cpu {
    let lo: u32;
    let hi: u32;
    // SAFETY: reading the GS base MSR, which `ap_main`/`setup_bsp` pointed at
    // this CPU's Cpu struct for the whole kernel life.
    unsafe {
        asm!("rdmsr", in("ecx") IA32_GS_BASE, out("eax") lo, out("edx") hi,
             options(nomem, nostack, preserves_flags));
    }
    let ptr = ((hi as u64) << 32) | lo as u64;
    unsafe { &mut *(ptr as *mut Cpu) }
}

/// Number of CPUs online.
pub fn ncpus() -> usize {
    // SAFETY: written once by `boot` before any task runs.
    unsafe { NCPUS }
}

/// The affinity mask the machine offers: one bit per online CPU.
pub fn cpu_mask() -> u64 {
    let n = ncpus().min(64);
    (1u64 << n) - 1
}

/// TSC ticks per 10 ms (the LAPIC timer period).
pub fn tsc10() -> u64 {
    // SAFETY: calibrated in `boot` before APs start.
    unsafe { TSC10 }
}

/// Read the TSC.
#[inline]
pub fn rdtsc() -> u64 {
    let lo: u32;
    let hi: u32;
    // SAFETY: rdtsc has no side effects beyond reading the counter.
    unsafe { asm!("rdtsc", out("eax") lo, out("edx") hi, options(nomem, nostack, preserves_flags)) };
    ((hi as u64) << 32) | lo as u64
}

// ---------------------------------------------------------------- LAPIC

#[inline]
fn lapic_ptr(cpu: &Cpu, off: usize) -> *mut u32 {
    (LAPIC_BASE + (cpu.lapic_id as usize) * 0x100 + off) as *mut u32
}

/// LAPIC register read.
#[inline]
pub fn lapic_read(cpu: &Cpu, off: usize) -> u32 {
    // SAFETY: MMIO register of this CPU's own LAPIC.
    unsafe { (lapic_ptr(cpu, off) as *const u32).read_volatile() }
}

/// LAPIC register write.
#[inline]
pub fn lapic_write(cpu: &Cpu, off: usize, val: u32) {
    // SAFETY: MMIO register of this CPU's own LAPIC.
    unsafe { (lapic_ptr(cpu, off) as *mut u32).write_volatile(val) }
}

/// End of interrupt on this CPU's LAPIC.
#[inline]
pub fn lapic_eoi(cpu: &Cpu) {
    lapic_write(cpu, 0xb0, 0);
}

/// ICR write helper: wait for the ICR to become idle again.
fn icr_write(val: u32) {
    // SAFETY: the ICR is a broadcast register; every write is serialized by
    // the wait loop below.
    unsafe {
        let icr = (LAPIC_BASE + 0x300) as *const u32;
        (icr as *mut u32).write_volatile(val);
        let mut i = 0;
        while icr.read_volatile() & 0x10000 != 0 && i < 1_000_000 {
            i += 1;
            core::hint::spin_loop();
        }
    }
}

/// Send a fixed, edge-triggered IPI (vector) to `lapic_id` (physical dest).
pub fn send_ipi(lapic_id: u32, vector: u8) {
    icr_write((lapic_id << 12) | vector as u32);
}

/// Kick every idle CPU whose index is in `mask` with a reschedule IPI.
pub fn kick(mask: u64) {
    // SAFETY: CPUS is stable for the kernel life; only `boot` writes ids.
    unsafe {
        for i in 0..ncpus() {
            let c = &CPUS[i];
            if mask & (1 << i) != 0 && c.idle {
                send_ipi(c.lapic_id, VEC_IPI as u8);
            }
        }
    }
}

// ---------------------------------------------------------------- trampoline

global_asm!(
    r#"
    .section .tramp, "ax"
    .code32
    .global tramp_start
tramp_start:
    cli
    /* A20 through the fast gate (port 0x92), keeping bit 0 as is. */
    in al, 0x92
    or al, 2
    and al, 0xfe
    out 0x92, al
    lgdt [tramp_gdt_ptr]
    mov eax, cr4
    or eax, 0x20              /* PAE */
    mov cr4, eax
    mov eax, [boot_pml4_val]
    mov cr3, eax
    mov ecx, 0xc0000080
    rdmsr
    or eax, 0x100              /* LME */
    wrmsr
    mov eax, cr0
    or eax, 0x80000001         /* PG | PE */
    mov cr0, eax
    .byte 0xea
    .long tramp64
    .word 0x08

    .code64
tramp64:
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov ss, ax
    /* LAPIC id register of this CPU. */
    mov edi, 0xfee00000
    mov eax, [edi + 0x20]
    /* Find our index in tramp_ids[]. */
    lea rsi, [rip + tramp_ids]
    xor ecx, ecx
1:
    cmp [rsi + rcx*4], eax
    je 2f
    inc ecx
    cmp ecx, 8
    jb 1b
9: jmp 9b                      /* unknown LAPIC id: stuck here */
2:
    lea rsi, [rip + tramp_stacks]
    mov rsp, [rsi + rcx*8]
    mov rdi, rcx
    lea rax, [rip + ap_main]
    call rax
3:  hlt
    jmp 3b

    .section .data
    .p2align 3
    .global tramp_ids
tramp_ids:  .long 0,0,0,0,0,0,0,0
    .global tramp_stacks
tramp_stacks: .quad 0,0,0,0,0,0,0,0
    .p2align 2
    .global boot_pml4_val
boot_pml4_val: .long 0          /* filled by boot() with the PML4 paddr */
    .p2align 1
tramp_gdt:
    .quad 0
    .quad 0x00af9a000000ffff   /* 0x08 code64 */
    .quad 0x00cf92000000ffff   /* 0x10 data */
tramp_gdt_end:
tramp_gdt_ptr:
    .word tramp_gdt_end - tramp_gdt - 1
    .long tramp_gdt
    "#,
);

/// The boot CPU's Cpu slot (GS base is set to it by `setup_bsp`).
#[allow(dead_code)]
fn self_cpu() -> &'static mut Cpu {
    // SAFETY: GS base points at CPUS[0] after setup_bsp.
    unsafe { &mut *(gs_base() as *mut Cpu) }
}

fn gs_base() -> u64 {
    let lo: u32;
    let hi: u32;
    // SAFETY: rdmsr.
    unsafe {
        asm!("rdmsr", in("ecx") IA32_GS_BASE, out("eax") lo, out("edx") hi,
             options(nomem, nostack, preserves_flags));
    }
    ((hi as u64) << 32) | lo as u64
}

fn wrmsr(msr: u32, val: u64) {
    // SAFETY: wrmsr of a model-specific register.
    unsafe {
        asm!("wrmsr", in("ecx") msr, in("eax") (val as u32) as u32, in("edx") (val >> 32) as u32,
             options(nomem, nostack, preserves_flags));
    }
}

// ---------------------------------------------------------------- AP bring-up

/// Bring up every AP and calibrate the timers. Call from `kmain` after
/// `arch::timer::init` (the PIT must be running for the TSC calibration).
/// Returns when every AP has joined the scheduler loop; the boot CPU keeps
/// running `kmain` (its ticks come from the PIT, vector 32).
pub fn prepare(start_info_paddr: u64) {
    setup_bsp();
    calibrate_tsc();
    let ids = parse_madt(start_info_paddr);
    // SAFETY: CPUS/LAPIC_IDS are statics; `boot` runs before tasks exist.
    unsafe {
        for (i, id) in ids.iter().enumerate() {
            LAPIC_IDS[i] = *id;
            CPUS[i].lapic_id = *id;
        }
        NCPUS = ids.len();
        // Trampoline lookup tables.
        core::ptr::copy_nonoverlapping(LAPIC_IDS.as_ptr(), tramp_ids.as_ptr() as *mut u32, MAX_CPUS);
        for i in 0..MAX_CPUS {
            let top = (&raw const CPUS[i].ap_stack as *const u8).add(AP_STACK_SIZE);
            (tramp_stacks.as_ptr() as *mut u64).add(i).write(top as u64);
        }
        unsafe { core::ptr::write(&raw mut boot_pml4_val, boot_pml4_paddr()) };
        // INIT-SIPI-SIPI every AP but the BSP.
        for i in 1..ids.len() {
            ap_init(CPUS[i].lapic_id);
            ap_sipi(CPUS[i].lapic_id, (TRAMP_PADDR >> 12) as u8);
        }
        // Wait for every AP to join.
        for i in 1..ids.len() {
            while !CPUS[i].ap_ready.load(Ordering::Acquire) {
                core::hint::spin_loop();
            }
        }
    }
}

extern "C" {
    /// The trampoline's LAPIC-id table (filled by `prepare`).
    static tramp_ids: [u32; MAX_CPUS];
    /// The trampoline's per-CPU stack-top table (filled by `prepare`).
    static tramp_stacks: [u64; MAX_CPUS];
    /// The PML4 physical address slot the trampoline reads.
    static mut boot_pml4_val: u32;
}

/// The boot PML4's physical address (boot.rs's `boot_pml4`).
fn boot_pml4_paddr() -> u32 {
    // SAFETY: the label is in the kernel image, identity-mapped.
    unsafe { &raw const boot_pml4 as *const u8 as u32 as u32 }
}

extern "C" {
    /// boot.rs's PML4, a link-time constant.
    static boot_pml4: u8;
}


/// GS base, per-CPU GDT/TSS and the syscall MSRs for the boot CPU.
fn setup_bsp() {
    // SAFETY: runs once, interrupts off, before any task.
    unsafe {
        let bsp = &raw mut CPUS[0];
        (*bsp).index = 0;
        (*bsp).lapic_id = bsp_lapic_id();
        gdt::load_for(&mut *bsp);
    }
    // SAFETY: CPUS is a static; its address is stable.
    unsafe { wrmsr(IA32_GS_BASE, &raw const CPUS[0] as u64) };
    super::syscall::per_cpu_init();
}

/// The boot CPU's LAPIC id (read from the LAPIC id register).
fn bsp_lapic_id() -> u32 {
    // SAFETY: MMIO read of the BSP's LAPIC id register.
    unsafe { ((LAPIC_BASE + 0x20) as *const u32).read_volatile() }
}

static TSC_MARK: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static TSC_TICKS: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
static TSC_CALIBRATED: AtomicBool = AtomicBool::new(false);

/// Calibrate TSC10: TSC ticks per 10 ms, measured over 10 PIT ticks.
fn calibrate_tsc() {
    // SAFETY: the PIT IRQ0 handler runs the `pit_tick` hook below; we spin
    // here with IF on until 10 ticks passed.
    unsafe {
        TSC_MARK.store(rdtsc(), Ordering::Relaxed);
        TSC_TICKS.store(0, Ordering::Relaxed);
        TSC_CALIBRATED.store(false, Ordering::Relaxed);
    }
    loop {
        // SAFETY: atomic loads.
        if unsafe { TSC_CALIBRATED.load(Ordering::Acquire) } {
            break;
        }
        // SAFETY: hlt with IF set wakes on the next PIT tick.
        unsafe { asm!("sti", "hlt", options(nomem, nostack)) };
    }
}

/// Called from the PIT IRQ0 handler: counts ticks and finishes calibration.
pub fn pit_tick() {
    // SAFETY: only the PIT handler calls this.
    unsafe {
        let n = TSC_TICKS.load(Ordering::Relaxed) + 1;
        TSC_TICKS.store(n, Ordering::Relaxed);
        if n >= 10 && !TSC_CALIBRATED.load(Ordering::Relaxed) {
            let now = rdtsc();
            TSC10 = (now - TSC_MARK.load(Ordering::Relaxed)) / 10;
            TSC_CALIBRATED.store(true, Ordering::Relaxed);
        }
    }
}

/// INIT this LAPIC (level-triggered, then deasserted), then a >10 ms delay.
fn ap_init(lapic_id: u32) {
    // SAFETY: ICR writes; the destination is the physical LAPIC id.
    let dest = lapic_id << 12;
    icr_write(dest | 0x54000); // INIT, level, physical
    icr_write(dest | 0x50000); // INIT deassert (same mode, level cleared)
    let t0 = rdtsc();
    while rdtsc() - t0 < tsc10() {
        core::hint::spin_loop();
    }
}

/// SIPI this LAPIC to page frame `vec`.
fn ap_sipi(lapic_id: u32, vec: u8) {
    icr_write((lapic_id << 12) | 0x70000 | vec as u32);
}

/// Parse the ACPI MADT pointed at by `hvm_start_info.rsdp_paddr`; returns
/// the enabled LAPIC ids in boot order (BSP first).
fn parse_madt(start_info_paddr: u64) -> Vec<u32> {
    // SAFETY: start_info and the ACPI tables are physical, identity-mapped.
    unsafe {
        let si = &*(start_info_paddr as *const crate::boot::StartInfo);
        if si.rsdp_paddr == 0 {
            return Vec::from([bsp_lapic_id()]);
        }
        let rsdp = &*(si.rsdp_paddr as *const crate::boot::Rsdp);
        if &rsdp.signature[0..6] != b"RSD PTR" {
            return Vec::from([bsp_lapic_id()]);
        }
        let rsdt = &*(rsdp.rsdt_addr as *const crate::boot::Rsdt);
        let n = (rsdt.length / 4) as usize;
        // The 32-bit table pointers follow the 36-byte SDT header.
        let entries =
            core::slice::from_raw_parts((rsdt as *const crate::boot::Rsdt as *const u8).add(36) as *const u32, n);
        let mut madt: *const u8 = core::ptr::null();
        for &e in entries {
            let t = &*(e as *const crate::boot::AcpiSdt);
            if &t.signature[0..4] == b"APIC" {
                madt = e as *const u8;
                break;
            }
        }
        if madt.is_null() {
            return Vec::from([bsp_lapic_id()]);
        }
        let m = &*(madt as *const crate::boot::AcpiSdt);
        let mut off = 44usize; // MADT header is 44 bytes.
        let mut ids = Vec::new();
        while off + 8 <= m.length as usize {
            let ty = *madt.add(off);
            let len = *madt.add(off + 1) as usize;
            if len < 2 {
                break;
            }
            if ty == 0 && len >= 12 {
                // Local APIC: flags(u32) at +4, lapic_id(u32) at +8.
                let flags = u32::from_le_bytes([
                    *madt.add(off + 4), *madt.add(off + 5), *madt.add(off + 6), *madt.add(off + 7),
                ]);
                let id = *madt.add(off + 8) as u32;
                if flags & 1 != 0 {
                    ids.push(id);
                }
            }
            off += len;
        }
        if ids.is_empty() {
            ids.push(bsp_lapic_id());
        }
        ids
    }
}

// ---------------------------------------------------------------- AP entry

/// The trampoline's Rust entry: `index` is the position in `tramp_ids`.
#[no_mangle]
extern "C" fn ap_main(index: usize) {
    // SAFETY: CPUS[index] is ours alone until we set ap_ready.
    let cpu = unsafe { &mut CPUS[index] };
    cpu.index = index as u32;
    // GS base <- this Cpu, then the per-CPU GDT/TSS and syscall MSRs.
    wrmsr(IA32_GS_BASE, cpu as *mut Cpu as u64);
    gdt::load_for(cpu);
    super::syscall::per_cpu_init();
    // LAPIC: spurious vector (enable), TPR 0, timer in TSC-deadline mode.
    lapic_write(cpu, 0xf0, 0x100 | SPURIOUS_VEC as u32);
    lapic_write(cpu, 0x80, 0);
    lapic_write(cpu, 0x320, (1 << 16) | VEC_TIMER as u32);
    cpu.ap_ready.store(true, Ordering::Release);
    start_timer(cpu);
    cpu_loop();
}

/// Arm this CPU's TSC-deadline timer.
fn start_timer(cpu: &mut Cpu) {
    let delta = tsc10();
    wrmsr(IA32_TSC_DEADLINE, rdtsc() + if delta == 0 { 1_000_000 } else { delta });
}

/// Re-arm after a timer interrupt.
pub fn rearm() {
    let delta = tsc10();
    wrmsr(IA32_TSC_DEADLINE, rdtsc() + if delta == 0 { 1_000_000 } else { delta });
}

/// The per-CPU scheduler loop: run the next task, or hlt until an interrupt.
pub fn cpu_loop() -> ! {
    loop {
        let idx = this().index as usize;
        if crate::task::pick_and_switch(idx) {
            // SAFETY: interrupts on for the next task's timer.
            unsafe { asm!("sti", options(nomem, nostack)) };
            continue;
        }
        this().idle = true;
        // SAFETY: hlt with IF set wakes on the next timer tick or IPI.
        unsafe { asm!("sti", "hlt", options(nomem, nostack)) };
        this().idle = false;
    }
}

/// The LAPIC timer handler (vector 128): re-arm, EOI, tick the scheduler.
pub fn timer_irq() {
    let cpu = this();
    rearm();
    lapic_eoi(cpu);
    crate::task::timer_tick(cpu.index as usize);
}

/// The reschedule IPI handler (vector 129): EOI and, if this CPU is idle,
/// pick a task right away; otherwise flag the running context.
pub fn ipi_irq() {
    let cpu = this();
    lapic_eoi(cpu);
    // An idle CPU's hlt loop retries the pick by itself once the IPI returns;
    // a busy CPU sees the flag at its next scheduling point.
    cpu.idle = false;
    cpu.resched = true;
}