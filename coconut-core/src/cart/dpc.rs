//! Activision's DPC ("Display Processor Chip", Pitfall II: Lost Caverns), from US Patent 4,644,495
//! and the missingno-vcs-tests DPC headers (docs/CLEAN-ROOM.md).
//!
//! The chip answers $1000-$107F (and its A11 mirror $1800-$187F: A11 is not decoded) beside an
//! F8-banked 8K program ROM, and holds a 2K graphics ROM stored backwards. It has no R/W line:
//! A6 alone gives the direction, so a write to a read window acts as a read and a read of a
//! write window latches the bus residue.
//!
//! | Address | Read (A6 = 0) | | Address | Write (A6 = 1) |
//! |---|---|---|---|---|
//! | $00-$03 | random number | | $40+x | Top |
//! | $04-$07 | music amplitude (+ draw-line nibble) | | $48+x | Bottom |
//! | $08+x | display byte | | $50+x | counter low (music mode: loads Top) |
//! | $10+x | byte AND flag | | $58+x | counter high (D2-D0); DF5-7 D4 music, D5 oscillator; DF4 D4 draw-line |
//! | $18+x | nibble-swapped | | $60-$67 | MOVAMT (D7-D4) |
//! | $20+x | bit-reversed | | $70-$77 | reset the random number generator |
//! | $28+x / $30+x | shifted right / left (zero fill) | | | |
//! | $38+x | flag ($FF / $00) | | | |
//!
//! A fetcher read forms its byte from the counter, then decrements it (11 bits). The flag follows
//! two comparators on the counter's low byte that run continuously: equal to Bottom resets it,
//! equal to Top sets it (set wins when both match); a write to Top resets it first.
//!
//! Music: DF5-DF7 with D4 set count their low byte down from Top, reloading after 0, so the flag
//! is a square wave of period Top + 1 clocks. The clock is the fetcher's own read strobe (D5 = 0)
//! or the cart's RC oscillator (D5 = 1, [`OSC_HZ`]). $1004-$1007 read the three waves summed with
//! the weights 4, 5 and 6 (0-15); Pitfall II writes that to AUDV0 every line.

#[cfg(feature = "savestate")]
use serde::{Deserialize, Serialize};

/// The RC oscillator that clocks the music fetchers in Pitfall II. The patent gives 15-80 kHz
/// (42 kHz preferred) and the part varies cart to cart. The music's note periods (Top + 1)
/// fit equal temperament at A440 to 5.6 cents RMS for this clock, the in-tune value nearest the
/// ~20 kHz an AtariAge hardware thread reports (COMPAT "DPC").
pub const OSC_HZ: u64 = 19_921;
/// The NTSC CPU clock the oscillator is measured against (3.579545 MHz / 3).
const CPU_HZ: u64 = 1_193_182;

/// Music amplitude for the three voices' states, indexed DF7 << 2 | DF6 << 1 | DF5.
const AMPLITUDE: [u8; 8] = [0, 4, 5, 9, 6, 10, 11, 15];

#[derive(Clone, Debug, Default)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Dpc {
    top: [u8; 8],
    bottom: [u8; 8],
    /// 11-bit down-counters.
    counter: [u16; 8],
    flag: [bool; 8],
    /// Bit x: fetcher x is in music mode (x = 5-7).
    music: u8,
    /// Bit x: music fetcher x is clocked by the oscillator rather than its read strobe.
    osc: u8,
    rng: u8,
    /// Draw-line (DF4): enable, MOVAMT, the adder's latch and its carry.
    drawline: bool,
    movamt: u8,
    latch: u8,
    dlc: bool,
    /// Cart cycles at the last oscillator catch-up, and the remainder of oscillator time.
    osc_at: u64,
    osc_frac: u64,
}

impl Dpc {
    fn eval(&mut self, i: usize) {
        let low = self.counter[i] as u8;
        if low == self.bottom[i] {
            self.flag[i] = false;
        }
        if low == self.top[i] {
            self.flag[i] = true;
        }
    }

    fn is_music(&self, i: usize) -> bool {
        self.music & (1 << i) != 0
    }

    /// One music clock: the low byte counts down, reloading from Top after 0.
    fn music_clock(&mut self, i: usize) {
        let low = self.counter[i] as u8;
        let next = if low == 0 { self.top[i] } else { low - 1 };
        self.counter[i] = (self.counter[i] & 0x700) | next as u16;
        self.eval(i);
    }

    /// Runs the oscillator up to `now` (cart cycles).
    fn catch_up(&mut self, now: u64) {
        let elapsed = now - self.osc_at;
        self.osc_at = now;
        let voices = self.music & self.osc;
        if voices == 0 {
            self.osc_frac = 0;
            return;
        }
        self.osc_frac += elapsed * OSC_HZ;
        let clocks = self.osc_frac / CPU_HZ;
        self.osc_frac %= CPU_HZ;
        for i in 5..8 {
            if voices & (1 << i) != 0 {
                let period = self.top[i] as u64 + 1;
                // The wave repeats every period clocks: skip whole periods past the first two.
                let n = if clocks > 2 * period { clocks % period + period } else { clocks };
                for _ in 0..n {
                    self.music_clock(i);
                }
            }
        }
    }

    fn step_rng(&mut self) {
        let r = self.rng;
        let fb = !((r >> 3) ^ (r >> 4) ^ (r >> 5) ^ (r >> 7)) & 1;
        self.rng = (r << 1) | fb;
    }

