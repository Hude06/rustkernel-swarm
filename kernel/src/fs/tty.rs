//! The console tty's settings: what `ioctl(TCGETS/TCSETS*/TIOC[GS]WINSZ)` read and write on
//! `/dev/console`.
//!
//! The defaults are what Linux gives `ttyS0` as the console: `tty_std_termios` with the
//! serial console's `B9600 | CS8 | CREAD | HUPCL | CLOCAL`, and a 0x0 window. The settings
//! belong to the device, not to a process, so they are kept here in atomics.

use core::sync::atomic::{AtomicU16, AtomicU32, AtomicU8, Ordering::Relaxed};

pub const NCCS: usize = 19;

/// `struct termios2` (x86-64): the first 36 bytes are `struct termios`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Termios2 {
    pub iflag: u32,
    pub oflag: u32,
    pub cflag: u32,
    pub lflag: u32,
    pub line: u8,
    pub cc: [u8; NCCS],
    pub ispeed: u32,
    pub ospeed: u32,
}

pub const TERMIOS_LEN: usize = 36;
pub const TERMIOS2_LEN: usize = 44;

const CBAUD: u32 = 0o010017;
const BOTHER: u32 = 0o010000;

/// Linux's INIT_C_CC.
const INIT_CC: [u8; NCCS] = [3, 0o34, 0o177, 0o25, 4, 0, 1, 0, 0o21, 0o23, 0o32, 0, 0o22, 0o17, 0o27, 0o26, 0, 0, 0];

static IFLAG: AtomicU32 = AtomicU32::new(0o2400); // ICRNL | IXON
static OFLAG: AtomicU32 = AtomicU32::new(0o5); // OPOST | ONLCR
static CFLAG: AtomicU32 = AtomicU32::new(0o15 | 0o60 | 0o200 | 0o2000 | 0o4000); // B9600|CS8|CREAD|HUPCL|CLOCAL
// ISIG | ICANON | ECHO | ECHOE | ECHOK | ECHOCTL | ECHOKE | IEXTEN
static LFLAG: AtomicU32 = AtomicU32::new(0o1 | 0o2 | 0o10 | 0o20 | 0o40 | 0o1000 | 0o4000 | 0o100000);
static LINE: AtomicU8 = AtomicU8::new(0);
static CC: [AtomicU8; NCCS] = {
    const Z: AtomicU8 = AtomicU8::new(0);
    let mut a = [Z; NCCS];
    let mut i = 0;
    while i < NCCS {
        a[i] = AtomicU8::new(INIT_CC[i]);
        i += 1;
    }
    a
};
static ISPEED: AtomicU32 = AtomicU32::new(9600);
static OSPEED: AtomicU32 = AtomicU32::new(9600);
/// rows, cols, xpixel, ypixel.
static WINSZ: [AtomicU16; 4] = [AtomicU16::new(0), AtomicU16::new(0), AtomicU16::new(0), AtomicU16::new(0)];

/// The console's current settings.
pub fn get() -> Termios2 {
    let mut cc = [0u8; NCCS];
    for (d, s) in cc.iter_mut().zip(CC.iter()) {
        *d = s.load(Relaxed);
    }
    Termios2 {
        iflag: IFLAG.load(Relaxed),
        oflag: OFLAG.load(Relaxed),
        cflag: CFLAG.load(Relaxed),
        lflag: LFLAG.load(Relaxed),
        line: LINE.load(Relaxed),
        cc,
        ispeed: ISPEED.load(Relaxed),
        ospeed: OSPEED.load(Relaxed),
    }
}

/// Install new settings. `with_speeds` is false for the old `struct termios` (TCSETS*), whose
/// speed comes from the CBAUD bits alone.
pub fn set(t: &Termios2, with_speeds: bool) {
    IFLAG.store(t.iflag, Relaxed);
    OFLAG.store(t.oflag, Relaxed);
    CFLAG.store(t.cflag, Relaxed);
    LFLAG.store(t.lflag, Relaxed);
    LINE.store(t.line, Relaxed);
    for (d, s) in CC.iter().zip(t.cc.iter()) {
        d.store(*s, Relaxed);
    }
    if with_speeds && t.cflag & CBAUD == BOTHER {
        ISPEED.store(t.ispeed, Relaxed);
        OSPEED.store(t.ospeed, Relaxed);
    } else if let Some(s) = baud(t.cflag & CBAUD) {
        ISPEED.store(s, Relaxed);
        OSPEED.store(s, Relaxed);
    }
}

/// The speed a CBAUD code stands for.
fn baud(code: u32) -> Option<u32> {
    const LOW: [u32; 16] = [0, 50, 75, 110, 134, 150, 200, 300, 600, 1200, 1800, 2400, 4800, 9600, 19200, 38400];
    const HIGH: [u32; 15] = [57600, 115200, 230400, 460800, 500000, 576000, 921600, 1000000, 1152000, 1500000,
                             2000000, 2500000, 3000000, 3500000, 4000000];
    if code & BOTHER == 0 {
        Some(LOW[code as usize & 15])
    } else {
        match code & 15 {
            0 => None, // BOTHER: the speed fields say
            n => HIGH.get(n as usize - 1).copied(),
        }
    }
}

/// The window size: rows, cols, xpixel, ypixel.
pub fn winsize() -> [u16; 4] {
    [WINSZ[0].load(Relaxed), WINSZ[1].load(Relaxed), WINSZ[2].load(Relaxed), WINSZ[3].load(Relaxed)]
}

pub fn set_winsize(w: [u16; 4]) {
    for (d, s) in WINSZ.iter().zip(w.iter()) {
        d.store(*s, Relaxed);
    }
}
