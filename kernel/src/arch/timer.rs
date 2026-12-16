//! The system timer: the 8259 PIC and the 8254 PIT.
//!
//! At boot `init` remaps the master and slave PICs so IRQ0..7 land on vectors
//! 32..39 (the slave on 40..47), masks every IRQ but IRQ0, and programs PIT
//! channel 0 in mode 3 with a divisor of 11931 — a 100 Hz square wave. Each
//! IRQ0 raises vector 32, whose handler sends the PIC an EOI and calls
//! `task::timer_tick`, which wakes sleeping tasks and, every slice, switches
//! to the next runnable task.
//!
//! All `unsafe` (port I/O) stays here.

use core::arch::asm;

/// Master/slave PIC command and data ports.
const PIC1_CMD: u16 = 0x20;
const PIC1_DATA: u16 = 0x21;
const PIC2_CMD: u16 = 0xa0;
const PIC2_DATA: u16 = 0xa1;
/// PIT channel 0 data port and mode word: channel 0, lobyte/hibyte, mode 3.
const PIT_CH0: u16 = 0x40;
const PIT_MODE3: u8 = 0x36;
/// Divisor for ~100 Hz: 1193182 / 11931 = 100.0013.
const PIT_DIV: u16 = 11931;

#[inline]
fn outb(port: u16, val: u8) {
    // SAFETY: port I/O to the fixed PC ports above.
    unsafe { asm!("out dx, al", in("dx") port, in("al") val, options(nomem, preserves_flags)) };
}

/// Remap the PICs, unmask IRQ0 and start the 100 Hz PIT.
pub fn init() {
    outb(PIC1_CMD, 0x11);
    outb(PIC2_CMD, 0x11);
    outb(PIC1_DATA, 0x20); // master: vectors 32..39
    outb(PIC2_DATA, 0x28); // slave: vectors 40..47
    outb(PIC1_DATA, 0x04); // cascade: IRQ2
    outb(PIC2_DATA, 0x02);
    outb(PIC1_DATA, 0x01); // 8086 mode
    outb(PIC2_DATA, 0x01);
    outb(PIC1_DATA, 0xfe); // mask all but IRQ0
    outb(PIC2_DATA, 0xff); // mask the slave entirely
    outb(PIT_CH0, PIT_DIV as u8);
    outb(PIT_CH0, (PIT_DIV >> 8) as u8);
}

/// Ticks per scheduling slice (100 Hz PIT: 30 ms).
pub const SLICE_N: u64 = 3;

/// End of interrupt for IRQ0.
pub fn eoi() {
    outb(PIC1_CMD, 0x20);
}
/// Mask every master/slave IRQ (used to quarantine the timer during a test).
pub fn mask_all() {
    outb(PIC1_DATA, 0xff);
    outb(PIC2_DATA, 0xff);
}

/// Unmask IRQ0 only (restore the boot policy).
pub fn unmask_irq0() {
    outb(PIC1_DATA, 0xfe);
    outb(PIC2_DATA, 0xff);
}
