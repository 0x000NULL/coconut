//! The Coconut mark, name and icons (`docs/branding/`), and the line drawings
//! (`coconut-frontend/assets/drawings/`: the television of the Library, the joystick and switch
//! strip of Settings › Controls, the grease-pencil ring sized for the frontend's 256x192
//! picture). The mark is a `ui::mark` sprite: `assets/coconut-sprite-16.svg` is
//! `docs/branding/logo/coconut-mark.svg` (the 16 x 16 sprite itself, Cream / Shade / Ink / Red),
//! only ever shown at whole-number scales; the icons are embedded for the window
//! (`icon::install`) and the exe (`build.rs`).
//!
//! `docs/branding/README.txt`: woodgrain outside, red only where it sprouts; whole-number
//! scales, never smoothed; the mark shows only where no game is (the app icon, the empty
//! library), never over a game picture.

#![allow(dead_code)]

pub use crate::ui::mark::{SPRITE, Sprite, parse_mark};
use std::sync::OnceLock;

pub const NAME: &str = "Coconut";
pub const WORDMARK: &str = "COCONUT";
pub const SERIES: &str = "Fruit Basket · No. 22";
/// The number in the pause panel's head (Silkscreen there).
pub const NUMBER: &str = "No.22";

pub const MARK_SVG: &str = include_str!("../assets/coconut-sprite-16.svg");
pub const MARK_NIGHT_SVG: &str = include_str!("../assets/coconut-sprite-16-night.svg");
/// `coconut.ico`: 16 to 256 px entries.
pub const ICO: &[u8] = include_bytes!("../../docs/branding/icons/coconut.ico");
pub const ICON_48_PNG: &[u8] = include_bytes!("../../docs/branding/icons/png/coconut-icon-48.png");
pub const ICON_128_PNG: &[u8] = include_bytes!("../../docs/branding/icons/png/coconut-icon-128.png");

/// The window icon (`icon::install`).
pub const ICON: crate::icon::Icon =
    crate::icon::Icon { ico: ICO, ico_name: "coconut.ico", pngs: &[ICON_48_PNG, ICON_128_PNG], sprite: mark };

/// The joystick and switch strip for the Settings Controls page, and the Library's television.
pub const CONTROLLER_CONTROLS: &str = include_str!("../assets/drawings/controller-controls.svg");
pub const TV_LIBRARY: &str = include_str!("../assets/drawings/tv-library.svg");
/// The Save states selection ring for a 256x192 frame, and its centre.
pub const PENCIL_RING: &str = include_str!("../assets/drawings/pencil-ring.svg");
pub const PENCIL_RING_CENTRE: (f32, f32) = (160.0, 142.0);

/// Where the Library's television shows the picture and where the game's case stands.
pub const TV_PICTURE: (f32, f32) = (24.0, 72.0);
pub const TV_CASE: (f32, f32) = (77.0, 0.0);
/// Where the Library's television puts the Play and the Eject keycaps (beside its knobs).
pub const TV_KEYS: [(f32, f32); 2] = [(362.0, 101.0), (362.0, 155.0)];

