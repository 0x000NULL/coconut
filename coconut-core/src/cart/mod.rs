//! Cartridges: the image, its bankswitching scheme, and the scheme's state.
//!
//! The cartridge sees every bus cycle ([`Cart::access`]), not only those with A12 set: several
//! schemes switch banks on accesses below $1000 (Tigervision's `STA $3F`, UA's $0220/$0240,
//! Activision FE's stack-page snoop). The 4K window is a map of 32 pages of 128 bytes, each a
//! piece of ROM, a RAM read port or a RAM write port, rebuilt from the scheme's state on every
//! switch. The cart edge has no R/W line, so a read of a write port writes the bus residue into
//! the RAM (the "ghost write") and a write to a read port does nothing. Everything is
//! fixed-size after loading: no allocation while running.
//!
//! Hotspots switch during the access that names them: a read of an Atari F8 hotspot returns the
//! selected bank's byte (US Patents 4,368,515 / 4,432,067). The CBS FA board instead gates its
//! switch on D0 of the byte the old bank drives. Scheme semantics: COMPAT "Bankswitching".

mod detect;
mod dpc;

pub use detect::detect;
pub use dpc::OSC_HZ as DPC_OSC_HZ;

#[cfg(feature = "savestate")]
use serde::{Deserialize, Serialize};

/// A bankswitching scheme (names as the public write-ups use them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub enum Scheme {
    /// 2K, mirrored over the 4K window.
    K2,
    /// 4K, no switching.
    K4,
    /// Atari 8K, 16K, 32K: hotspots $1FF8-9, $1FF6-9, $1FF4-B.
    F8,
    F6,
    F4,
    /// The same with the Superchip's 128 bytes of RAM at $1000 (write) / $1080 (read).
    F8SC,
    F6SC,
    F4SC,
    /// Activision 8K (stack snoop).
    FE,
    /// Parker Bros 8K, four 1K slices.
    E0,
    /// Tigervision, 2K banks selected by writes to $00-$3F.
    K3F,
    /// 3F plus RAM banks selected by writes to $3E.
    K3E,
    /// CBS RAM+ 12K with 256 bytes of RAM.
    FA,
    /// M-Network 16K with 2K of RAM.
    E7,
    /// UA Ltd 8K.
    UA,
    /// Activision's DPC (Pitfall II).
    DPC,
    /// Econobank 8K.
    X0840,
    /// 64K, hotspots $1FE0-$1FEF (EFSC: plus Superchip RAM).
    EF,
    EFSC,
    /// Megaboy 64K, $1FF0 steps the bank.
    F0,
    /// Size or signature not recognised.
    Unknown,
}

