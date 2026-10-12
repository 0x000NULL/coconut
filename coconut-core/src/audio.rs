//! The TIA's two sound channels, and the resampler from their clock to the host's 44.1 kHz.
//!
//! Each channel has a 5-bit frequency divider (AUDF), a 4-bit control (AUDC) and a 4-bit volume
//! (AUDV). The TIA clocks the dividers twice a line (the "30 kHz" of the Stella Programmer's
//! Guide: 3.58 MHz / 114 = 31.4 kHz on NTSC); a divider passes on one pulse in AUDF + 1. The
//! guide's AUDC table is read here as two stages, each set by two bits of AUDC:
//!
//! * D1-D0 choose what clocks the output stage, from the divider's pulses: 00 and 01 every pulse;
//!   10 the divide-by-31 (two pulses in 31, 13 and 18 apart, so a tone it makes is a 13/18
//!   square); 11 only the pulses on which the 5-bit poly's output is 1.
//! * D3-D2 choose the output stage: 00 the 4-bit poly; 01 divide by 2 (a toggle); 10 the 9-bit
//!   poly (D1-D0 = 00), the 5-bit poly (01) or the divide-by-31 square (10); 11 divide by 6 (a
//!   toggle every third clock).
//! * AUDC 0 and 11 hold the output at 1 ("set to 1": the volume alone, for software sound).
//!
//! That gives every row of the guide's table: 1 4-bit poly; 2 div 15 -> 4-bit poly (the poly
//! clocked by the divide-by-31: 465 pulses a period); 3 5-bit poly -> 4-bit poly; 4, 5 div 2;
//! 6, 10 div 31; 7 5-bit poly -> div 2; 8 9-bit poly; 9 5-bit poly; 12, 13 div 6; 14 div 93
//! (div 31 -> div 6); 15 5-bit poly -> div 6.
//!
//! The polys are maximal-length shift registers: x^4 + x^3 + 1 (15 states), x^5 + x^3 + 1 (31)
//! and x^9 + x^5 + 1 (511). The 5-bit poly shifts on every divider pulse whatever the mode. The
//! two channels' levels add (0-30) and pass a DC-blocking high-pass, as the console's output
//! coupling does. These constants and the power-on states (every poly bit 1) are Coconut's own
//! choices; COMPAT "Audio" records them.

#[cfg(feature = "savestate")]
use serde::{Deserialize, Serialize};

/// Audio clocks a line: the dividers are clocked every 114 colour clocks.
pub const CLOCKS_PER_LINE: u32 = 2;
/// Colour clocks between audio clocks.
pub const AUDIO_CLOCK_EVERY: u32 = 114;
/// The host's sample rate.
pub const OUT_RATE: f64 = 44_100.0;
/// Most audio clocks kept between drains (a little over two frames' worth): the core never
/// allocates while running; past this, clocks are dropped until the host drains.
pub const PENDING_MAX: usize = 1280;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Channel {
    pub audc: u8,
    pub audf: u8,
    pub audv: u8,
    /// The frequency divider's count, 0..=AUDF.
    div: u8,
    poly4: u8,
    poly5: u8,
    /// The 9-bit poly (AUDC 8): its own register, so the 4- and 5-bit ones keep their sequences.
    poly9: u16,
    /// The divide-by-31's count, 0..31.
    c31: u8,
    /// The divide-by-3 of the div-6 stage.
    c3: u8,
    /// The output stage's level (the toggles' state, or the poly bit last shifted out).
    out: bool,
}

impl Default for Channel {
    fn default() -> Self {
        Channel { audc: 0, audf: 0, audv: 0, div: 0, poly4: 0x0F, poly5: 0x1F, poly9: 0x1FF, c31: 0, c3: 0, out: true }
    }
}

/// Where in its 31 the divide-by-31 pulses: at 0 and at 13 (so 13, then 18, apart).
const DIV31_PULSES: [u8; 2] = [0, 13];

impl Channel {
    /// One audio clock.
    fn clock(&mut self) {
        if self.div < self.audf & 0x1F {
            self.div += 1;
            return;
        }
        self.div = 0;
        self.pulse();
    }

