//! The 6532 RIOT (RAM, I/O, Timer), from the MOS 6532 datasheet and the Stella Programmer's
//! Guide's PIA chapter.
//!
//! Address decode inside the RIOT's window (A7 = 1, A12 = 0): A9 = 0 is the 128 bytes of RAM
//! (A0-A6). With A9 = 1, A2 = 0 is the I/O ports (A1-A0: SWCHA, SWACNT, SWCHB, SWBCNT), and A2 = 1
//! is the timer: a write with A4 = 1 loads the timer (A1-A0 pick 1, 8, 64 or 1024 cycles a count,
//! A3 enables its interrupt), a write with A4 = 0 sets the PA7 edge detector (A0: positive edge,
//! A1: enable its interrupt); a read with A0 = 0 is the timer (A3 enables the interrupt), with
//! A0 = 1 the interrupt flags (D7 timer, D6 PA7 edge). The 2600 leaves the RIOT's /IRQ pin
//! unconnected, so the enables change nothing the CPU can see.

#[cfg(feature = "savestate")]
use serde::{Deserialize, Serialize};

/// The prescaler shifts for TIM1T, TIM8T, TIM64T and T1024T.
const SHIFTS: [u32; 4] = [0, 3, 6, 10];

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Riot {
    #[cfg_attr(feature = "savestate", serde(with = "crate::serde_arr"))]
    pub ram: [u8; 128],
    /// Port A output register and data direction (1 = output).
    pub ora: u8,
    pub ddra: u8,
    /// Port B output register and data direction.
    pub orb: u8,
    pub ddrb: u8,
    /// What the controllers drive onto port A (joysticks: active low), and what the console
    /// switches drive onto port B (active low where the switch is "pressed").
    pub pa_in: u8,
    pub pb_in: u8,
    /// The timer: the 8-bit count, cycles left until the next decrement, and the prescaler shift.
    timer: u8,
    prescale_left: u32,
    shift: u32,
    /// Interrupt flags: D7 timer underflow, D6 PA7 edge.
    flags: u8,
    /// The timer underflowed at the end of the last cycle: a read of INTIM in this cycle lands on
    /// the underflow and leaves the flag set.
    underflow_now: bool,
    /// PA7 edge detector: positive edge (else negative), and the last level seen.
    pa7_positive: bool,
    pa7_level: bool,
}

impl Default for Riot {
    fn default() -> Self {
        Self::new()
    }
}

impl Riot {
    pub fn new() -> Self {
        Riot {
            ram: [0; 128],
            ora: 0,
            ddra: 0,
            orb: 0,
            ddrb: 0,
            pa_in: 0xFF,
            pb_in: 0xFF,
            timer: 0,
            prescale_left: 1 << 10,
            shift: 10,
            flags: 0,
            underflow_now: false,
            pa7_positive: false,
            pa7_level: true,
        }
    }

    /// Port A as the pins read it: the outputs where DDRA is 1, the controllers elsewhere.
    pub fn port_a(&self) -> u8 {
        (self.ora & self.ddra) | (self.pa_in & !self.ddra)
    }

    /// Port B as the pins read it.
    pub fn port_b(&self) -> u8 {
        (self.orb & self.ddrb) | (self.pb_in & !self.ddrb)
    }

    /// One CPU cycle.
    #[inline]
    pub fn tick(&mut self) {
        self.underflow_now = false;
        self.prescale_left -= 1;
        if self.prescale_left == 0 {
            if self.timer == 0 {
                // Underflow: the flag sets and the timer counts on every cycle from here.
                self.flags |= 0x80;
                self.shift = 0;
                self.underflow_now = true;
            }
            self.timer = self.timer.wrapping_sub(1);
            self.prescale_left = 1 << self.shift;
        }
    }

    /// Re-samples PA7 for the edge detector after the port's inputs or outputs change.
    fn check_pa7(&mut self) {
        let level = self.port_a() & 0x80 != 0;
        if level != self.pa7_level && level == self.pa7_positive {
            self.flags |= 0x40;
        }
        self.pa7_level = level;
    }

    /// Sets what the controllers drive onto port A.
    pub fn set_pa_in(&mut self, v: u8) {
        self.pa_in = v;
        self.check_pa7();
    }

    /// A read in the I/O + timer half of the window (A9 = 1).
    pub fn read_io(&mut self, addr: u16) -> u8 {
        if addr & 0x04 == 0 {
            match addr & 0x03 {
                0 => self.port_a(),
                1 => self.ddra,
                2 => self.port_b(),
                _ => self.ddrb,
            }
        } else if addr & 0x01 == 0 {
            // INTIM: reading the timer clears its flag, except on the cycle the timer wraps to $FF
            // (missingno-vcs-tests riot/timer-underflow-read, verified on hardware).
            if !self.underflow_now {
                self.flags &= !0x80;
            }
            self.timer
        } else {
            // TIMINT: reading the flags clears the PA7 one.
            let v = self.flags;
            self.flags &= !0x40;
            v
        }
    }

    /// The same read without side effects (debugger, trace).
    pub fn peek_io(&self, addr: u16) -> u8 {
        if addr & 0x04 == 0 {
            match addr & 0x03 {
                0 => self.port_a(),
                1 => self.ddra,
                2 => self.port_b(),
                _ => self.ddrb,
            }
        } else if addr & 0x01 == 0 {
            self.timer
        } else {
            self.flags
        }
    }

    /// A write in the I/O + timer half of the window.
    pub fn write_io(&mut self, addr: u16, v: u8) {
        if addr & 0x04 == 0 {
            match addr & 0x03 {
                0 => self.ora = v,
                1 => self.ddra = v,
                2 => self.orb = v,
                _ => self.ddrb = v,
            }
            self.check_pa7();
        } else if addr & 0x10 != 0 {
            // The count is decremented right after the write (at the end of the write cycle), then
            // once an interval: TIM64T = n reads 0 from (n - 1) x 64 + 1 cycles on.
            self.shift = SHIFTS[(addr & 0x03) as usize];
            self.timer = v;
            self.prescale_left = 1;
            self.flags &= !0x80;
        } else {
            self.pa7_positive = addr & 0x01 != 0;
        }
    }

    /// The timer's current count and its interval in cycles (for the debugger and tests).
    pub fn timer_state(&self) -> (u8, u32) {
        (self.timer, 1 << self.shift)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_counts_down_then_underflows_to_one_cycle_steps() {
        let mut r = Riot::new();
        r.write_io(0x296, 2); // TIM64T = 2
        r.tick(); // the write cycle's own tick: 2 -> 1
        assert_eq!(r.timer_state(), (1, 64));
        for _ in 0..64 {
            r.tick();
        }
        assert_eq!(r.timer_state(), (0, 64));
        for _ in 0..64 {
            r.tick();
        }
        // 2 -> 1 -> 0 -> underflow to FF, flag set, 1T from here.
        assert_eq!(r.timer_state(), (0xFF, 1));
        assert_eq!(r.read_io(0x285) & 0x80, 0x80);
        r.tick();
        assert_eq!(r.read_io(0x284), 0xFE);
        assert_eq!(r.read_io(0x285) & 0x80, 0, "reading INTIM clears the timer flag");
    }

    #[test]
    fn ports_mix_outputs_and_inputs() {
        let mut r = Riot::new();
        r.set_pa_in(0b1010_1111);
        r.write_io(0x281, 0x0F); // SWACNT: low nibble out
        r.write_io(0x280, 0x05);
        assert_eq!(r.read_io(0x280), 0b1010_0101);
    }
}