impl Scheme {
    /// The name the public write-ups use.
    pub fn name(self) -> &'static str {
        match self {
            Scheme::K2 => "2K",
            Scheme::K4 => "4K",
            Scheme::F8 => "F8",
            Scheme::F6 => "F6",
            Scheme::F4 => "F4",
            Scheme::F8SC => "F8SC",
            Scheme::F6SC => "F6SC",
            Scheme::F4SC => "F4SC",
            Scheme::FE => "FE",
            Scheme::E0 => "E0",
            Scheme::K3F => "3F",
            Scheme::K3E => "3E",
            Scheme::FA => "FA",
            Scheme::E7 => "E7",
            Scheme::UA => "UA",
            Scheme::DPC => "DPC",
            Scheme::X0840 => "0840",
            Scheme::EF => "EF",
            Scheme::EFSC => "EFSC",
            Scheme::F0 => "F0",
            Scheme::Unknown => "unknown",
        }
    }

    /// The Atari-style hotspot schemes: (first hotspot offset in the 4K window, bank count).
    /// A hotspot access pages bank (offset - first).
    fn hotspots(self) -> Option<(u16, usize)> {
        match self {
            Scheme::F8 | Scheme::F8SC | Scheme::DPC => Some((0xFF8, 2)),
            Scheme::F6 | Scheme::F6SC => Some((0xFF6, 4)),
            Scheme::F4 | Scheme::F4SC => Some((0xFF4, 8)),
            Scheme::EF | Scheme::EFSC => Some((0xFE0, 16)),
            _ => None,
        }
    }

    /// Schemes that show one whole 4K bank: their bank count.
    fn banks_4k(self) -> Option<usize> {
        match self {
            Scheme::FE | Scheme::UA | Scheme::X0840 => Some(2),
            Scheme::FA => Some(3),
            Scheme::F0 => Some(16),
            s => s.hotspots().map(|(_, n)| n),
        }
    }

    fn superchip(self) -> bool {
        matches!(self, Scheme::F8SC | Scheme::F6SC | Scheme::F4SC | Scheme::EFSC)
    }

    /// Cartridge RAM in bytes.
    fn ram_size(self) -> usize {
        match self {
            s if s.superchip() => 128,
            Scheme::FA => 256,
            Scheme::E7 => 2048,
            Scheme::K3E => 32 * 1024,
            _ => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartError {
    Empty,
    TooLarge(usize),
    /// Recognised, but its mapper is not written yet.
    Unsupported(Scheme),
    Unknown(usize),
}

impl std::fmt::Display for CartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CartError::Empty => write!(f, "empty cartridge image"),
            CartError::TooLarge(n) => write!(f, "cartridge image too large ({n} bytes)"),
            CartError::Unsupported(s) => write!(f, "bankswitching scheme {} is not supported yet", s.name()),
            CartError::Unknown(n) => write!(f, "unrecognised cartridge ({n} bytes): no bankswitching scheme fits"),
        }
    }
}

impl std::error::Error for CartError {}

/// One 128-byte page of the 4K window: what an access there reaches (offsets into the ROM or the
/// RAM of the page's first byte).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
enum Page {
    Rom(u32),
    RamRead(u32),
    RamWrite(u32),
}

const PAGE: usize = 128;
const PAGES: usize = 4096 / PAGE;

/// The DPC's graphics ROM: 2K after the 8K program.
const DPC_GFX: usize = 8192;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Cart {
    pub scheme: Scheme,
    /// The image, padded to a whole number of banks.
    #[cfg_attr(feature = "savestate", serde(skip))]
    rom: Vec<u8>,
    /// The window's pages, rebuilt from the state below by `remap`.
    map: [Page; PAGES],
    /// The bank in the window: a 4K bank, or the 2K lower bank of 3F/3E/E7 (E7: 7 = its 1K RAM).
    bank: usize,
    /// E0: the slices in segments 0-2 (segment 3 is slice 7).
    slices: [u8; 3],
    /// 3E: the 1K RAM bank, and whether it (rather than ROM) is in the lower window.
    /// E7: the 256-byte RAM page.
    ram_bank: usize,
    ram_lower: bool,
    /// 3F / FE: the latch armed by the previous cycle.
    armed: bool,
    /// Cartridge RAM (Superchip 128 bytes, FA 256, E7 2K, 3E 32K).
    ram: Vec<u8>,
    /// Bus cycles the cart has seen (the DPC's oscillator runs on them).
    cycles: u64,
    dpc: dpc::Dpc,
}

impl Cart {
    /// Moves `other`'s image into this cart (a save state carries no ROM: loading one keeps the
    /// cartridge that is inserted).
    #[cfg(feature = "savestate")]
    pub(crate) fn take_rom(&mut self, other: &mut Cart) {
        self.rom = std::mem::take(&mut other.rom);
    }

    /// Loads an image, detecting its scheme.
    pub fn new(image: &[u8]) -> Result<Cart, CartError> {
        Self::with_scheme(image, detect(image))
    }

