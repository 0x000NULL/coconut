//! The TIA's colours. A colour register's D7-D4 pick the hue and D3-D1 the luminance (D0 is
//! unused), so there are 128 colours: palette index = register >> 1.
//!
//! The palettes are computed, not copied: the Stella Programmer's Guide says hue 0 is grey and
//! hues 1-15 are fixed phase delays of the colour burst (1 = gold, the burst's own phase, then
//! orange, red, purple, blue, turquoise, green, back to light orange), with eight luminance steps
//! each. Coconut models that as a YUV vector turning a fixed step per hue (see [`ntsc`]); PAL
//! follows the same idea with its own hue order (measured from a real-console capture), and SECAM
//! ignores the hue and shows eight primaries by luminance. The constants are Coconut's own choices; COMPAT "Palettes" records them.

/// Video standards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "savestate", derive(serde::Serialize, serde::Deserialize))]
pub enum TvType {
    #[default]
    Ntsc,
    Pal,
    Secam,
}

/// Luminance 0-7 to Y (0..1).
fn luma(l: usize) -> f64 {
    0.03 + l as f64 * (0.90 / 7.0)
}

/// Y plus a chroma vector at `deg` degrees in the UV plane, as sRGB bytes.
fn yuv(y: f64, deg: f64, sat: f64) -> [u8; 3] {
    let (u, v) = (sat * deg.to_radians().cos(), sat * deg.to_radians().sin());
    let r = y + 1.140 * v;
    let g = y - 0.395 * u - 0.581 * v;
    let b = y + 2.032 * u;
    let c = |x: f64| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    [c(r), c(g), c(b)]
}

/// NTSC: hue 1 (gold) sits at 160 degrees in the UV plane, near the burst, and each hue after it
/// is 25.7 degrees later (360 / 14, so hue 15 comes back near hue 1, as the guide's colour table
/// shows). With that origin the guide's names fall in place: 2 orange, 4 pink, 5 purple, 7-8
/// blue, 10 turquoise, 12 green, 13 yellow-green.
pub fn ntsc() -> [[u8; 3]; 128] {
    let mut p = [[0u8; 3]; 128];
    for (i, c) in p.iter_mut().enumerate() {
        let (hue, lum) = (i >> 3, i & 7);
        *c = if hue == 0 { yuv(luma(lum), 0.0, 0.0) } else { yuv(luma(lum), 160.0 - (hue as f64 - 1.0) * (360.0 / 14.0), 0.21) };
    }
    p
}

/// PAL: hues 0, 1, 14 and 15 are grey. Hues 2-13 come in pairs mirrored about the U axis (PAL's
/// alternating V phase): an even hue sits at 180 - theta degrees and the odd hue after it at
/// 180 + theta, theta growing from 49.5 degrees (hues 2/3: gold and green) by 24.3 a pair to
/// 171 (hues 12/13: violet and blue). Measured from missingno-vcs-tests' real-console capture
/// colors_pal_capture.png (COMPAT "Palettes"); the saturation is NTSC's, not the capture's.
pub fn pal() -> [[u8; 3]; 128] {
    let mut p = [[0u8; 3]; 128];
    for (i, c) in p.iter_mut().enumerate() {
        let (hue, lum) = (i >> 3, i & 7);
        *c = match hue {
            0 | 1 | 14 | 15 => yuv(luma(lum), 0.0, 0.0),
            h => {
                let theta = 49.5 + ((h - 2) / 2) as f64 * 24.3;
                let deg = if h % 2 == 0 { 180.0 - theta } else { 180.0 + theta };
                yuv(luma(lum), deg, 0.21)
            }
        };
    }
    p
}

/// SECAM: eight colours by luminance, whatever the hue, in the order public hardware write-ups
/// give (black, blue, red, magenta, green, cyan, yellow, white): luminance bit 0 is blue, bit 1
/// red and bit 2 green, each fully on or off.
pub fn secam() -> [[u8; 3]; 128] {
    let mut p = [[0u8; 3]; 128];
    for (i, c) in p.iter_mut().enumerate() {
        let l = i & 7;
        let on = |bit: usize| if l >> bit & 1 != 0 { 0xFF } else { 0x00 };
        *c = [on(1), on(2), on(0)];
    }
    p
}

/// The palette for a standard.
pub fn palette(tv: TvType) -> [[u8; 3]; 128] {
    match tv {
        TvType::Ntsc => ntsc(),
        TvType::Pal => pal(),
        TvType::Secam => secam(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greys_and_hue_order() {
        let p = ntsc();
        assert_eq!(p[0], [8, 8, 8]);
        assert!(p[7][0] > 230 && p[7] == [p[7][0]; 3]);
        // Hue 1 (gold): red over green over blue. Hue 8 (blue): blue on top. Hue 12 (green).
        let gold = p[1 << 3 | 4];
        assert!(gold[0] > gold[1] && gold[1] > gold[2]);
        let blue = p[8 << 3 | 4];
        assert!(blue[2] > blue[0] && blue[2] > blue[1]);
        let green = p[12 << 3 | 4];
        assert!(green[1] > green[0] && green[1] > green[2]);
    }

    #[test]
    fn pal_pairs_mirror_and_secam_is_eight_primaries() {
        let p = pal();
        for hue in [0, 1, 14, 15] {
            assert!(p[hue << 3 | 5].iter().all(|&c| c == p[hue << 3 | 5][0]), "hue {hue} is grey");
        }
        // the capture's order: 2 gold/orange, 3 green, 8 magenta, 9 cyan-blue, 13 blue
        let at = |h: usize| p[h << 3 | 4];
        assert!(at(2)[0] > at(2)[2] && at(2)[1] > at(2)[2], "{:?}", at(2));
        assert!(at(3)[1] > at(3)[0] && at(3)[1] > at(3)[2], "{:?}", at(3));
        assert!(at(8)[0] > at(8)[1] && at(8)[2] > at(8)[1], "{:?}", at(8));
        assert!(at(13)[2] > at(13)[0] && at(13)[2] > at(13)[1], "{:?}", at(13));
        let s = secam();
        assert_eq!(
            &s[..8],
            &[[0, 0, 0], [0, 0, 255], [255, 0, 0], [255, 0, 255], [0, 255, 0], [0, 255, 255], [255, 255, 0], [255, 255, 255]]
        );
        assert_eq!(s[0x5B >> 1], s[5], "hue is ignored");
    }
}
