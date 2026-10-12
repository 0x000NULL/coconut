//! The TIA (Television Interface Adaptor), from the Stella Programmer's Guide, Andrew Towers' TIA
//! Hardware Notes, and the hardware behaviour documented in missingno-vcs-tests' test headers
//! (docs/CLEAN-ROOM.md).
//!
//! Time is counted in colour clocks: 228 a line (68 of horizontal blank, then 160 pixels), three
//! for every CPU cycle. The CPU draws only by writing registers while the beam moves, so the TIA
//! runs one colour clock at a time. A CPU access reaches the TIA at the end of its cycle (the bus
//! runs the cycle's three clocks first), so a write "at write cycle k" lands at clock 3k.
//!
//! The picture has no fixed height: a frame starts when the program turns VSYNC on, and the lines
//! until the next VSYNC are the frame (bounded by [`MAX_LINES`]).
//!
//! # Movable objects
//!
//! Players, missiles and the ball each have a position counter (160 states) stepped by the
//! object's motion clock: every colour clock outside horizontal blank, plus HMOVE's motion pulses.
//! The counter's decodes (the wrap to 0, and for copies 16/32/64) start a draw, which reaches the
//! screen [`START_DELAY`] motion clocks later (2 for missiles and the ball, 3 for players, 4 for a
//! stretched player), then the serialiser shifts the object out one motion clock a pixel.
//!
//! A reset strobe (RESxx) plants the counter at 0 on the object's first motion clock at or after
//! two clocks past the write. The plant fires the start decode too, except while the write's
//! strobe (the two clocks after the write clock) still covers it (players and missiles; the ball's reset always draws). So a
//! visible reset draws from the next line, 4 (5 for players) clocks right of the write; a reset in
//! horizontal blank waits for the first motion clock and draws on the same line, 2 (3) clocks after
//! the blank ends; and a draw already in its start delay restarts from the plant.
//!
//! # HMOVE
//!
//! The strobe sets every object's motion latch, loads a ripple counter with 15 and sets the comb
//! latch (horizontal blank ends at 76 instead of 68 when the latch is set by clock 64; the latch
//! clears at clock 225). Motion steps fall on a grid fixed to the line (clocks 1, 5, ... 225),
//! starting at the first slot at least 7 clocks after the write. At each step an object whose
//! latch is still set is cleared if the ripple counter equals its HM nibble with the low three bits
//! inverted, otherwise it takes a motion pulse; then the counter counts down. After it reaches 0 it
//! rests at 15, and a latch that never matched (an HMxx rewrite mid-run) keeps taking a pulse at
//! every slot: the Cosmic Ark drift. In horizontal blank a pulse is a real motion clock; in the
//! visible span it merges with the object's own clock (no net move; the serialiser distortions of
//! a merged pulse are M7).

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
pub const NUSIZ0: u16 = 0x04;
pub const NUSIZ1: u16 = 0x05;
pub const COLUP0: u16 = 0x06;
pub const COLUP1: u16 = 0x07;
pub const COLUPF: u16 = 0x08;
pub const COLUBK: u16 = 0x09;
pub const CTRLPF: u16 = 0x0A;
pub const REFP0: u16 = 0x0B;
pub const REFP1: u16 = 0x0C;
pub const PF0: u16 = 0x0D;
pub const PF1: u16 = 0x0E;
pub const PF2: u16 = 0x0F;
pub const RESP0: u16 = 0x10;
pub const RESP1: u16 = 0x11;
pub const RESM0: u16 = 0x12;
pub const RESM1: u16 = 0x13;
pub const RESBL: u16 = 0x14;
pub const GRP0: u16 = 0x1B;
pub const GRP1: u16 = 0x1C;
pub const ENAM0: u16 = 0x1D;
pub const ENAM1: u16 = 0x1E;
pub const ENABL: u16 = 0x1F;
pub const HMP0: u16 = 0x20;
pub const HMBL: u16 = 0x24;
pub const VDELP0: u16 = 0x25;
pub const VDELP1: u16 = 0x26;
pub const VDELBL: u16 = 0x27;
pub const RESMP0: u16 = 0x28;
pub const RESMP1: u16 = 0x29;
pub const HMOVE: u16 = 0x2A;
pub const HMCLR: u16 = 0x2B;
pub const CXCLR: u16 = 0x2C;