    /// Loads an image with a known scheme.
    pub fn with_scheme(image: &[u8], scheme: Scheme) -> Result<Cart, CartError> {
        if image.is_empty() {
            return Err(CartError::Empty);
        }
        if image.len() > 512 * 1024 {
            return Err(CartError::TooLarge(image.len()));
        }
        let rom = match scheme {
            Scheme::Unknown => return Err(CartError::Unknown(image.len())),
            Scheme::K2 | Scheme::K4 => {
                // Mirror anything up to 4K over the window (a 2K image appears twice).
                (0..4096).map(|i| image[i % image.len()]).collect()
            }
            _ => {
                let need = match scheme {
                    Scheme::E0 => 8192,
                    Scheme::E7 => 16384,
                    Scheme::DPC => DPC_GFX + 2048,
                    Scheme::K3F | Scheme::K3E => image.len().next_multiple_of(2048).max(4096),
                    s => s.banks_4k().unwrap() * 4096,
                };
                let mut r = image.to_vec();
                r.resize(need.max(image.len()), 0);
                r
            }
        };
        // Power-on banks are undefined on the hardware; these are the ones whose reset vectors
        // the games rely on: the Atari-style boards start in their last bank.
        let bank = match scheme {
            s if s.hotspots().is_some() => s.hotspots().unwrap().1 - 1,
            Scheme::FA => 2,
            _ => 0,
        };
        let mut c = Cart {
            scheme,
            rom,
            map: [Page::Rom(0); PAGES],
            bank,
            slices: [4, 5, 6],
            ram_bank: 0,
            ram_lower: false,
            armed: false,
            ram: vec![0; scheme.ram_size()],
            cycles: 0,
            dpc: dpc::Dpc::default(),
        };
        c.remap();
        Ok(c)
    }

    /// The image (padded) for save states: the state skips it, and loading puts it back.
    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    /// Restores the image after a save state was loaded (states do not carry the ROM).
    pub fn restore_rom(&mut self, from: &Cart) {
        self.rom.clone_from(&from.rom);
    }

    /// Rebuilds the window's pages from the scheme's state.
    fn remap(&mut self) {
        let rom = |o: usize| Page::Rom(o as u32);
        let m = &mut self.map;
        match self.scheme {
            Scheme::K2 | Scheme::K4 => {
                for (i, p) in m.iter_mut().enumerate() {
                    *p = rom(i * PAGE);
                }
            }
            Scheme::E0 => {
                for (i, p) in m.iter_mut().enumerate() {
                    let seg = i / 8;
                    let slice = if seg == 3 { 7 } else { self.slices[seg] as usize };
                    *p = rom(slice * 1024 + (i % 8) * PAGE);
                }
            }
            Scheme::K3F | Scheme::K3E => {
                let last = self.rom.len() - 2048;
                for (i, p) in m.iter_mut().enumerate() {
                    *p = if i >= 16 {
                        rom(last + (i - 16) * PAGE)
                    } else if self.ram_lower {
                        // 3E: read port $000-$3FF, write port $400-$7FF.
                        let o = (self.ram_bank * 1024 + (i % 8) * PAGE) as u32;
                        if i < 8 { Page::RamRead(o) } else { Page::RamWrite(o) }
                    } else {
                        rom(self.bank * 2048 + i * PAGE)
                    };
                }
            }
            Scheme::E7 => {
                for (i, p) in m.iter_mut().enumerate() {
                    *p = match i {
                        // 1K RAM: write $000-$3FF, read $400-$7FF.
                        0..16 if self.bank == 7 => {
                            let o = ((i % 8) * PAGE) as u32;
                            if i < 8 { Page::RamWrite(o) } else { Page::RamRead(o) }
                        }
                        0..16 => rom(self.bank * 2048 + i * PAGE),
                        // 256-byte page: write $800-$8FF, read $900-$9FF.
                        16..20 => {
                            let o = (1024 + self.ram_bank * 256 + (i % 2) * PAGE) as u32;
                            if i < 18 { Page::RamWrite(o) } else { Page::RamRead(o) }
                        }
                        // $A00-$FFF: bank 7's top 1.5K.
                        _ => rom(7 * 2048 + i * PAGE - 2048),
                    };
                }
            }
            _ => {
                for (i, p) in m.iter_mut().enumerate() {
                    *p = rom(self.bank * 4096 + i * PAGE);
                }
                if self.scheme.superchip() {
                    m[0] = Page::RamWrite(0);
                    m[1] = Page::RamRead(0);
                } else if self.scheme == Scheme::FA {
                    m[0] = Page::RamWrite(0);
                    m[1] = Page::RamWrite(PAGE as u32);
                    m[2] = Page::RamRead(0);
                    m[3] = Page::RamRead(PAGE as u32);
                }
            }
        }
    }