    /// The music amplitude and the draw-line nibble; $04/$05 pulse the draw-line add.
    fn amplitude(&mut self, off: u16) -> u8 {
        if off < 6 {
            let sum = self.latch as u16 + self.top[4] as u16;
            self.latch = sum as u8;
            self.dlc = sum > 0xFF;
        }
        let wave = |i: usize| (self.is_music(i) && self.flag[i]) as usize;
        let level = AMPLITUDE[wave(7) << 2 | wave(6) << 1 | wave(5)];
        let line = if self.drawline && self.dlc { self.movamt << 4 } else { 0 };
        line | level
    }

    /// One access to the register window (`off` = A6-A0). `data` is the written value, or the
    /// bus residue on a read; `now` counts cart cycles; `gfx` is the 2K graphics ROM.
    pub fn access(&mut self, off: u16, data: u8, now: u64, gfx: &[u8]) -> u8 {
        self.catch_up(now);
        let i = (off & 7) as usize;
        if off & 0x40 == 0 {
            match off >> 3 {
                0 if off < 4 => {
                    self.step_rng();
                    self.rng
                }
                0 => self.amplitude(off),
                n => {
                    let c = self.counter[i];
                    let b = gfx[0x7FF - (c & 0x7FF) as usize];
                    let m = if self.flag[i] { b } else { 0 };
                    let out = match n {
                        1 => b,
                        2 => m,
                        3 => m.rotate_left(4),
                        4 => m.reverse_bits(),
                        5 => m >> 1,
                        6 => m << 1,
                        _ => {
                            if self.flag[i] {
                                0xFF
                            } else {
                                0
                            }
                        }
                    };
                    if self.is_music(i) {
                        if self.osc & (1 << i) == 0 {
                            self.music_clock(i);
                        }
                    } else {
                        self.counter[i] = c.wrapping_sub(1) & 0x7FF;
                        self.eval(i);
                    }
                    out
                }
            }
        } else {
            match (off >> 3) & 7 {
                0 => {
                    self.top[i] = data;
                    self.flag[i] = false;
                    self.eval(i);
                }
                1 => {
                    self.bottom[i] = data;
                    self.eval(i);
                }
                2 => {
                    let low = if self.is_music(i) { self.top[i] } else { data };
                    self.counter[i] = (self.counter[i] & 0x700) | low as u16;
                    if i == 4 {
                        self.latch = data;
                    }
                    self.eval(i);
                }
                3 => {
                    self.counter[i] = ((data as u16 & 7) << 8) | (self.counter[i] & 0xFF);
                    if i >= 5 {
                        let bit = 1 << i;
                        self.music = if data & 0x10 != 0 { self.music | bit } else { self.music & !bit };
                        self.osc = if data & 0x20 != 0 { self.osc | bit } else { self.osc & !bit };
                    } else if i == 4 {
                        self.drawline = data & 0x10 != 0;
                    }
                    self.eval(i);
                }
                4 => self.movamt = data >> 4,
                6 => self.rng = 0,
                _ => {}
            }
            data
        }
    }

    /// The value a read would give, without side effects (debugger).
    pub fn peek(&self, off: u16, gfx: &[u8]) -> u8 {
        let i = (off & 7) as usize;
        match off >> 3 {
            0 if off < 4 => self.rng,
            1 => gfx[0x7FF - (self.counter[i] & 0x7FF) as usize],
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gfx() -> Vec<u8> {
        // The missingno layout: counter c reads f(c) = (c ^ c >> 4) & $FF.
        (0..2048u16)
            .map(|o| {
                let c = 0x7FF - o;
                ((c ^ (c >> 4)) & 0xFF) as u8
            })
            .collect()
    }

    #[test]
    fn fetch_decrements_and_wraps() {
        let g = gfx();
        let mut d = Dpc::default();
        d.access(0x50, 0x00, 0, &g);
        d.access(0x58, 0x00, 0, &g);
        assert_eq!(d.access(0x08, 0, 0, &g), 0x00);
        assert_eq!(d.access(0x08, 0, 0, &g), 0x80, "11-bit wrap to $7FF: f($7FF)");
    }

    #[test]
    fn flag_sets_on_top_and_resets_on_bottom() {
        let g = gfx();
        let mut d = Dpc::default();
        d.access(0x40, 0x20, 0, &g); // Top
        d.access(0x48, 0x1E, 0, &g); // Bottom
        d.access(0x50, 0x21, 0, &g);
        assert_eq!(d.access(0x38, 0, 0, &g), 0, "above Top: clear");
        assert_eq!(d.access(0x38, 0, 0, &g), 0xFF, "at Top: set");
        assert_eq!(d.access(0x38, 0, 0, &g), 0xFF);
        assert_eq!(d.access(0x38, 0, 0, &g), 0, "at Bottom: reset");
    }

    #[test]
    fn rng_law() {
        let mut d = Dpc::default();
        d.step_rng();
        assert_eq!(d.rng, 0x01);
        d.rng = 0x3C;
        d.step_rng();
        assert_eq!(d.rng, 0x78);
        d.rng = 0xAA;
        d.step_rng();
        assert_eq!(d.rng, 0x54);
    }

    #[test]
    fn oscillator_voice_has_period_top_plus_one() {
        let g = gfx();
        let mut d = Dpc::default();
        d.access(0x45, 9, 0, &g); // Top 9
        d.access(0x4D, 4, 0, &g); // Bottom 4
        d.access(0x5D, 0x30, 0, &g); // music, oscillator
        d.access(0x55, 0, 0, &g); // phase restart: loads Top
        let per_clock = CPU_HZ / OSC_HZ + 1;
        let mut highs = 0;
        let mut now = 0;
        for _ in 0..1000 {
            now += per_clock;
            highs += (d.access(0x04, 0, now, &g) & 15 == 4) as u32;
        }
        // set from Top down to Bottom + 1: 5 of every 10 clocks
        assert!((450..=550).contains(&highs), "{highs}");
    }
}