/// Object indices: players, missiles, ball (the HMxx register order).
const P0: usize = 0;
const P1: usize = 1;
const M0: usize = 2;
const M1: usize = 3;
const BL: usize = 4;

/// Motion clocks from a start decode to the first pixel.
pub const START_DELAY: [u8; 3] = [2, 3, 4]; // missile/ball, player, stretched player

/// The HMOVE step grid: clocks with `hpos % 4 == STEP_PHASE`.
const STEP_PHASE: u32 = 1;
/// The comb latch clears at this clock (an HMOVE landing here or later combs the next line).
const COMB_CLEAR: u32 = 225;
/// The clock at which the end of horizontal blank samples the comb latch.
const COMB_DECIDE: u32 = 64;

/// Collision latch bits (CXM0P..CXPPMM, D7 then D6 of each register, in order).
const CX_M0P1: u16 = 1 << 0;
const CX_M0P0: u16 = 1 << 1;
const CX_M1P0: u16 = 1 << 2;
const CX_M1P1: u16 = 1 << 3;
const CX_P0PF: u16 = 1 << 4;
const CX_P0BL: u16 = 1 << 5;
const CX_P1PF: u16 = 1 << 6;
const CX_P1BL: u16 = 1 << 7;
const CX_M0PF: u16 = 1 << 8;
const CX_M0BL: u16 = 1 << 9;
const CX_M1PF: u16 = 1 << 10;
const CX_M1BL: u16 = 1 << 11;
const CX_BLPF: u16 = 1 << 12;
const CX_P0P1: u16 = 1 << 14;
const CX_M0M1: u16 = 1 << 15;

/// Pixel-source bits for the collision and priority tables.
const S_P0: usize = 1;
const S_M0: usize = 2;
const S_P1: usize = 4;
const S_M1: usize = 8;
const S_BL: usize = 16;
const S_PF: usize = 32;

/// The collision latches set by each combination of lit sources (64 entries).
const fn collision_table() -> [u16; 64] {
    let mut t = [0u16; 64];
    let mut i = 0;
    while i < 64 {
        let mut v = 0;
        if (i & S_M0 != 0) && (i & S_P1 != 0) {
            v |= CX_M0P1;
        }
        if (i & S_M0 != 0) && (i & S_P0 != 0) {
            v |= CX_M0P0;
        }
        if (i & S_M1 != 0) && (i & S_P0 != 0) {
            v |= CX_M1P0;
        }
        if (i & S_M1 != 0) && (i & S_P1 != 0) {
            v |= CX_M1P1;
        }
        if (i & S_P0 != 0) && (i & S_PF != 0) {
            v |= CX_P0PF;
        }
        if (i & S_P0 != 0) && (i & S_BL != 0) {
            v |= CX_P0BL;
        }
        if (i & S_P1 != 0) && (i & S_PF != 0) {
            v |= CX_P1PF;
        }
        if (i & S_P1 != 0) && (i & S_BL != 0) {
            v |= CX_P1BL;
        }
        if (i & S_M0 != 0) && (i & S_PF != 0) {
            v |= CX_M0PF;
        }
        if (i & S_M0 != 0) && (i & S_BL != 0) {
            v |= CX_M0BL;
        }
        if (i & S_M1 != 0) && (i & S_PF != 0) {
            v |= CX_M1PF;
        }
        if (i & S_M1 != 0) && (i & S_BL != 0) {
            v |= CX_M1BL;
        }
        if (i & S_BL != 0) && (i & S_PF != 0) {
            v |= CX_BLPF;
        }
        if (i & S_P0 != 0) && (i & S_P1 != 0) {
            v |= CX_P0P1;
        }
        if (i & S_M0 != 0) && (i & S_M1 != 0) {
            v |= CX_M0M1;
        }
        t[i] = v;
        i += 1;
    }
    t
}

static COLLISIONS: [u16; 64] = collision_table();

/// One movable object's position counter, start pipeline and serialiser.
#[derive(Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
struct Object {
    /// Position counter, 0-159.
    counter: u8,
    /// Motion clocks left until a started draw reaches the screen (0 = none pending).
    pipe: u8,
    /// Serialiser position: pixels drawn so far (`IDLE` when not drawing).
    scan: u8,
    /// A reset waiting for its plant: the plant happens on the first motion clock at or after
    /// `plant_at` (absolute clock), and start decodes are suppressed while the strobe covers them
    /// (the two clocks before `strobe_end`).
    plant_at: u64,
    strobe_end: u64,
    planting: bool,
    /// Motion clocks until a stretched player's pattern scan swallows a step (0 = none): set by a
    /// taken merged advance, it eats the scan's natural step two clocks after the pulse.
    swallow: u8,
}

