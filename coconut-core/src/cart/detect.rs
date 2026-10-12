//! Bankswitch detection from the image's size and byte signatures.
//!
//! Written from the public bankswitching write-ups (Kevin Horton's "bankswitching methods" and the
//! AtariAge hardware posts recorded in docs/CLEAN-ROOM.md): each scheme is recognised by its size
//! and by the instructions a game must contain to reach the scheme's hotspots (a store to $3F for
//! Tigervision, a read of $1FE0-$1FF7 for Parker Bros, and so on). Where two schemes look alike and no
//! signature tells them apart, a sha1 override table (none needed yet) decides, each entry with a
//! COMPAT note.

use super::Scheme;

/// Counts the occurrences of `pat` in `rom` (overlapping matches included).
fn count(rom: &[u8], pat: &[u8]) -> usize {
    rom.windows(pat.len()).filter(|w| *w == pat).count()
}

/// True when any of `pats` occurs at least `min` times in `rom`.
fn any(rom: &[u8], pats: &[&[u8]], min: usize) -> bool {
    pats.iter().any(|p| count(rom, p) >= min)
}

/// Superchip carts keep 128 bytes of RAM over the first 256 bytes of every 4K bank (write port
/// $1000-$107F, read port $1080-$10FF), so those bytes are unused in the image: every bank's first
/// 256 bytes hold one repeated value.
fn has_superchip(rom: &[u8]) -> bool {
    rom.chunks(4096).all(|bank| bank.len() >= 256 && bank[..256].iter().all(|&b| b == bank[0]))
}

/// Tigervision: `STA $3F` (85 3F) switches the 2K bank at $1000.
fn is_3f(rom: &[u8]) -> bool {
    count(rom, &[0x85, 0x3F]) >= 2
}

/// Tigervision 3E (3F plus 32K of RAM selected by `STA $3E`): stores to both $3E and $3F.
fn is_3e(rom: &[u8]) -> bool {
    count(rom, &[0x85, 0x3E]) >= 1 && count(rom, &[0x85, 0x3F]) >= 1
}

/// Parker Bros E0: reads or writes of the eight 1K-slice hotspots $1FE0-$1FF7.
fn is_e0(rom: &[u8]) -> bool {
    let pats: &[&[u8]] = &[
        &[0x8D, 0xE0, 0x1F], // STA $1FE0
        &[0x8D, 0xE0, 0x5F], // STA $5FE0
        &[0x8D, 0xE9, 0xFF], // STA $FFE9
        &[0x0C, 0xE0, 0x1F], // NOP $1FE0
        &[0xAD, 0xE0, 0x1F], // LDA $1FE0
        &[0xAD, 0xE9, 0xFF], // LDA $FFE9
        &[0xAD, 0xED, 0xFF], // LDA $FFED
        &[0xAD, 0xF3, 0xBF], // LDA $BFF3
    ];
    any(rom, pats, 1)
}

/// M-Network E7: reads of the bank hotspots $1FE0-$1FE7 and the RAM bank ones $1FE8-$1FEB.
fn is_e7(rom: &[u8]) -> bool {
    let pats: &[&[u8]] = &[
        &[0xAD, 0xE2, 0xFF], // LDA $FFE2
        &[0xAD, 0xE5, 0xFF], // LDA $FFE5
        &[0xAD, 0xE5, 0x1F], // LDA $1FE5
        &[0xAD, 0xE7, 0x1F], // LDA $1FE7
        &[0x0C, 0xE7, 0x1F], // NOP $1FE7
        &[0x8D, 0xE7, 0xFF], // STA $FFE7
        &[0x8D, 0xE7, 0x1F], // STA $1FE7
    ];
    any(rom, pats, 1)
}

/// Activision FE: the bank follows bit 5 of the high byte of the address a JSR or RTS fetches
/// from the stack page ($01FE/$01FF). Recognised by the call sequences the Activision 8K titles
/// open their bank-crossing routines with.
fn is_fe(rom: &[u8]) -> bool {
    let pats: &[&[u8]] = &[
        &[0x20, 0x00, 0xD0, 0xC6, 0xC5], // JSR $D000; DEC $C5
        &[0x20, 0xC3, 0xF8, 0xA5, 0x82], // JSR $F8C3; LDA $82
        &[0xD0, 0xFB, 0x20, 0x73, 0xFE], // BNE *-3; JSR $FE73
        &[0x20, 0x00, 0xF0, 0x84, 0xD6], // JSR $F000; STY $D6
    ];
    any(rom, pats, 1)
}

/// UA (UA Ltd): accesses to $0220 / $0240 pick the 4K bank.
fn is_ua(rom: &[u8]) -> bool {
    let pats: &[&[u8]] = &[
        &[0x8D, 0x40, 0x02], // STA $240
        &[0xAD, 0x40, 0x02], // LDA $240
        &[0xBD, 0x1F, 0x02], // LDA $21F,X
    ];
    any(rom, pats, 1)
}

/// 0840 (Econobank): accesses to $0800 / $0840 pick the 4K bank.
fn is_0840(rom: &[u8]) -> bool {
    let pats: &[&[u8]] = &[
        &[0xAD, 0x00, 0x08], // LDA $0800
        &[0xAD, 0x40, 0x08], // LDA $0840
        &[0x2C, 0x00, 0x08], // BIT $0800
    ];
    any(rom, pats, 1)
}

