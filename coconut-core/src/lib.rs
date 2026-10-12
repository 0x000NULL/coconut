//! Coconut's Atari 2600 (VCS) emulator core: the 6507, the TIA, the RIOT and the cartridge
//! bankswitching schemes. No dependencies by default (feature `savestate` adds serde + bincode).
//!
//! The machine has no BIOS: power-on resets the 6507, which fetches the cartridge's reset vector.
//! [`Atari::run_frame`] runs until the TIA finishes a frame (the program's next VSYNC).

pub mod audio;
pub mod bus;
pub mod cart;
pub mod cpu;
pub mod host;
pub mod palette;
pub mod riot;
pub mod tia;

pub use cart::{Cart, CartError, Scheme};
pub use palette::TvType;

use bus::Bus;
use cpu::Cpu;

/// NTSC CPU clock (3.579545 MHz / 3).
pub const CPU_HZ_NTSC: f64 = 3_579_545.0 / 3.0;
/// PAL CPU clock (3.546894 MHz / 3).
pub const CPU_HZ_PAL: f64 = 3_546_894.0 / 3.0;

/// Joystick bits for [`Atari::set_joystick`].
/// A paddle's full turn ([`Atari::set_paddle`]).
pub const PADDLE_MAX: u16 = 1000;
/// Lines a paddle's capacitor takes to charge at its two ends: the pot's range in the time the
/// games count (COMPAT "Paddles").
pub const PADDLE_MIN_LINES: u16 = 40;
pub const PADDLE_RANGE_LINES: u16 = 140;

pub mod joy {
    pub const UP: u8 = 0x01;
    pub const DOWN: u8 = 0x02;
    pub const LEFT: u8 = 0x04;
    pub const RIGHT: u8 = 0x08;
    pub const FIRE: u8 = 0x10;
}

/// The console's switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    /// GAME RESET held.
    pub reset: bool,
    /// GAME SELECT held.
    pub select: bool,
    /// TV TYPE: colour (else B/W).
    pub color: bool,
    /// Left and right difficulty: A (pro) when set, B (novice) when clear.
    pub left_a: bool,
    pub right_a: bool,
}

impl Default for Switches {
    fn default() -> Self {
        Switches { reset: false, select: false, color: true, left_a: false, right_a: false }
    }
}

#[derive(Clone)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub struct Atari {
    pub cpu: Cpu,
    pub bus: Bus,
    pub tv: TvType,
    /// Computed from `tv` (never in a state).
    #[cfg_attr(feature = "savestate", serde(skip, default = "palette::ntsc"))]
    palette: [[u8; 3]; 128],
}

impl Atari {
    /// Powers on with `cart` inserted.
    pub fn new(cart: Cart) -> Self {
        let mut a = Atari { cpu: Cpu::new(), bus: Bus::new(cart), tv: TvType::Ntsc, palette: palette::ntsc() };
        a.set_switches(Switches::default());
        a
    }

    /// Loads an image (detecting its bankswitching) and powers on.
    pub fn from_image(image: &[u8]) -> Result<Self, CartError> {
        Ok(Self::new(Cart::new(image)?))
    }

    /// Chooses the palette (the TIA chip itself is the same for each standard as far as M0 goes).
    pub fn set_tv(&mut self, tv: TvType) {
        self.tv = tv;
        self.palette = palette::palette(tv);
    }

    /// Runs one instruction.
    pub fn step(&mut self) {
        self.cpu.step(&mut self.bus);
    }

    /// Runs until the TIA finishes a frame (the next VSYNC, or [`tia::MAX_LINES`] lines).
    pub fn run_frame(&mut self) {
        self.bus.tia.frame_done = false;
        while !self.bus.tia.frame_done {
            self.cpu.step(&mut self.bus);
        }
    }

    /// Frames finished since power-on.
    pub fn frame_count(&self) -> u64 {
        self.bus.tia.frames
    }

    /// The last finished frame's size: 160 wide, its own height.
    pub fn frame_size(&self) -> (u32, u32) {
        (tia::WIDTH as u32, self.bus.tia.frame().1 as u32)
    }

    /// The last finished frame as RGBA8, appended to `out`.
    pub fn frame_rgba(&self, out: &mut Vec<u8>) {
        let (px, _) = self.bus.tia.frame();
        out.reserve(px.len() * 4);
        for &i in px {
            let [r, g, b] = self.palette[i as usize & 0x7F];
            out.extend_from_slice(&[r, g, b, 0xFF]);
        }
    }

    /// The audio clock's rate: the colour clock over 114.
    pub fn audio_rate(&self) -> f64 {
        match self.tv {
            TvType::Ntsc => 3_579_545.0 / 114.0,
            TvType::Pal | TvType::Secam => 3_546_894.0 / 114.0,
        }
    }

    /// The sound made since the last call, 44.1 kHz stereo (both sides the same), appended to
    /// `out`.
    pub fn drain_audio(&mut self, out: &mut Vec<[i16; 2]>) {
        let rate = self.audio_rate();
        self.bus.tia.audio.drain(rate, out);
    }

    /// [`Atari::drain_audio`] at `out_rate` Hz (one rate per host).
    pub fn drain_audio_at(&mut self, out_rate: f64, out: &mut Vec<[i16; 2]>) {
        let rate = self.audio_rate();
        self.bus.tia.audio.drain_to(rate, out_rate, out);
    }

