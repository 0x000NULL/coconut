//! The TIA (Television Interface Adaptor), from the Stella Programmer's Guide and Andrew Towers'
//! TIA Hardware Notes.
//!
//! Time is counted in colour clocks: 228 a line (68 of horizontal blank, then 160 pixels), three
//! for every CPU cycle. The CPU can draw only by writing registers while the beam moves, so the
//! TIA runs one colour clock at a time and a write takes effect at the clock it lands on.
//!
//! The picture has no fixed height: a frame starts when the program turns VSYNC on, and the lines
//! until the next VSYNC are the frame (bounded by [`MAX_LINES`] for programs that stop sending
//! VSYNC).
//!
//! M0 state: timing, VSYNC/VBLANK, WSYNC (RDY), RSYNC, the background and the playfield, and the
//! input ports. Players, missiles, the ball, HMOVE, collisions and sound arrive in M2/M4.

#[cfg(feature = "savestate")]
use serde::{Deserialize, Serialize};

pub const CLOCKS_PER_LINE: u32 = 228;
pub const HBLANK_CLOCKS: u32 = 68;
pub const WIDTH: usize = 160;
/// The most lines a frame may have before the TIA ends it without a VSYNC.
pub const MAX_LINES: usize = 320;

// Write registers (A5-A0).
pub const VSYNC: u16 = 0x00;
pub const VBLANK: u16 = 0x01;
pub const WSYNC: u16 = 0x02;
pub const RSYNC: u16 = 0x03;
pub const COLUP0: u16 = 0x06;
pub const COLUP1: u16 = 0x07;
pub const COLUPF: u16 = 0x08;
pub const COLUBK: u16 = 0x09;
pub const CTRLPF: u16 = 0x0A;
pub const PF0: u16 = 0x0D;
pub const PF1: u16 = 0x0E;
pub const PF2: u16 = 0x0F;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Tia {
    /// Colour clock within the line, 0-227 (0 = the start of horizontal blank).
    pub hpos: u32,
    /// Line within the current frame (0 = the line VSYNC was turned on).
    pub line: u32,
    /// The last value written to each write register.
    #[cfg_attr(feature = "savestate", serde(with = "crate::serde_arr"))]
    regs: [u8; 64],
    /// RDY is held low until the start of the next line (a WSYNC write).
    pub wsync: bool,
    /// The playfield as 20 bits, bit 0 the leftmost pixel of the left half (PF0 D4 first).
    pf: u32,
    /// The frame being drawn and the last finished one: palette indices, `WIDTH` a line.
    #[cfg_attr(feature = "savestate", serde(skip, default = "blank_frame"))]
    back: Vec<u8>,
    #[cfg_attr(feature = "savestate", serde(skip, default = "blank_frame"))]
    front: Vec<u8>,
    /// Lines in `front`.
    pub front_lines: u32,
    /// Set when a frame has finished (cleared by the caller).
    pub frame_done: bool,
    /// Frames finished since power-on.
    pub frames: u64,
    /// Input ports: INPT0-3 (paddle pots, D7 = capacitor charged), INPT4-5 (fire buttons, D7 = 0
    /// when pressed), and the latched fire levels for VBLANK D6.
    pub inpt: [u8; 6],
    pub fire: [bool; 2],
    latched: [bool; 2],
}

fn blank_frame() -> Vec<u8> {
    vec![0; WIDTH * MAX_LINES]
}

impl Default for Tia {
    fn default() -> Self {
        Self::new()
    }
}

impl Tia {
    pub fn new() -> Self {
        Tia {
            hpos: 0,
            line: 0,
            regs: [0; 64],
            wsync: false,
            pf: 0,
            back: blank_frame(),
            front: blank_frame(),
            front_lines: 0,
            frame_done: false,
            frames: 0,
            inpt: [0x80; 6],
            fire: [false; 2],
            latched: [false; 2],
        }
    }

    /// The register value last written (debugger, tests).
    pub fn reg(&self, r: u16) -> u8 {
        self.regs[(r & 0x3F) as usize]
    }

    /// VSYNC is on (D1).
    pub fn vsync(&self) -> bool {
        self.regs[VSYNC as usize] & 0x02 != 0
    }

    /// The last finished frame: palette indices (`WIDTH` a line) and its height.
    pub fn frame(&self) -> (&[u8], usize) {
        let h = self.front_lines as usize;
        (&self.front[..h * WIDTH], h)
    }

    fn end_frame(&mut self) {
        std::mem::swap(&mut self.front, &mut self.back);
        self.front_lines = self.line.min(MAX_LINES as u32);
        self.line = 0;
        self.frame_done = true;
        self.frames += 1;
    }

    /// One CPU cycle: three colour clocks.
    #[inline]
    pub fn tick(&mut self) {
        for _ in 0..3 {
            self.clock();
        }
    }