    /// One pulse of the frequency divider.
    fn pulse(&mut self) {
        // the 5-bit poly and the divide-by-31 run on every pulse
        let p5 = self.poly5 & 1 != 0;
        let fb5 = (self.poly5 ^ (self.poly5 >> 2)) & 1;
        self.poly5 = (self.poly5 >> 1) | fb5 << 4;
        let d31 = DIV31_PULSES.contains(&self.c31);
        self.c31 = (self.c31 + 1) % 31;
        let c = self.audc & 0x0F;
        if c == 0 || c == 11 {
            self.out = true;
            return;
        }
        // the first stage: does the output stage move on this pulse?
        let clocked = match c & 0x03 {
            0 | 1 => true,
            2 => d31,
            _ => p5,
        };
        match c >> 2 {
            0 => {
                if clocked {
                    let fb4 = (self.poly4 ^ (self.poly4 >> 1)) & 1;
                    self.poly4 = (self.poly4 >> 1) | fb4 << 3;
                    self.out = self.poly4 & 1 != 0;
                }
            }
            1 => {
                if clocked {
                    self.out = !self.out;
                }
            }
            2 => match c & 0x03 {
                0 => {
                    let fb9 = (self.poly9 ^ (self.poly9 >> 4)) & 1;
                    self.poly9 = (self.poly9 >> 1) | fb9 << 8;
                    self.out = self.poly9 & 1 != 0;
                }
                1 => self.out = p5,
                _ => {
                    if clocked {
                        self.out = !self.out;
                    }
                }
            },
            _ => {
                if clocked {
                    self.c3 += 1;
                    if self.c3 >= 3 {
                        self.c3 = 0;
                        self.out = !self.out;
                    }
                }
            }
        }
    }

    /// The channel's level now: its volume while the output is 1.
    fn level(&self) -> u8 {
        if self.out { self.audv & 0x0F } else { 0 }
    }
}

/// Both channels, the levels they made since the last drain, and the resampler's state.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Audio {
    pub ch: [Channel; 2],
    /// Levels (0-30) at each audio clock since the last drain. Not in a state: a state is taken
    /// between frames, after the host has drained.
    #[cfg_attr(feature = "savestate", serde(skip, default = "pending_buf"))]
    pending: Vec<u8>,
    /// Audio clocks since power-on.
    pub clocks: u64,
    /// Audio clocks dropped because the host did not drain (`PENDING_MAX`): the host's
    /// bookkeeping, not in a state.
    #[cfg_attr(feature = "savestate", serde(skip))]
    pub dropped: u64,
    /// Resampler: the time into the current output sample (in output samples) and its sum.
    phase: f64,
    acc: f64,
    /// The DC-blocking filter's last input and output.
    hp_in: f64,
    hp_out: f64,
}

fn pending_buf() -> Vec<u8> {
    Vec::with_capacity(PENDING_MAX)
}

impl Default for Audio {
    fn default() -> Self {
        Audio { ch: Default::default(), pending: pending_buf(), clocks: 0, dropped: 0, phase: 0.0, acc: 0.0, hp_in: 0.0, hp_out: 0.0 }
    }
}

impl Audio {
    /// An AUDC/AUDF/AUDV write (`r` the TIA register, $15-$1A).
    pub fn write(&mut self, r: u16, v: u8) {
        let c = &mut self.ch[(r as usize - 0x15) & 1];
        match r {
            0x15 | 0x16 => c.audc = v & 0x0F,
            0x17 | 0x18 => c.audf = v & 0x1F,
            0x19 | 0x1A => c.audv = v & 0x0F,
            _ => {}
        }
    }

    /// One audio clock: both dividers, and the mixed level kept for the host.
    pub fn clock(&mut self) {
        self.clocks += 1;
        self.ch[0].clock();
        self.ch[1].clock();
        if self.pending.len() < PENDING_MAX {
            self.pending.push(self.ch[0].level() + self.ch[1].level());
        } else {
            self.dropped += 1;
        }
    }

    /// The levels made since the last drain (0-30 each), oldest first.
    pub fn pending(&self) -> &[u8] {
        &self.pending
    }

    /// Resample the pending levels to 44.1 kHz stereo (both sides the same), appended to `out`,
    /// and forget them. `in_rate` is the audio clock's rate (`audio_rate` of the standard). Each
    /// output sample is the average of the input over its span (a box filter: the TIA's levels
    /// are steps, and the box keeps a 31 kHz square's energy without aliasing much), then the
    /// DC is blocked (a one-pole high-pass near 20 Hz).
    pub fn drain(&mut self, in_rate: f64, out: &mut Vec<[i16; 2]>) {
        self.drain_to(in_rate, OUT_RATE, out);
    }

