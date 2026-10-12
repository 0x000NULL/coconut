//! Cartridges: the image, its bankswitching scheme, and the scheme's state.
//!
//! The cartridge sees every bus cycle ([`Cart::access`]), not only those with A12 set: several
//! schemes switch banks on accesses below $1000 (Tigervision's `STA $3F`, UA's $0220/$0240,
//! Activision FE's stack-page snoop). Everything is fixed-size after loading: no allocation
//! while running.

mod detect;

pub use detect::detect;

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

    /// The Atari-style schemes: (first hotspot offset in the 4K window, bank count).
    fn atari(self) -> Option<(u16, usize)> {
        match self {
            Scheme::F8 | Scheme::F8SC => Some((0xFF8, 2)),
            Scheme::F6 | Scheme::F6SC => Some((0xFF6, 4)),
            Scheme::F4 | Scheme::F4SC => Some((0xFF4, 8)),
            _ => None,
        }
    }

    fn superchip(self) -> bool {
        matches!(self, Scheme::F8SC | Scheme::F6SC | Scheme::F4SC | Scheme::EFSC)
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

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Cart {
    pub scheme: Scheme,
    /// The image, padded to a whole number of banks.
    #[cfg_attr(feature = "savestate", serde(skip))]
    rom: Vec<u8>,
    /// Offset into `rom` of the 4K bank in the window.
    bank: usize,
    /// Cartridge RAM (Superchip: 128 bytes).
    ram: Vec<u8>,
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
            Scheme::K2 | Scheme::K4 => {
                // Mirror anything up to 4K over the window (a 2K image appears twice).
                let mut r = vec![0; 4096];
                for (i, b) in r.iter_mut().enumerate() {
                    *b = image[i % image.len()];
                }
                r
            }
            s if s.atari().is_some() => image.to_vec(),
            Scheme::Unknown => return Err(CartError::Unknown(image.len())),
            s => return Err(CartError::Unsupported(s)),
        };
        // Atari schemes start in their last bank (where the reset vector sits).
        let bank = scheme.atari().map_or(0, |(_, n)| (n - 1) * 4096);
        let ram = vec![0; if scheme.superchip() { 128 } else { 0 }];
        Ok(Cart { scheme, rom, bank, ram })
    }

    /// The image (padded) for save states: the state skips it, and loading puts it back.
    pub fn rom(&self) -> &[u8] {
        &self.rom
    }

    /// Restores the image after a save state was loaded (states do not carry the ROM).
    pub fn restore_rom(&mut self, from: &Cart) {
        self.rom.clone_from(&from.rom);
    }

    #[inline]
    fn hotspot(&mut self, a: u16) {
        if let Some((first, n)) = self.scheme.atari() {
            let off = a & 0xFFF;
            if off >= first && off < first + n as u16 {
                self.bank = (off - first) as usize * 4096;
            }
        }
    }

    /// One bus cycle: `addr` (13 bits), `data` is the value on the bus for a write, or what the
    /// rest of the machine drove for a read below $1000. Returns the value the cart drives on a
    /// read with A12 set.
    #[inline]
    pub fn access(&mut self, addr: u16, data: u8, write: bool) -> u8 {
        if addr & 0x1000 == 0 {
            return data;
        }
        let off = (addr & 0xFFF) as usize;
        let mut v = data;
        if !self.ram.is_empty() && off < 0x100 {
            // Superchip: write port $1000-$107F, read port $1080-$10FF. A read of the write port
            // writes whatever is on the bus (the cart cannot tell the access is a read).
            if off < 0x80 {
                self.ram[off] = data;
            } else if !write {
                v = self.ram[off & 0x7F];
            }
        } else if !write {
            v = self.rom[self.bank + off];
        }
        self.hotspot(addr);
        v
    }

    /// The value at `addr` (A12 set) without side effects.
    pub fn peek(&self, addr: u16) -> u8 {
        let off = (addr & 0xFFF) as usize;
        if !self.ram.is_empty() && (0x80..0x100).contains(&off) {
            return self.ram[off & 0x7F];
        }
        self.rom[self.bank + off]
    }

    /// The bank in the window (debugger, tests).
    pub fn bank(&self) -> usize {
        self.bank / 4096
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f8_starts_in_the_last_bank_and_switches_on_any_access() {
        let mut img = vec![0u8; 8192];
        img[0] = 0xAA;
        img[4096] = 0xBB;
        let mut c = Cart::with_scheme(&img, Scheme::F8).unwrap();
        assert_eq!(c.access(0x1000, 0, false), 0xBB);
        c.access(0x1FF8, 0, false);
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
    }

    #[test]
    fn two_k_mirrors() {
        let img: Vec<u8> = (0..2048).map(|i| i as u8).collect();
        let mut c = Cart::new(&img).unwrap();
        assert_eq!(c.access(0x1801, 0, false), 1);
        assert_eq!(c.access(0x1FFF, 0, false), 0xFF);
    }
}