    /// The byte at window offset `off` through the page map (a write stores into a RAM write
    /// port; a read of one stores the bus residue `data`).
    #[inline]
    fn window(&mut self, off: usize, data: u8, write: bool) -> u8 {
        let lo = off % PAGE;
        match self.map[off / PAGE] {
            Page::Rom(o) => {
                if write {
                    data
                } else {
                    self.rom[o as usize + lo]
                }
            }
            Page::RamRead(o) => {
                if write {
                    data
                } else {
                    self.ram[o as usize + lo]
                }
            }
            Page::RamWrite(o) => {
                self.ram[o as usize + lo] = data;
                data
            }
        }
    }

    /// Hotspots that act during the access, before its data: Atari F-series, EF, F0, E0, E7.
    #[inline]
    fn hotspot(&mut self, off: u16) {
        if off < 0xFE0 {
            return;
        }
        if let Some((first, n)) = self.scheme.hotspots() {
            if off >= first && off < first + n as u16 {
                self.bank = (off - first) as usize;
                self.remap();
            }
            return;
        }
        match self.scheme {
            Scheme::F0 if off == 0xFF0 => self.bank = (self.bank + 1) % 16,
            Scheme::E0 if off < 0xFF8 => self.slices[(off as usize - 0xFE0) / 8] = (off & 7) as u8,
            Scheme::E7 if off < 0xFE8 => self.bank = (off - 0xFE0) as usize,
            Scheme::E7 if off < 0xFEC => self.ram_bank = (off - 0xFE8) as usize,
            _ => return,
        }
        self.remap();
    }

    /// One CPU cycle in which the cart sees no access (the CPU held by RDY).
    #[inline]
    pub fn idle(&mut self) {
        self.cycles += 1;
    }

    /// One bus cycle: `addr` (13 bits); `data` is the value on the bus for a write, what the
    /// rest of the machine drove for a read below $1000, or the bus residue for a read with A12
    /// set. Returns the value on the bus after the cycle (for a cart read, what the cart drove).
    #[inline]
    pub fn access(&mut self, addr: u16, data: u8, write: bool) -> u8 {
        self.cycles += 1;
        let hi = addr & 0x1000 != 0;
        let off = addr & 0xFFF;
        match self.scheme {
            Scheme::K2 | Scheme::K4 => return if hi && !write { self.window(off as usize, data, write) } else { data },
            Scheme::K3F => {
                // A12 rising after an access with A7 = A6 = 0 clocks the bus residue into the latch.
                if hi && self.armed {
                    self.bank = data as usize % (self.rom.len() / 2048);
                    self.remap();
                }
                self.armed = !hi && addr & 0xC0 == 0;
            }
            Scheme::K3E if write && !hi && addr & 0xFFE == 0x3E => {
                if addr & 1 != 0 {
                    self.bank = data as usize % (self.rom.len() / 2048);
                    self.ram_lower = false;
                } else {
                    self.ram_bank = data as usize % (self.ram.len() / 1024);
                    self.ram_lower = true;
                }
                self.remap();
            }
            Scheme::UA if !hi => match addr & 0x260 {
                0x220 => self.set_bank(0),
                0x240 => self.set_bank(1),
                _ => {}
            },
            Scheme::X0840 if !hi && addr & 0x800 != 0 => self.set_bank((addr >> 6) as usize & 1),
            Scheme::DPC if hi && off & 0x780 == 0 => {
                let gfx = &self.rom[DPC_GFX..DPC_GFX + 2048];
                return self.dpc.access(off & 0x7F, data, self.cycles, gfx);
            }
            _ if hi => self.hotspot(off),
            _ => {}
        }
        let v = if hi { self.window(off as usize, data, write) } else { data };
        match self.scheme {
            Scheme::FE => {
                // The cycle after any access to $01FE latches D5 of the byte on the bus.
                if self.armed {
                    self.set_bank(if v & 0x20 != 0 { 0 } else { 1 });
                }
                self.armed = addr == 0x01FE;
            }
            // FA switches on D0 of the byte on the bus: the written value, or the old bank's byte.
            Scheme::FA if hi && (0xFF8..=0xFFA).contains(&off) && v & 1 != 0 => self.set_bank(off as usize - 0xFF8),
            _ => {}
        }
        v
    }