    /// Sets joystick `port` (0 left, 1 right) from [`joy`] bits.
    pub fn set_joystick(&mut self, port: usize, bits: u8) {
        // SWCHA: the left stick in D7-D4, the right one in D3-D0, each nibble (right, left, down,
        // up) from its top bit, active low: the [`joy`] bits are already in that order.
        let dirs = !bits & 0x0F;
        let pa = self.bus.riot.pa_in;
        let pa = if port == 0 { (pa & 0x0F) | dirs << 4 } else { (pa & 0xF0) | dirs };
        self.bus.riot.set_pa_in(pa);
        self.bus.tia.fire[port & 1] = bits & joy::FIRE != 0;
        self.bus.tia.update_inputs();
    }

    /// Sets paddle `n` (0-3: 0 and 1 on the left port, 2 and 3 on the right) to `pos`, from
    /// 0 (turned fully clockwise: the least resistance, the soonest charge) to [`PADDLE_MAX`];
    /// `None` unplugs it (its INPT never charges). A paddle's button is its port's joystick
    /// line: paddle 0 RIGHT, paddle 1 LEFT (SWCHA D7 / D6), set with [`Atari::set_joystick`].
    pub fn set_paddle(&mut self, n: usize, pos: Option<u16>) {
        self.bus.tia.pot[n & 3] = match pos {
            Some(p) => PADDLE_MIN_LINES + (p.min(PADDLE_MAX) as u32 * PADDLE_RANGE_LINES as u32 / PADDLE_MAX as u32) as u16,
            None => tia::NO_POT,
        };
    }

    /// Sets the console switches (SWCHB).
    pub fn set_switches(&mut self, s: Switches) {
        let mut v = 0xFF;
        if s.reset {
            v &= !0x01;
        }
        if s.select {
            v &= !0x02;
        }
        if !s.color {
            v &= !0x08;
        }
        if !s.left_a {
            v &= !0x40;
        }
        if !s.right_a {
            v &= !0x80;
        }
        self.bus.riot.pb_in = v;
    }
}

/// Save states (feature `savestate`): bincode of the machine without the cartridge's ROM. The
/// format has no version field of its own; the frontend's slot header carries one
/// (`glue::STATE_VERSION`), raised whenever this layout changes.
#[cfg(feature = "savestate")]
impl Atari {
    pub fn save_state(&self) -> Vec<u8> {
        bincode::serialize(self).expect("an Atari always serializes")
    }

    /// Restores a [`Atari::save_state`] state, keeping the inserted cartridge's ROM. The machine
    /// is untouched on failure, and when the state was made with another bankswitching scheme
    /// (another game).
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let mut new: Atari = bincode::deserialize(data).map_err(|e| e.to_string())?;
        if new.bus.cart.scheme != self.bus.cart.scheme {
            return Err(format!(
                "the state is for a {} cartridge, this one is {}",
                new.bus.cart.scheme.name(),
                self.bus.cart.scheme.name()
            ));
        }
        new.bus.cart.take_rom(&mut self.bus.cart);
        new.palette = palette::palette(new.tv);
        *self = new;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4K cart: `prog` at $F000, the reset vector pointing at it.
    pub(crate) fn cart(prog: &[u8]) -> Cart {
        let mut img = vec![0xEA; 4096];
        img[..prog.len()].copy_from_slice(prog);
        img[0xFFC] = 0x00;
        img[0xFFD] = 0xF0;
        Cart::new(&img).unwrap()
    }

    #[test]
    fn joystick_bits_reach_swcha_active_low() {
        let mut a = Atari::new(cart(&[]));
        a.set_joystick(0, joy::UP | joy::RIGHT | joy::FIRE);
        assert_eq!(a.bus.riot.port_a(), 0b0110_1111);
        assert_eq!(a.bus.tia.inpt[4], 0);
        a.set_joystick(1, joy::DOWN);
        assert_eq!(a.bus.riot.port_a(), 0b0110_1101);
    }

    #[test]
    fn wsync_halts_until_the_next_line() {
        // STA WSYNC; LDA #1 ... the LDA's opcode fetch waits for the line to end.
        let mut a = Atari::new(cart(&[0x85, 0x02, 0xA9, 0x01]));
        a.step(); // reset sequence: 7 cycles
        a.step(); // STA WSYNC: 3 cycles, ends at cycle 10
        assert_eq!(a.bus.cycles, 10);
        a.step(); // LDA #1: waits until cycle 76, then 2 cycles
        assert_eq!(a.bus.cycles, 78);
        assert_eq!(a.bus.tia.line, 1);
    }

    #[test]
    fn frame_ends_at_vsync() {
        // loop: LDA #2; STA VSYNC; LDA #0; STA VSYNC; ...wait ~100 lines; JMP loop
        let prog = [
            0xA9, 0x02, 0x85, 0x00, // LDA #2; STA VSYNC
            0x85, 0x02, 0x85, 0x02, 0x85, 0x02, // 3 lines
            0xA9, 0x00, 0x85, 0x00, // VSYNC off
            0xA2, 0x64, // LDX #100
            0x85, 0x02, 0xCA, 0xD0, 0xFB, // STA WSYNC; DEX; BNE
            0x4C, 0x00, 0xF0,
        ];
        let mut a = Atari::new(cart(&prog));
        a.run_frame(); // power-on: the first VSYNC ends the (empty) frame 0
        a.run_frame();
        assert_eq!(a.frame_size(), (160, 103));
    }
}

/// Serde for byte arrays longer than serde's built-in 32 (save states only).
#[cfg(feature = "savestate")]
pub(crate) mod serde_arr {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer, const N: usize>(a: &[u8; N], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_bytes(a)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, const N: usize>(d: D) -> Result<[u8; N], D::Error> {
        let v: Vec<u8> = Vec::deserialize(d)?;
        v.try_into().map_err(|_| serde::de::Error::custom(format!("expected {N} bytes")))
    }
}