    /// [`Audio::drain`] at another output rate (the mobile apps take 48 kHz). A host keeps to
    /// one rate: the resampler's phase carries over between drains.
    pub fn drain_to(&mut self, in_rate: f64, out_rate: f64, out: &mut Vec<[i16; 2]>) {
        // one input sample is `step` output samples long
        let step = out_rate / in_rate;
        // the high-pass: y = x - x' + R y'
        let r = 1.0 - 2.0 * std::f64::consts::PI * 20.0 / out_rate;
        for &lv in &self.pending {
            let x = lv as f64;
            let mut left = step;
            while self.phase + left >= 1.0 {
                let part = 1.0 - self.phase;
                self.acc += x * part;
                left -= part;
                let avg = self.acc;
                let y = avg - self.hp_in + r * self.hp_out;
                self.hp_in = avg;
                self.hp_out = y;
                // 1000 a level: the high-pass passes a step whole before it settles, so a jump from
                // silence to both channels at full volume is 30 levels; at 1000 that never clips
                let s = (y * 1000.0).round().clamp(-32768.0, 32767.0) as i16;
                out.push([s, s]);
                self.phase = 0.0;
                self.acc = 0.0;
            }
            self.acc += x * left;
            self.phase += left;
        }
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The channel's output over `pulses` divider pulses (AUDF 0: one pulse a clock).
    fn wave(audc: u8, pulses: usize) -> Vec<bool> {
        let mut c = Channel { audc, audv: 15, ..Channel::default() };
        (0..pulses)
            .map(|_| {
                c.clock();
                c.out
            })
            .collect()
    }

    /// The shortest period of `w` (looked for after a settling run).
    fn period(w: &[bool]) -> usize {
        let w = &w[1000..];
        (1..=600).find(|&p| (0..w.len() - p).all(|i| w[i] == w[i + p])).unwrap_or(0)
    }

    #[test]
    fn every_audc_row_of_the_guide() {
        let n = 4000;
        // AUDC: the output's period in divider pulses
        for (audc, want) in [
            (1, 15),  // 4-bit poly
            (2, 465), // div 15 -> 4-bit poly
            (3, 465), // 5-bit poly -> 4-bit poly (16 shifts in 31 pulses: 31 x 15)
            (4, 2),   // div 2
            (5, 2),   // div 2
            (6, 31),  // div 31
            (7, 31),  // 5-bit poly -> div 2 (16 toggles in 31 pulses)
            (8, 511), // 9-bit poly
            (9, 31),  // 5-bit poly
            (10, 31), // div 31
            (12, 6),  // div 6
            (13, 6),  // div 6
            (14, 93), // div 93
            (15, 93), // 5-bit poly -> div 6 (16 clocks in 31: three 31s to come round)
        ] {
            assert_eq!(period(&wave(audc, n)), want, "AUDC {audc}");
        }
        assert!(wave(0, 50).iter().all(|&b| b), "AUDC 0: set to 1");
        assert!(wave(11, 50).iter().all(|&b| b), "AUDC 11: set to 1");
    }

    #[test]
    fn div31_is_a_13_18_square() {
        let w = wave(6, 2000);
        let w = &w[1000..1031];
        let high = w.iter().filter(|&&b| b).count();
        assert!(high == 13 || high == 18, "{high} of 31");
    }

    #[test]
    fn audf_divides_the_clock() {
        // AUDF 9: a pulse every ten clocks, so div 2 is a period of 20 clocks
        let mut c = Channel { audc: 4, audf: 9, audv: 15, ..Channel::default() };
        let w: Vec<bool> = (0..400)
            .map(|_| {
                c.clock();
                c.out
            })
            .collect();
        let edges = w.windows(2).filter(|p| p[0] != p[1]).count();
        assert_eq!(edges, 400 / 10, "a toggle every 10 clocks");
    }

    #[test]
    fn resampling_keeps_time_and_blocks_dc() {
        let mut a = Audio::default();
        a.write(0x15, 4);
        a.write(0x19, 15);
        a.write(0x17, 9); // ~1.57 kHz on NTSC
        let in_rate = 3_579_545.0 / 114.0;
        let mut out = Vec::new();
        for _ in 0..60 {
            for _ in 0..524 {
                a.clock();
            }
            a.drain(in_rate, &mut out);
        }
        let want = 60.0 * 524.0 * OUT_RATE / in_rate;
        assert!((out.len() as f64 - want).abs() <= 1.0, "{} vs {want}", out.len());
        // after the high-pass settles, the square swings round zero
        let tail = &out[out.len() / 2..];
        let mean = tail.iter().map(|s| s[0] as f64).sum::<f64>() / tail.len() as f64;
        let peak = tail.iter().map(|s| s[0].unsigned_abs()).max().unwrap();
        assert!(mean.abs() < 1500.0 && (7_000..=8_300).contains(&peak), "mean {mean}, peak {peak}");
        // silence is silence
        let mut quiet = Audio::default();
        let mut o = Vec::new();
        for _ in 0..1000 {
            quiet.clock();
        }
        quiet.drain(in_rate, &mut o);
        assert!(o.iter().all(|s| s[0] == 0));
    }

    #[test]
    fn pending_never_grows_past_its_capacity() {
        let mut a = Audio::default();
        let cap = a.pending.capacity();
        for _ in 0..PENDING_MAX + 10 {
            a.clock();
        }
        assert_eq!((a.pending().len(), a.dropped, a.pending.capacity()), (PENDING_MAX, 10, cap));
    }
}