    #[inline]
    fn clock(&mut self) {
        if self.hpos >= HBLANK_CLOCKS {
            let x = (self.hpos - HBLANK_CLOCKS) as usize;
            let c = self.pixel(x);
            let line = self.line as usize;
            if line < MAX_LINES {
                self.back[line * WIDTH + x] = c;
            }
        }
        self.hpos += 1;
        if self.hpos == CLOCKS_PER_LINE {
            self.hpos = 0;
            self.wsync = false;
            self.line += 1;
            if self.line as usize >= MAX_LINES {
                self.end_frame();
            }
        }
    }

    /// The palette index at pixel `x` of the current line.
    #[inline]
    fn pixel(&self, x: usize) -> u8 {
        if self.regs[VBLANK as usize] & 0x02 != 0 {
            return 0;
        }
        let ctrl = self.regs[CTRLPF as usize];
        let half = x / 80;
        let mut bit = (x % 80) / 4;
        if half == 1 && ctrl & 0x01 != 0 {
            bit = 19 - bit;
        }
        if self.pf >> bit & 1 != 0 {
            let reg = if ctrl & 0x02 != 0 { if half == 0 { COLUP0 } else { COLUP1 } } else { COLUPF };
            self.regs[reg as usize] >> 1
        } else {
            self.regs[COLUBK as usize] >> 1
        }
    }

    fn update_pf(&mut self) {
        let pf0 = (self.regs[PF0 as usize] >> 4) as u32;
        let pf1 = self.regs[PF1 as usize].reverse_bits() as u32;
        let pf2 = self.regs[PF2 as usize] as u32;
        self.pf = pf0 | pf1 << 4 | pf2 << 12;
    }

    /// A register write (A5-A0 of the address).
    pub fn write(&mut self, addr: u16, v: u8) {
        let r = addr & 0x3F;
        let old = self.regs[r as usize];
        self.regs[r as usize] = v;
        match r {
            VSYNC => {
                if v & 0x02 != 0 && old & 0x02 == 0 {
                    self.end_frame();
                }
            }
            VBLANK => {
                // D7: dump the paddle capacitors to ground (INPT0-3 read 0). They charge again
                // through the paddles' pots once released: M5 (paddles); with none attached they
                // stay discharged.
                if v & 0x80 != 0 {
                    self.inpt[..4].fill(0);
                }
                // D6: latch the fire buttons (a press latches until D6 is cleared).
                if v & 0x40 != 0 && old & 0x40 == 0 {
                    self.latched = [false; 2];
                }
                self.update_inputs();
            }
            WSYNC => self.wsync = true,
            RSYNC => {
                // Resets the horizontal counter; the hardware gets there a few clocks later
                // (TIA Hardware Notes). Refined with the timing tests in M7.
                self.hpos = 0;
            }
            PF0 | PF1 | PF2 => self.update_pf(),
            _ => {}
        }
    }

    /// Recomputes INPT4/INPT5 from the buttons and the latch.
    pub fn update_inputs(&mut self) {
        let latch = self.regs[VBLANK as usize] & 0x40 != 0;
        for i in 0..2 {
            if latch {
                self.latched[i] |= self.fire[i];
            }
            let pressed = if latch { self.latched[i] } else { self.fire[i] };
            self.inpt[4 + i] = if pressed { 0x00 } else { 0x80 };
        }
    }

    /// The data lines a read register drives (A3-A0): D7-D6 for the collision latches, D7 alone
    /// for the input ports. The others keep the data bus's last value.
    #[inline]
    pub fn read_mask(addr: u16) -> u8 {
        if addr & 0x0F >= 0x08 { 0x80 } else { 0xC0 }
    }

    /// A register read (A3-A0): the driven bits only (see [`Tia::read_mask`]).
    pub fn read(&self, addr: u16) -> u8 {
        match addr & 0x0F {
            r @ 0x08..=0x0D => self.inpt[(r - 8) as usize] & 0x80,
            _ => 0, // collision latches: M2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vsync_starts_a_frame_and_wsync_releases_at_line_start() {
        let mut t = Tia::new();
        for _ in 0..10 {
            t.tick();
        }
        t.write(VSYNC, 0x02);
        assert!(t.frame_done);
        assert_eq!(t.line, 0);
        t.write(WSYNC, 0);
        let mut n = 0;
        while t.wsync {
            t.tick();
            n += 1;
        }
        assert_eq!((t.hpos, t.line, n), (0, 1, 76 - 10));
    }

    #[test]
    fn playfield_reflects() {
        let mut t = Tia::new();
        t.write(COLUPF, 0x0E);
        t.write(PF0, 0x10); // leftmost pixel
        t.write(CTRLPF, 0x01);
        assert_eq!(t.pixel(0), 7);
        assert_eq!(t.pixel(4), 0);
        assert_eq!(t.pixel(159), 7, "reflected: the right half ends with PF0 D4");
    }
}