    fn set_bank(&mut self, bank: usize) {
        if self.bank != bank {
            self.bank = bank;
            self.remap();
        }
    }

    /// The value at `addr` (A12 set) without side effects.
    pub fn peek(&self, addr: u16) -> u8 {
        let off = (addr & 0xFFF) as usize;
        if self.scheme == Scheme::DPC && off & 0x780 == 0 {
            return self.dpc.peek(off as u16 & 0x7F, &self.rom[DPC_GFX..DPC_GFX + 2048]);
        }
        let lo = off % PAGE;
        match self.map[off / PAGE] {
            Page::Rom(o) => self.rom[o as usize + lo],
            Page::RamRead(o) | Page::RamWrite(o) => self.ram[o as usize + lo],
        }
    }

    /// The bank in the window (debugger, tests).
    pub fn bank(&self) -> usize {
        self.bank
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An image whose every 1K slice starts with its slice number.
    fn tagged(len: usize) -> Vec<u8> {
        (0..len).map(|i| if i % 1024 == 0 { (i / 1024) as u8 } else { 0xEA }).collect()
    }

    #[test]
    fn f8_starts_in_the_last_bank_and_switches_on_any_access() {
        let mut img = vec![0u8; 8192];
        img[0] = 0xAA;
        img[4096] = 0xBB;
        img[0xFF8] = 0x58;
        img[0x1FF8] = 0x78;
        let mut c = Cart::with_scheme(&img, Scheme::F8).unwrap();
        assert_eq!(c.access(0x1000, 0, false), 0xBB);
        assert_eq!(c.access(0x1FF8, 0, false), 0x58, "a hotspot read answers from the bank it selects");
        assert_eq!(c.access(0x1000, 0, false), 0xAA);
        c.access(0x1FF9, 0x12, true);
        assert_eq!(c.bank(), 1);
    }

    #[test]
    fn superchip_ports() {
        let mut c = Cart::with_scheme(&[0xFF; 16384], Scheme::F6SC).unwrap();
        c.access(0x1005, 0x42, true);
        assert_eq!(c.access(0x1085, 0, false), 0x42);
        assert_eq!(c.access(0x1100, 0, false), 0xFF);
        // a read of the write port stores the bus residue
        c.access(0x1005, 0x10, false);
        assert_eq!(c.access(0x1085, 0, false), 0x10);
    }

    #[test]
    fn two_k_mirrors() {
        let img: Vec<u8> = (0..2048).map(|i| i as u8).collect();
        let mut c = Cart::new(&img).unwrap();
        assert_eq!(c.access(0x1801, 0, false), 1);
        assert_eq!(c.access(0x1FFF, 0, false), 0xFF);
    }

    #[test]
    fn e0_slices() {
        let mut c = Cart::with_scheme(&tagged(8192), Scheme::E0).unwrap();
        assert_eq!(c.access(0x1C00, 0, false), 7, "segment 3 is slice 7");
        c.access(0x1FE2, 0, false);
        c.access(0x1FEB, 0, false);
        assert_eq!(c.access(0x1000, 0, false), 2);
        assert_eq!(c.access(0x1400, 0, false), 3);
    }

    #[test]
    fn tigervision_latches_the_residue_on_a12_rising() {
        let mut c = Cart::with_scheme(&tagged(8192), Scheme::K3F).unwrap();
        c.access(0x3F, 1, true);
        assert_eq!(c.access(0x1000, 1, false), 2, "bank 1 = slices 2-3");
        assert_eq!(c.access(0x1800, 0, false), 6, "upper half fixed to the last 2K");
        c.access(0x7F, 3, true); // A6 set: a TIA mirror, no latch
        assert_eq!(c.access(0x1000, 3, false), 2);
    }

    #[test]
    fn e7_ram_ports() {
        let mut c = Cart::with_scheme(&tagged(16384), Scheme::E7).unwrap();
        c.access(0x1FE7, 0, false);
        c.access(0x1000, 0x55, true);
        assert_eq!(c.access(0x1400, 0, false), 0x55);
        c.access(0x1FE9, 0, false);
        c.access(0x1801, 0x66, true);
        assert_eq!(c.access(0x1901, 0, false), 0x66);
        assert_eq!(c.access(0x1C00, 0, false), 15, "fixed: bank 7's slice 15 at $C00");
        c.access(0x1FE3, 0, false);
        assert_eq!(c.access(0x1000, 0, false), 6);
    }

    #[test]
    fn fa_switches_on_d0() {
        let mut img = tagged(12288);
        img[0xFF9] = 0; // bank 0's $1FF9: D0 = 0
        let mut c = Cart::with_scheme(&img, Scheme::FA).unwrap();
        c.access(0x1FF8, 1, true);
        assert_eq!(c.bank(), 0);
        c.access(0x1FF9, 0, false);
        assert_eq!(c.bank(), 0, "the byte read had D0 = 0");
        c.access(0x1FFA, 0, true);
        assert_eq!(c.bank(), 0);
        c.access(0x1FFA, 1, true);
        assert_eq!(c.bank(), 2);
        c.access(0x1000, 0x77, true);
        assert_eq!(c.access(0x1100, 0, false), 0x77);
    }

    #[test]
    fn fe_latches_d5_the_cycle_after_01fe() {
        let mut c = Cart::with_scheme(&tagged(8192), Scheme::FE).unwrap();
        c.access(0x01FE, 0x12, true);
        c.access(0x1000, 0, false); // the byte read: slice 0's tag 0 (D5 = 0) -> bank 1
        assert_eq!(c.bank(), 1);
        c.access(0x01FE, 0, false);
        c.access(0x01FF, 0xF0, false);
        assert_eq!(c.bank(), 0);
    }

    #[test]
    fn ua_0840_ef_f0() {
        let mut c = Cart::with_scheme(&tagged(8192), Scheme::UA).unwrap();
        c.access(0x240, 0, false);
        assert_eq!(c.bank(), 1);
        c.access(0x220, 0, true);
        assert_eq!(c.bank(), 0);
        let mut c = Cart::with_scheme(&tagged(8192), Scheme::X0840).unwrap();
        c.access(0x840, 0, false);
        assert_eq!(c.bank(), 1);
        c.access(0x800, 0, false);
        assert_eq!(c.bank(), 0);
        let mut c = Cart::with_scheme(&tagged(65536), Scheme::EF).unwrap();
        assert_eq!(c.bank(), 15);
        c.access(0x1FE3, 0, false);
        assert_eq!(c.access(0x1000, 0, false), 12);
        let mut c = Cart::with_scheme(&tagged(65536), Scheme::F0).unwrap();
        for _ in 0..17 {
            c.access(0x1FF0, 0, false);
        }
        assert_eq!(c.bank(), 1);
    }
}