/// EF (Paul Slocum's 64K): an absolute NOP, BIT, LDA or STA of a hotspot $1FE0-$1FEF (or its
/// $FFE0 mirror). F0 has one hotspot, $1FF0, so it never touches these.
fn is_ef(rom: &[u8]) -> bool {
    rom.windows(3).any(|w| matches!(w[0], 0x0C | 0x2C | 0xAD | 0x8D) && (0xE0..=0xEF).contains(&w[1]) && matches!(w[2], 0x1F | 0xFF))
}

/// The scheme for an image, by size and signature.
pub fn detect(rom: &[u8]) -> Scheme {
    let sc = has_superchip(rom);
    match rom.len() {
        0..=2048 => Scheme::K2,
        // A few prototypes and homebrew are 3K or odd sizes under 4K; mirror them like 4K.
        2049..=4096 => Scheme::K4,
        8192 => {
            if is_3e(rom) {
                Scheme::K3E
            } else if is_3f(rom) {
                Scheme::K3F
            } else if is_e0(rom) {
                Scheme::E0
            } else if is_fe(rom) {
                Scheme::FE
            } else if is_ua(rom) {
                Scheme::UA
            } else if is_0840(rom) {
                Scheme::X0840
            } else if sc {
                Scheme::F8SC
            } else {
                Scheme::F8
            }
        }
        // Pitfall II: 8K of program, 2K of display data, and (in most dumps) 255 bytes of the
        // DPC's sound/random table area.
        10240..=10496 => Scheme::DPC,
        12288 => Scheme::FA,
        16384 => {
            if is_e7(rom) {
                Scheme::E7
            } else if is_3e(rom) {
                Scheme::K3E
            } else if is_3f(rom) {
                Scheme::K3F
            } else if sc {
                Scheme::F6SC
            } else {
                Scheme::F6
            }
        }
        32768 => {
            if is_3e(rom) {
                Scheme::K3E
            } else if is_3f(rom) {
                Scheme::K3F
            } else if sc {
                Scheme::F4SC
            } else {
                Scheme::F4
            }
        }
        65536 => {
            if is_3e(rom) {
                Scheme::K3E
            } else if is_3f(rom) {
                Scheme::K3F
            } else if is_ef(rom) {
                if sc { Scheme::EFSC } else { Scheme::EF }
            } else {
                Scheme::F0
            }
        }
        n if n % 2048 == 0 && is_3e(rom) => Scheme::K3E,
        n if n % 2048 == 0 && is_3f(rom) => Scheme::K3F,
        _ => Scheme::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(len: usize, fill: u8) -> Vec<u8> {
        // A non-uniform body so the Superchip check does not fire by accident.
        (0..len).map(|i| if i % 4096 < 256 { (i % 251) as u8 } else { fill }).collect()
    }

    fn with(mut rom: Vec<u8>, at: usize, pat: &[u8]) -> Vec<u8> {
        rom[at..at + pat.len()].copy_from_slice(pat);
        rom
    }

    #[test]
    fn sizes() {
        assert_eq!(detect(&image(2048, 0)), Scheme::K2);
        assert_eq!(detect(&image(4096, 0)), Scheme::K4);
        assert_eq!(detect(&image(8192, 0)), Scheme::F8);
        assert_eq!(detect(&image(10495, 0)), Scheme::DPC);
        assert_eq!(detect(&image(12288, 0)), Scheme::FA);
        assert_eq!(detect(&image(16384, 0)), Scheme::F6);
        assert_eq!(detect(&image(32768, 0)), Scheme::F4);
        assert_eq!(detect(&image(65536, 0)), Scheme::F0);
        assert_eq!(detect(&image(5000, 0)), Scheme::Unknown);
    }

    #[test]
    fn signatures() {
        assert_eq!(detect(&with(image(8192, 0), 300, &[0x8D, 0xE0, 0x1F])), Scheme::E0);
        let tiger = with(with(image(8192, 0), 300, &[0x85, 0x3F]), 900, &[0x85, 0x3F]);
        assert_eq!(detect(&tiger), Scheme::K3F);
        assert_eq!(detect(&with(image(8192, 0), 300, &[0x20, 0x00, 0xD0, 0xC6, 0xC5])), Scheme::FE);
        assert_eq!(detect(&with(image(8192, 0), 300, &[0x8D, 0x40, 0x02])), Scheme::UA);
        assert_eq!(detect(&with(image(8192, 0), 300, &[0xAD, 0x00, 0x08])), Scheme::X0840);
        assert_eq!(detect(&with(image(16384, 0), 300, &[0xAD, 0xE5, 0xFF])), Scheme::E7);
        assert_eq!(detect(&with(image(65536, 0), 300, &[0xAD, 0xE0, 0x1F])), Scheme::EF);
        assert_eq!(detect(&with(with(image(32768, 0), 300, &[0x85, 0x3E]), 900, &[0x85, 0x3F])), Scheme::K3E);
    }

    #[test]
    fn superchip() {
        let sc: Vec<u8> = (0..16384).map(|i| if i % 4096 < 256 { 0xFF } else { (i % 7) as u8 }).collect();
        assert_eq!(detect(&sc), Scheme::F6SC);
        assert_eq!(detect(&sc[..8192]), Scheme::F8SC);
    }
}