const IDLE: u8 = 0xFF;

impl Object {
    fn new() -> Self {
        Object { counter: 0, pipe: 0, scan: IDLE, plant_at: 0, strobe_end: 0, planting: false, swallow: 0 }
    }
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Tia {
    /// Colour clock within the line, 0-227 (0 = the start of horizontal blank).
    pub hpos: u32,
    /// Line within the current frame (0 = the line VSYNC was turned on).
    pub line: u32,
    /// Colour clocks since power-on.
    pub clock: u64,
    /// The last value written to each write register.
    #[cfg_attr(feature = "savestate", serde(with = "crate::serde_arr"))]
    regs: [u8; 64],
    /// RDY is held low until the start of the next line (a WSYNC write).
    pub wsync: bool,
    /// Horizontal blank is on (the line start to clock 68, or 76 after an HMOVE).
    hblank: bool,
    /// The HMOVE comb latch, and whether this line's blank was extended by it (sampled at 64).
    comb: bool,
    combing: bool,
    /// HMOVE: the ripple counter, whether it is counting, the first clock it may step at, and
    /// each object's motion latch.
    ripple: u8,
    ripple_running: bool,
    ripple_from: u64,
    motion: [bool; 5],
    /// The HMxx nibbles as sampled three clocks before each step slot: each step compares
    /// against these.
    hm_latched: [u8; 5],
    objects: [Object; 5],
    /// Player graphics: new and old (VDELPx) latches; the ball's enable, new and old.
    grp_new: [u8; 2],
    grp_old: [u8; 2],
    enabl_new: bool,
    enabl_old: bool,
    /// The playfield bit of the current 4-clock cell.
    pf_cell: bool,
    /// Collision latches (`CX_*` bits).
    collisions: u16,
    /// The frame being drawn and the last finished one: palette indices, `WIDTH` a line. A save
    /// state keeps the finished one (a loaded state shows its own picture) but not the one being
    /// drawn: states are taken between frames, where it holds the frame before last and is about
    /// to be drawn over line by line (and in a state it would double the size and every rewind
    /// delta, the buffers swapping each frame).
    #[cfg_attr(feature = "savestate", serde(skip, default = "blank_frame"))]
    back: Vec<u8>,
    front: Vec<u8>,
    /// Lines in `front`.
    pub front_lines: u32,
    /// Set when a frame has finished (cleared by the caller).
    pub frame_done: bool,
    /// Frames finished since power-on.
    pub frames: u64,
    /// The two sound channels (AUDC/AUDF/AUDV), clocked twice a line.
    pub audio: crate::audio::Audio,
    /// Input ports: INPT0-3 (paddle pots, D7 = capacitor charged), INPT4-5 (fire buttons, D7 = 0
    /// when pressed), and the latched fire levels for VBLANK D6.
    pub inpt: [u8; 6],
    pub fire: [bool; 2],
    latched: [bool; 2],
    /// The paddle pots: lines from the end of a dump until INPTx D7 reads 1 (`NO_POT`: nothing
    /// attached, never charges), and the lines charged so far.
    pub pot: [u16; 4],
    charged: [u16; 4],
}

/// A pot that never charges: no paddle attached.
pub const NO_POT: u16 = u16::MAX;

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
            clock: 0,
            regs: [0; 64],
            wsync: false,
            hblank: true,
            comb: false,
            combing: false,
            ripple: 15,
            ripple_running: false,
            ripple_from: 0,
            motion: [false; 5],
            hm_latched: [0; 5],
            objects: [Object::new(); 5],
            grp_new: [0; 2],
            grp_old: [0; 2],
            enabl_new: false,
            enabl_old: false,
            pf_cell: false,
            collisions: 0,
            back: blank_frame(),
            front: blank_frame(),
            front_lines: 0,
            frame_done: false,
            frames: 0,
            audio: crate::audio::Audio::default(),
            inpt: [0x80; 6],
            fire: [false; 2],
            latched: [false; 2],
            pot: [NO_POT; 4],
            charged: [0; 4],
        }
    }

    /// The register value last written (debugger, tests).
    pub fn reg(&self, r: u16) -> u8 {
        self.regs[(r & 0x3F) as usize]
    }

    /// The movable objects' counters and serialisers, for debugging (P0 P1 M0 M1 BL).
    pub fn debug_objects(&self) -> String {
        let names = ["P0", "P1", "M0", "M1", "BL"];
        let parts: Vec<String> = self
            .objects
            .iter()
            .zip(names)
            .map(|(o, n)| {
                format!("{n} c{} p{} s{} m{}", o.counter, o.pipe, o.scan, self.motion[names.iter().position(|x| *x == n).unwrap()] as u8)
            })
            .collect();
        format!("h{} {} hb{} comb{} ripple{}", self.hpos, parts.join(" | "), self.hblank as u8, self.comb as u8, self.ripple)
    }

    /// This line's horizontal blank is extended to clock 76 by an HMOVE (the comb).
    pub fn hmove_blank(&self) -> bool {
        self.combing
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
            self.step_clock();
        }
    }

    /// The CPU cycle whose end writes `addr`. RSYNC turns horizontal blank on during the cycle's
    /// last colour clock (the objects take one clock fewer), and restarts the counter at the
    /// cycle's end like any latched write, so the CPU's cycles stay aligned with the lines
    /// (missingno-vcs-tests tia-timing/rsync, and every ROM whose CLEAN_START strobes RSYNC).
    #[inline]
    pub fn tick_writing(&mut self, addr: u16) {
        if addr & 0x3F == RSYNC {
            self.step_clock();
            self.step_clock();
            self.hblank = true;
            self.step_clock();
            self.rsync();
        } else {
            self.tick();
        }
    }

    /// Restarts the horizontal counter: a new line begins (the playfield moves; the objects, on
    /// their own counters, do not).
    fn rsync(&mut self) {
        self.hpos = 0;
        self.hblank = true;
        self.line += 1;
        self.pot_line();
    }

    /// A line of charging for the paddle capacitors not held by the dump: INPTx D7 rises once
    /// a capacitor has charged for its pot's lines.
    #[inline]
    fn pot_line(&mut self) {
        if self.regs[VBLANK as usize] & 0x80 != 0 {
            return;
        }
        for i in 0..4 {
            if self.inpt[i] == 0 && self.pot[i] != NO_POT {
                self.charged[i] += 1;
                if self.charged[i] >= self.pot[i] {
                    self.inpt[i] = 0x80;
                }
            }
        }
    }

    /// NUSIZ for object `o` (players and missiles share their player's register).
    #[inline]
    fn nusiz(&self, o: usize) -> u8 {
        self.regs[(NUSIZ0 as usize) + (o & 1)]
    }

    /// The player stretch (1, 2 or 4) from NUSIZ.
    #[inline]
    fn stretch(nusiz: u8) -> u8 {
        match nusiz & 7 {
            5 => 2,
            7 => 4,
            _ => 1,
        }
    }

    /// Start delay for object `o`.
    #[inline]
    fn start_delay(&self, o: usize) -> u8 {
        match o {
            P0 | P1 => {
                if Self::stretch(self.nusiz(o)) > 1 {
                    START_DELAY[2]
                } else {
                    START_DELAY[1]
                }
            }
            _ => START_DELAY[0],
        }
    }

    /// The copy decode at counter value `c` for object `o` (the wrap to 0 is the main copy).
    #[inline]
    fn copy_decode(&self, o: usize, c: u8) -> bool {
        if c == 0 {
            return true;
        }
        if o == BL {
            return false;
        }
        matches!((self.nusiz(o) & 7, c), (1, 16) | (3, 16) | (3, 32) | (2, 32) | (6, 32) | (6, 64) | (4, 64))
    }

    /// The width a missile or the ball draws, and a player's total width.
    #[inline]
    fn draw_len(&self, o: usize) -> u8 {
        match o {
            P0 | P1 => 8 * Self::stretch(self.nusiz(o)),
            M0 | M1 => 1 << ((self.nusiz(o) >> 4) & 3),
            _ => 1 << ((self.regs[CTRLPF as usize] >> 4) & 3),
        }
    }

    /// One motion clock for object `o`: serialiser, start pipeline, counter and decodes, and a
    /// pending reset's plant.
    #[inline(always)]
    fn motion_clock(&mut self, o: usize) {
        let len = self.draw_len(o);
        let delay = self.start_delay(o);
        let clock = self.clock;
        let mut ob = self.objects[o];
        let mut swallowed = false;
        if ob.swallow != 0 {
            ob.swallow -= 1;
            swallowed = ob.swallow == 0;
        }
        if ob.scan != IDLE && !swallowed {
            ob.scan += 1;
            if ob.scan >= len {
                ob.scan = IDLE;
            }
        }
        if ob.pipe > 0 {
            ob.pipe -= 1;
            if ob.pipe == 0 {
                ob.scan = 0;
                // RESBL erases a ball pixel that is committed but not yet drawn, from the clock
                // before its plant (that clock's own pixel included).
                if o == BL && ob.planting && clock + 1 >= ob.plant_at {
                    ob.scan = IDLE;
                }
            }
        }
        if ob.planting && clock >= ob.plant_at {
            ob.planting = false;
            ob.counter = 0;
            // The plant fires the main copy's start decode unless the reset strobe still covers
            // it (the ball's reset always starts a draw). A draw already in its start delay rides
            // through and restarts from the plant.
            if o == BL || clock >= ob.strobe_end || ob.pipe > 0 {
                ob.pipe = delay;
            }
        } else {
            ob.counter = if ob.counter == 159 { 0 } else { ob.counter + 1 };
            let suppressed = ob.planting && clock + 2 >= ob.strobe_end && clock < ob.strobe_end;
            if !suppressed && self.copy_decode(o, ob.counter) {
                ob.pipe = delay;
            }
        }
        self.objects[o] = ob;
    }

    /// Whether player `o`'s pattern scan takes the second advance of a merged pulse that met its
    /// clock at counter phase `phase` (the counter mod 4 before the clock), by the scan's state
    /// after the clock (missingno-vcs-tests merge-delivery*, COMPAT "TIA model"). Single width:
    /// - still in the start decode: taken, unless it would finish the decode and so skip the
    ///   first pattern bit (the first bit is never skipped);
    /// - on the first pattern bit: taken at any phase;
    /// - counting: taken only at phase 1, the phase the scan's own stepping derives from.
    ///
    /// Double width (a pattern bit spans two clocks), on a bit's first clock:
    /// - in the start decode, after the clock it fired: taken (the first bit then draws a clock
    ///   early and a clock wider);
    /// - the 2nd and 3rd... within the first three bits the scan decides: the 2nd bit takes it,
    ///   the 1st and 3rd refuse it, at any phase;
    /// - from the 4th bit on the step grid decides: taken only at phase 3.
    ///
    /// Quadruple width: taken in the start decode only (no test pins more).
    fn merged_advance(&self, o: usize, phase: u8) -> bool {
        let ob = &self.objects[o];
        let stretch = Self::stretch(self.nusiz(o));
        if ob.pipe > 0 {
            // A decode that fired on this very clock is not yet the scan's.
            return ob.pipe < self.start_delay(o) && (stretch > 1 || ob.pipe >= 2);
        }
        if ob.scan == IDLE {
            return false;
        }
        match stretch {
            1 => ob.scan == 0 || phase == 1,
            2 => {
                let bit = ob.scan / 2;
                ob.scan.is_multiple_of(2) && if bit < 3 { bit == 1 } else { phase == 3 }
            }
            _ => false,
        }
    }

    /// A merged pulse meeting missile `o` while its dot is in its start delay
    /// (missingno-vcs-tests stuck-drift: the residue of the dot's column within the 4-clock
    /// cell): with two delay clocks left the dot widens by a clock (residue 3); with one left it
    /// is swallowed and draws nothing (residue 2); otherwise it is drawn as usual (0 and 1).
    fn merged_missile(&mut self, o: usize) {
        let ob = &mut self.objects[o];
        match ob.pipe {
            2 => ob.swallow = 3,
            1 => ob.pipe = 0,
            _ => {}
        }
    }

    /// One extra step of player `o`'s pattern scan (or its start decode; a stretched player then
    /// swallows its scan's next step).
    fn advance_scan(&mut self, o: usize) {
        let len = self.draw_len(o);
        let stretched = Self::stretch(self.nusiz(o)) > 1;
        let ob = &mut self.objects[o];
        if stretched {
            ob.swallow = 2;
        }
        if ob.pipe > 0 {
            ob.pipe -= 1;
            if ob.pipe == 0 {
                ob.scan = 0;
            }
        } else if ob.scan != IDLE {
            ob.scan += 1;
            if ob.scan >= len {
                ob.scan = IDLE;
            }
        }
    }

    /// Whether object `o` lights its pixel now.
    #[inline]
    fn lit(&self, o: usize) -> bool {
        let ob = &self.objects[o];
        if ob.scan == IDLE {
            return false;
        }
        match o {
            P0 | P1 => {
                let p = o;
                let vdel = self.regs[VDELP0 as usize + p] & 1 != 0;
                let g = if vdel { self.grp_old[p] } else { self.grp_new[p] };
                let bit = ob.scan / Self::stretch(self.nusiz(o));
                let bit = if self.regs[REFP0 as usize + p] & 0x08 != 0 { bit } else { 7 - bit };
                g >> bit & 1 != 0
            }
            M0 | M1 => {
                let m = o - M0;
                self.regs[ENAM0 as usize + m] & 0x02 != 0 && self.regs[RESMP0 as usize + m] & 0x02 == 0
            }
            _ => {
                if self.regs[VDELBL as usize] & 1 != 0 {
                    self.enabl_old
                } else {
                    self.enabl_new
                }
            }
        }
    }

    /// The playfield bit at visible pixel `x`.
    #[inline]
    fn playfield(&self, x: u32) -> bool {
        let cell = (x / 4) as usize;
        let mut c = cell % 20;
        if cell >= 20 && self.regs[CTRLPF as usize] & 0x01 != 0 {
            c = 19 - c;
        }
        match c {
            0..=3 => self.regs[PF0 as usize] >> (4 + c) & 1 != 0,
            4..=11 => self.regs[PF1 as usize] >> (11 - c) & 1 != 0,
            _ => self.regs[PF2 as usize] >> (c - 12) & 1 != 0,
        }
    }

    /// One HMOVE step slot: compare, pulse, count. Each comparison reads the motion value sampled
    /// three clocks before the slot, not the live register (missingno-vcs-tests hmove-stuck-latch,
    /// hmove-rewrite-race, hmove-stuck-release), so a rewrite landing just before a slot can dodge
    /// the clear step and jam the latch.
    #[inline]
    fn hmove_step(&mut self) -> [bool; 5] {
        let mut pulse = [false; 5];
        for (o, p) in pulse.iter_mut().enumerate() {
            if self.motion[o] {
                let target = self.hm_latched[o] ^ 7;
                if self.ripple == target {
                    self.motion[o] = false;
                } else {
                    *p = true;
                }
            }
        }
        if self.ripple_running {
            if self.ripple == 0 {
                self.ripple = 15;
                self.ripple_running = false;
                // At rest the counter reads 15: the step that found it at 0 delivered nothing.
                pulse = [false; 5];
            } else {
                self.ripple -= 1;
            }
        }
        pulse
    }

    /// The object clocks of a clock carrying HMOVE pulses. A pulse in HBLANK is a real motion
    /// clock; one in the visible span merges with the object's own clock: the counter moves once,
    /// and a player's pattern scan may take the merged pulse's second advance (`merged_advance`,
    /// returned here and applied after this clock's pixel), or a missile's dot widen or vanish.
    #[cold]
    #[inline(never)]
    fn pulsed_clocks(&mut self, pulse: [bool; 5]) -> [bool; 2] {
        let mut second = [false; 2];
        for (o, &p) in pulse.iter().enumerate() {
            if !self.hblank || p {
                let phase = self.objects[o].counter % 4;
                self.motion_clock(o);
                if p && !self.hblank && o <= P1 {
                    second[o] = self.merged_advance(o, phase);
                }
                if p && !self.hblank && (o == M0 || o == M1) {
                    self.merged_missile(o);
                }
            }
        }
        second
    }

    /// The second advances taken by the players' pattern scans this clock.
    #[cold]
    #[inline(never)]
    fn second_advances(&mut self, second: [bool; 2]) {
        for (o, &take) in second.iter().enumerate() {
            if take {
                self.advance_scan(o);
            }
        }
    }

    #[inline]
    fn step_clock(&mut self) {
        let h = self.hpos;
        // The end of horizontal blank is decoded at clock 64: an HMOVE latched by then extends
        // the blank to 76 (the comb); one written later (clock 66) does not.
        if h == COMB_DECIDE {
            self.combing = self.comb;
        }
        if h == HBLANK_CLOCKS && !self.combing {
            self.hblank = false;
        }
        if h == HBLANK_CLOCKS + 8 {
            self.hblank = false;
        }
        if h == COMB_CLEAR {
            self.comb = false;
        }
        // HMOVE motion pulses on the line's step grid.
        if h % 4 == (STEP_PHASE + 1) % 4 {
            for o in 0..5 {
                self.hm_latched[o] = self.regs[HMP0 as usize + o] >> 4;
            }
        }
        let pulse = if h % 4 == STEP_PHASE && self.clock >= self.ripple_from && (self.ripple_running || self.motion.iter().any(|&m| m)) {
            self.hmove_step()
        } else {
            [false; 5]
        };
        // Most clocks carry no pulse: every object just takes its own clock outside HBLANK. A
        // clock with a pulse (HMOVE lines only) takes the slow path, kept out of line so the
        // common clock stays small (M8 speed).
        let second = if pulse == [false; 5] {
            if !self.hblank {
                for o in 0..5 {
                    self.motion_clock(o);
                }
            }
            [false; 2]
        } else {
            self.pulsed_clocks(pulse)
        };
        // RESMPx: while set, the missile is kept at its player's position (planted when the
        // player's serialiser starts its third pattern bit).
        for p in 0..2 {
            if self.regs[RESMP0 as usize + p] & 0x02 != 0 {
                let ob = self.objects[p];
                if ob.scan != IDLE && ob.scan == 2 * Self::stretch(self.nusiz(p)) {
                    self.objects[M0 + p].counter = 0;
                    self.objects[M0 + p].pipe = 0;
                }
            }
        }
        // Pixel sources, collisions and the output.
        let vblank = self.regs[VBLANK as usize] & 0x02 != 0;
        let visible = h >= HBLANK_CLOCKS;
        let x = h.wrapping_sub(HBLANK_CLOCKS);
        let mut src = 0;
        if self.lit(P0) {
            src |= S_P0;
        }
        if self.lit(M0) {
            src |= S_M0;
        }
        if self.lit(P1) {
            src |= S_P1;
        }
        if self.lit(M1) {
            src |= S_M1;
        }
        if self.lit(BL) {
            src |= S_BL;
        }
        // The playfield is serialised a cell (4 clocks) at a time: the register bit is read at
        // the cell's first clock and held for the cell (missingno-vcs-tests midline-pf). Which
        // clock of the cell samples it is an M7 calibration.
        if visible && x.is_multiple_of(4) {
            self.pf_cell = self.playfield(x);
        }
        if visible && self.pf_cell {
            src |= S_PF;
        }
        if !vblank {
            self.collisions |= COLLISIONS[src];
        }
        if visible {
            let line = self.line as usize;
            if line < MAX_LINES {
                let c = if self.hblank || vblank { 0 } else { self.colour(src, x) };
                self.back[line * WIDTH + x as usize] = c;
            }
        }
        if second != [false; 2] {
            self.second_advances(second);
        }
        if h.is_multiple_of(crate::audio::AUDIO_CLOCK_EVERY) {
            self.audio.clock();
        }
        self.clock += 1;
        self.hpos += 1;
        if self.hpos == CLOCKS_PER_LINE {
            self.hpos = 0;
            self.hblank = true;
            self.wsync = false;
            self.line += 1;
            self.pot_line();
            if self.line as usize >= MAX_LINES {
                self.end_frame();
            }
        }
    }

    /// The palette index for lit sources `src` at pixel `x` (the priority ladder).
    #[inline]
    fn colour(&self, src: usize, x: u32) -> u8 {
        let ctrl = self.regs[CTRLPF as usize];
        let pf_colour = |s: &Self| {
            if ctrl & 0x02 != 0 && src & S_PF != 0 {
                s.regs[if x < 80 { COLUP0 } else { COLUP1 } as usize]
            } else {
                s.regs[COLUPF as usize]
            }
        };
        let r = if ctrl & 0x04 != 0 && src & (S_PF | S_BL) != 0 {
            pf_colour(self)
        } else if src & (S_P0 | S_M0) != 0 {
            self.regs[COLUP0 as usize]
        } else if src & (S_P1 | S_M1) != 0 {
            self.regs[COLUP1 as usize]
        } else if src & (S_PF | S_BL) != 0 {
            pf_colour(self)
        } else {
            self.regs[COLUBK as usize]
        };
        r >> 1
    }

    /// Schedules a reset strobe written at the current clock for object `o`.
    fn reset(&mut self, o: usize) {
        // The strobe's level spans the clock before the write lands: a start decode fired then
        // is suppressed too (missingno-vcs-tests merge-delivery leg 3).
        let delay = self.start_delay(o);
        let ob = &mut self.objects[o];
        if o != BL && ob.pipe == delay && ob.scan == IDLE {
            ob.pipe = 0;
        }
        ob.planting = true;
        ob.plant_at = self.clock + 2;
        ob.strobe_end = self.clock + 3;
    }

    /// A register write (A5-A0 of the address), at the current clock (the end of the CPU's
    /// write cycle).
    pub fn write(&mut self, addr: u16, v: u8) {
        let r = addr & 0x3F;
        if r > CXCLR {
            return;
        }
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
                // through the paddles' pots once released (`pot_line`); with none attached they
                // stay discharged.
                if v & 0x80 != 0 {
                    self.inpt[..4].fill(0);
                    self.charged = [0; 4];
                }
                // D6: latch the fire buttons (a press latches until D6 is cleared).
                if v & 0x40 != 0 && old & 0x40 == 0 {
                    self.latched = [false; 2];
                }
                self.update_inputs();
            }
            WSYNC => {
                // A write landing exactly on the line boundary is absorbed by the wrap.
                if self.hpos != 0 {
                    self.wsync = true;
                }
            }
            RSYNC => {} // acted during the write cycle (tick_writing)
            RESP0 => self.reset(P0),
            RESP1 => self.reset(P1),
            RESM0 => self.reset(M0),
            RESM1 => self.reset(M1),
            RESBL => self.reset(BL),
            GRP0 => {
                self.grp_new[0] = v;
                self.grp_old[1] = self.grp_new[1];
                self.enabl_old = self.enabl_new;
            }
            GRP1 => {
                self.grp_new[1] = v;
                self.grp_old[0] = self.grp_new[0];
            }
            ENABL => self.enabl_new = v & 0x02 != 0,
            HMOVE => {
                self.comb = true;
                self.ripple = 15;
                self.ripple_running = true;
                self.ripple_from = self.clock + 7;
                self.motion = [true; 5];
            }
            HMCLR => {
                for i in 0..5 {
                    self.regs[HMP0 as usize + i] = 0;
                }
            }
            CXCLR => self.collisions = 0,
            0x15..=0x1A => self.audio.write(r, v),
            _ => {}
        }
        let _ = HMBL;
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
            r @ 0x00..=0x07 => {
                let bits = (self.collisions >> (2 * r)) & 3;
                ((bits & 1) << 7 | (bits & 2) << 5) as u8
            }
            r @ 0x08..=0x0D => self.inpt[(r - 8) as usize] & 0x80,
            _ => 0,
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
    fn playfield_order_and_reflect() {
        let mut t = Tia::new();
        t.write(PF0, 0x10); // cell 0
        t.write(PF1, 0x01); // cell 11
        t.write(PF2, 0x80); // cell 19
        assert!(t.playfield(0) && !t.playfield(4));
        assert!(t.playfield(44) && t.playfield(76));
        assert!(t.playfield(80), "repeat: cell 20 = cell 0");
        t.write(CTRLPF, 0x01);
        assert!(t.playfield(159) && t.playfield(80), "mirror: cell 39 = cell 0, cell 20 = cell 19");
    }

    #[test]
    fn collision_registers_read_back_on_d7_d6() {
        let mut t = Tia::new();
        t.collisions = CX_M0P1 | CX_P0P1 | CX_M0M1 | CX_BLPF;
        assert_eq!(t.read(0x00), 0x80);
        assert_eq!(t.read(0x07), 0xC0);
        assert_eq!(t.read(0x06), 0x80);
        assert_eq!(t.read(0x01), 0x00);
    }
}