/// The paper mark, parsed once.
pub fn mark() -> &'static Sprite {
    static MARK: OnceLock<Sprite> = OnceLock::new();
    MARK.get_or_init(|| parse_mark(MARK_SVG))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::drawings::{self, Geometry};
    use crate::ui::mark::Px;
    use crate::ui::tokens::{PAPER, hex};

    #[test]
    fn the_sprite_is_the_branding_mark_with_its_sprout() {
        let m = mark();
        assert!(m.count(Px::Ink) > 30, "the husk's outline");
        assert!(m.count(Px::Cream) > 20, "the meat");
        assert!(m.count(Px::Shade) > 5, "the shading");
        // red only where it sprouts: two cells side by side, in the middle
        assert_eq!(m.count(Px::Red), 2);
        assert_eq!((m.at(7, 8), m.at(8, 8)), (Px::Red, Px::Red));
        assert_eq!(MARK_SVG, include_str!("../../docs/branding/logo/coconut-mark.svg"), "the branding file itself");
    }

    #[test]
    fn night_mark_keeps_the_sprout() {
        let day = mark();
        let night = parse_mark(MARK_NIGHT_SVG);
        for i in 0..SPRITE * SPRITE {
            if day.px[i] == Px::Red {
                assert_eq!(night.px[i], Px::Red, "cell {i}");
            }
            if day.px[i] == Px::Ink {
                assert_eq!(night.px[i], Px::Ink, "the outline, cream on ink");
            }
        }
        assert_eq!(night.count(Px::Cream), 0, "the night body is clear");
        let tex = crate::pixels::mark_night(day);
        assert_eq!(tex.iter().filter(|t| **t == crate::pixels::RED).count(), day.count(Px::Red));
    }

    #[test]
    fn icon_bytes_are_an_ico_of_pngs() {
        assert_eq!(&ICO[0..4], &[0, 0, 1, 0]);
        let n = u16::from_le_bytes([ICO[4], ICO[5]]) as usize;
        assert!(n >= 4, "{n} entries");
        assert_eq!(&ICON_48_PNG[..4], b"\x89PNG");
        assert_eq!(&ICON_128_PNG[..4], b"\x89PNG");
        let buf = crate::icon::net_wm_icon(&ICON);
        assert_eq!((buf[0], buf[1]), (48, 48));
        let next = 2 + 48 * 48;
        assert_eq!((buf[next], buf[next + 1]), (128, 128));
    }

    #[test]
    fn controller_drawing_parses() {
        let d = drawings::parse(CONTROLLER_CONTROLS);
        assert_eq!((d.width, d.height), (504.0, 300.0));
        let dots: Vec<(f32, f32)> = d
            .shapes
            .iter()
            .filter(|s| s.fill == Some(hex(0xC8322A)))
            .map(|s| match s.geom {
                Geometry::Circle { cx, cy, .. } if s.stroke.is_none() => (cx, cy),
                _ => panic!("a dot is a filled circle"),
            })
            .collect();
        assert_eq!(dots.len(), 7, "the joystick, fire (twice), Select, Reset, both difficulties");
        // every dot starts a leader, and every leader ends on a callout line (x 126 or 378)
        for (cx, cy) in dots {
            let leader = d.shapes.iter().find_map(|s| match &s.geom {
                Geometry::Path(segs) if matches!(segs.first(), Some(drawings::Seg::Move(x, y)) if *x == cx && *y == cy) => {
                    Some(segs.clone())
                }
                _ => None,
            });
            let segs = leader.unwrap_or_else(|| panic!("a leader from ({cx}, {cy})"));
            let Some(drawings::Seg::Line(ex, _)) = segs.last() else { panic!("a straight leader") };
            assert!(*ex == 126.0 || *ex == 378.0, "ends at {ex}");
        }
        let base = d.shapes.iter().find(|s| matches!(s.geom, Geometry::Rect { w, .. } if w == 100.0) && s.fill == Some(PAPER.bg));
        assert!(base.is_some(), "the joystick's base");
    }

    #[test]
    fn tv_drawing_parses_and_holds_the_picture() {
        let d = drawings::parse(TV_LIBRARY);
        assert_eq!((d.width, d.height), (436.0, 288.0));
        let ring = d.shapes.iter().find(|s| s.stroke == Some(hex(0xC8322A))).expect("the selection ring");
        assert_eq!(ring.stroke_width, 3.0);
        // the bezel surrounds the 256x192 picture, the set hides the case below y=56
        let Geometry::Rect { x, y, w, h, .. } = d.shapes[1].geom else { panic!("bezel") };
        let (px, py) = TV_PICTURE;
        assert!(x < px && y < py && x + w > px + 256.0 && y + h > py + 192.0);
        let Geometry::Rect { x: bx, y: by, w: bw, .. } = d.shapes[0].geom else { panic!("the set") };
        let (cx, _) = TV_CASE;
        assert!(by == 56.0 && bx < cx && bx + bw > cx + 150.0);
        let r = drawings::parse(PENCIL_RING);
        assert_eq!(r.shapes.len(), 1);
        assert_eq!(r.shapes[0].stroke_width, 3.5);
    }

    #[test]
    fn drawings_render() {
        use crate::ui::{Canvas, Fonts};
        let mut c = Canvas::new(520, 380, Fonts::new());
        c.clear(PAPER.bg);
        for svg in [CONTROLLER_CONTROLS, TV_LIBRARY, PENCIL_RING] {
            c.drawing(&drawings::parse(svg), 0.0, 0.0);
        }
        let ink = (0..520).flat_map(|x| (0..380).map(move |y| (x, y))).filter(|&(x, y)| c.pixel(x, y) != PAPER.bg).count();
        assert!(ink > 1000);
    }
}
