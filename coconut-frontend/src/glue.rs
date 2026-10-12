//! How `coconut_core` plugs into the generic frontend traits: [`Console`] (the machine plus the
//! host's joystick and console switches, and the picture), the slot traits through [`Machine`],
//! and the library's [`VcsPlatform`].
//!
//! The core's frame runs from one VSYNC to the next, VBLANK and overscan included (262 lines on
//! NTSC). The game window shows a fixed window of it, [`visible`] lines from the VSYNC, so a game
//! with an odd line count keeps a steady picture: NTSC lines 33-238 (the Stella guide's 192
//! picture lines start 40 lines after the VSYNC, so seven lines of margin either side), PAL
//! 37-286. The window's 160 columns shown at 4:3 are the documented pixel aspect: a TIA pixel is
//! one colour clock (3.58 MHz) wide, about 12/7 of a line's height, and 160 x 12/7 is 4/3 of 206
//! lines. Slot pictures, thumbnails and the library work on a fixed 4:3 copy, 256x192 BGR555
//! ([`Console::picture`]).
//!
//! The 2600 has no save RAM (the Superchip's RAM is volatile), so there is no save file: only
//! the save states (`CCNT`) and the resume point.

use crate::library::{Art, Platform, RomInfo};
use crate::slots::{SlotFormat, Snapshot};
use anyhow::{Context, Result};
use coconut_core::{Atari, Switches, TvType};
use std::path::{Path, PathBuf};

/// The fixed picture of the frontend (slots, library art, thumbnails): 4:3.
pub const PIC_W: usize = 256;
pub const PIC_H: usize = 192;

/// coconut-core's save-state format. `Atari::save_state` is bincode of the machine with no
/// version field of its own, so the frontend's slot header carries this number: raise it
/// whenever coconut-core's state layout changes, so older slots are listed as an older version,
/// not loaded.
pub const STATE_VERSION: u32 = 3;

/// Coconut's slot files: `CCNT`, [`STATE_VERSION`], a 256x192 BGR555 picture.
pub const VCS_SLOTS: SlotFormat =
    SlotFormat { magic: *b"CCNT", core_version: STATE_VERSION, emulator: env!("CARGO_PKG_VERSION"), frame_w: PIC_W, frame_h: PIC_H };

/// Where a session that quits mid-game keeps its place (`<rom>.s9.state`): past the eight
/// slots, so the slot lists never show it.
pub const RESUME_SLOT: u8 = 9;

/// The library's only system tag.
pub const SYSTEM_VCS: &str = "a2600";

/// The lines of the frame the window shows: the first (counted from the VSYNC) and how many.
pub fn visible(tv: TvType) -> (usize, usize) {
    match tv {
        TvType::Ntsc => (33, 206),
        TvType::Pal | TvType::Secam => (37, 250),
    }
}

/// 0RGB -> BGR555 (the top 5 of each 8 bits).
pub fn bgr555(p: u32) -> u16 {
    (((p >> 19) & 31) | ((p >> 11) & 31) << 5 | ((p >> 3) & 31) << 10) as u16
}

/// The console's switches as the host holds them. GAME RESET and GAME SELECT are momentary
/// (held while their button is); the difficulty and TV TYPE switches stay where they are set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Panel {
    /// TV TYPE at B/W (else colour).
    pub bw: bool,
    /// Left and right difficulty at A (pro); B (novice) when clear.
    pub left_a: bool,
    pub right_a: bool,
    /// Frames GAME RESET / GAME SELECT stay held after a click on the panel (a short press).
    pub reset_frames: u8,
    pub select_frames: u8,
}

/// Frames a click on the panel's Reset or Select holds the switch: about a tenth of a second,
/// longer than any game's debounce.
pub const PANEL_PRESS_FRAMES: u8 = 6;

/// A game in the frontend: the machine, the cartridge it plays, the host's inputs for it (the
/// joystick and the console switches, re-applied after every reset and state load, CORE-ABI's
/// rule (d)) and its last picture.
pub struct Console {
    pub atari: Atari,
    /// The cartridge image (its own bytes, unzipped).
    image: Vec<u8>,
    pub rom: PathBuf,
    /// The host's input mask (`input::VCS_BUTTONS` bits).
    buttons: u16,
    pub panel: Panel,
    /// The last frame's visible window, 0RGB, `FRAME_W` x `frame_h`.
    frame: Vec<u32>,
    frame_h: usize,
    rgba: Vec<u8>,
    /// Paddle mode (the game polls the paddle ports; `PADDLE_POLLS`): the host's left/right turn
    /// paddle 0, its fire is the paddle's button. `paddle` is the knob (0 = fully clockwise,
    /// `PADDLE_MAX` fully anticlockwise) and `axis` the stick's X (-32768..32767, 0 centred).
    paddles: bool,
    paddle: u16,
    axis: i16,
}

/// INPT0-3 reads in one frame that mark a paddle game: a paddle kernel reads its pot every line
/// (Kaboom!: about 180 a frame), a joystick game at most a handful.
pub const PADDLE_POLLS: u32 = 64;
/// The knob's turn per frame under the keys or the d-pad (a full turn in about a second).
pub const PADDLE_STEP: u16 = coconut_core::PADDLE_MAX / 60;
/// The stick's X below this (of 32767) leaves the knob where the keys put it.
pub const PADDLE_DEADZONE: i16 = 4000;

/// The window's width: the TIA's 160 pixels.
pub const FRAME_W: usize = coconut_core::tia::WIDTH;

impl Console {
    pub fn new(atari: Atari, image: Vec<u8>, rom: &Path) -> Console {
        let mut c = Console {
            atari,
            image,
            rom: rom.to_path_buf(),
            buttons: 0,
            panel: Panel::default(),
            frame: Vec::new(),
            frame_h: 0,
            rgba: Vec::new(),
            paddles: false,
            paddle: coconut_core::PADDLE_MAX / 2,
            axis: 0,
        };
        c.apply_inputs();
        c.refresh();
        c
    }

    /// Opens a cartridge image (.a26, .bin, or a .zip holding one) and powers on.
    pub fn open(rom: &Path) -> Result<Console> {
        let image = coconut_test::load_rom(rom)?;
        let atari = Atari::from_image(&image).map_err(|e| anyhow::anyhow!("{}: {e}", rom.display()))?;
        Ok(Console::new(atari, image, rom))
    }

    pub fn run_frame(&mut self) {
        self.turn_paddle();
        self.apply_inputs();
        self.atari.bus.pot_reads = 0;
        self.atari.run_frame();
        if !self.paddles && self.atari.bus.pot_reads >= PADDLE_POLLS {
            self.paddles = true;
        }
        self.panel.reset_frames = self.panel.reset_frames.saturating_sub(1);
        self.panel.select_frames = self.panel.select_frames.saturating_sub(1);
        // a press that has run out lets go before the next frame
        self.apply_inputs();
        self.refresh();
    }

    /// Paddle mode: whether the game reads paddles (found from its polling; it stays on for the
    /// cartridge).
    pub fn paddles(&self) -> bool {
        self.paddles
    }

    /// The stick's X for paddle 0 (`axis`).
    pub fn set_axis(&mut self, x: i16) {
        self.axis = x;
    }

    /// One frame of the knob: the stick, when pushed, sets it outright (right = clockwise);
    /// otherwise left / right turn it.
    fn turn_paddle(&mut self) {
        use crate::input::{LEFT, RIGHT};
        let max = coconut_core::PADDLE_MAX as i32;
        let x = self.axis as i32;
        let p = if x.abs() >= PADDLE_DEADZONE as i32 {
            max / 2 - x * (max / 2) / 32767
        } else {
            let step = PADDLE_STEP as i32;
            let b = self.buttons;
            self.paddle as i32 + if b & LEFT != 0 { step } else { 0 } - if b & RIGHT != 0 { step } else { 0 }
        };
        self.paddle = p.clamp(0, max) as u16;
    }

    /// Hands the host's joystick (or paddle) and switches to the machine.
    fn apply_inputs(&mut self) {
        use crate::input::{B, FIRE_A, RESET, SELECT};
        let b = self.buttons;
        let mut joy = 0;
        if self.paddles {
            // Paddle 0's button is the left port's RIGHT line (SWCHA D7).
            self.atari.set_paddle(0, Some(self.paddle));
            if b & (FIRE_A | B) != 0 {
                joy |= coconut_core::joy::RIGHT;
            }
        }
        for (bit, j) in [
            (crate::input::UP, coconut_core::joy::UP),
            (crate::input::DOWN, coconut_core::joy::DOWN),
            (crate::input::LEFT, coconut_core::joy::LEFT),
            (crate::input::RIGHT, coconut_core::joy::RIGHT),
        ] {
            if b & bit != 0 && !self.paddles {
                joy |= j;
            }
        }
        if b & (FIRE_A | B) != 0 && !self.paddles {
            joy |= coconut_core::joy::FIRE;
        }
        self.atari.set_joystick(0, joy);
        let p = &self.panel;
        self.atari.set_switches(Switches {
            reset: b & RESET != 0 || p.reset_frames > 0,
            select: b & SELECT != 0 || p.select_frames > 0,
            color: !p.bw,
            left_a: p.left_a,
            right_a: p.right_a,
        });
    }

    /// The visible window of the last frame, from the core's palette.
    pub fn refresh(&mut self) {
        self.rgba.clear();
        self.atari.frame_rgba(&mut self.rgba);
        let (top, lines) = visible(self.atari.tv);
        let have = self.rgba.len() / 4 / FRAME_W;
        self.frame.clear();
        for y in top..top + lines {
            if y < have {
                let row = &self.rgba[y * FRAME_W * 4..(y + 1) * FRAME_W * 4];
                self.frame.extend(row.as_chunks::<4>().0.iter().map(|p| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32));
            } else {
                // a short frame (a game mid-switch, or the power-on frame): black below it
                self.frame.extend(std::iter::repeat_n(0, FRAME_W));
            }
        }
        self.frame_h = lines;
    }

    /// The sound made since the last call, 44.1 kHz stereo, appended to `out`.
    pub fn drain_audio(&mut self, out: &mut Vec<[i16; 2]>) {
        self.atari.drain_audio(out);
    }

    /// The buttons held (`input::VCS_BUTTONS` bits).
    pub fn set_buttons(&mut self, mask: u16) {
        self.buttons = mask & crate::input::ALL;
        self.apply_inputs();
    }

    /// The switch panel (TV TYPE, difficulties, a press of RESET or SELECT).
    pub fn set_panel(&mut self, panel: Panel) {
        self.panel = panel;
        self.apply_inputs();
    }

    /// Power cycle: the same cartridge powered on afresh; the host's inputs and switch positions
    /// stay.
    pub fn reset(&mut self) -> Result<()> {
        let mut atari = Atari::from_image(&self.image).map_err(|e| anyhow::anyhow!("{e}"))?;
        atari.set_tv(self.atari.tv);
        self.atari = atari;
        self.apply_inputs();
        self.refresh();
        Ok(())
    }

    pub fn frame_count(&self) -> u64 {
        self.atari.frame_count()
    }

    pub fn save_state(&self) -> Vec<u8> {
        self.atari.save_state()
    }

    /// Load a state (the machine is untouched on failure); the host's inputs are re-applied and
    /// the picture is the state's.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        self.load_state_keep_picture(data)?;
        self.refresh();
        Ok(())
    }

    /// [`Console::load_state`] without taking the state's picture (run-ahead shows the later one).
    pub fn load_state_keep_picture(&mut self, data: &[u8]) -> Result<(), String> {
        self.atari.load_state(data)?;
        self.apply_inputs();
        Ok(())
    }

    /// The visible window of the last frame: 0RGB, 160 wide.
    pub fn frame(&self) -> (&[u32], usize, usize) {
        (&self.frame, FRAME_W, self.frame_h)
    }

    /// The frontend's picture: the window filled into 256x192, 0RGB.
    pub fn picture_0rgb(&self) -> Vec<u32> {
        fit_4_3(&self.frame, FRAME_W, self.frame_h)
    }

    /// The frontend's picture as BGR555 (slot files).
    pub fn picture(&self) -> Vec<u16> {
        self.picture_0rgb().into_iter().map(bgr555).collect()
    }

    /// The frontend's picture as packed RGB8 (the launcher's slot `.png`, title captures).
    pub fn picture_rgb(&self) -> Vec<u8> {
        self.picture_0rgb().into_iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, p as u8]).collect()
    }

    /// The bankswitching scheme (`F8`, `4K` ...): the library's code column.
    pub fn code(&self) -> String {
        self.atari.bus.cart.scheme.name().to_string()
    }

    /// The emulated frame rate of the machine's TV standard.
    pub fn fps(&self) -> f64 {
        crate::config::fps(self.atari.tv)
    }
}

/// `fw` x `fh` 0RGB -> 256x192 0RGB, each dot the box average of the source dots under it (or
/// the nearest one, where the source is smaller).
pub fn fit_4_3(src: &[u32], fw: usize, fh: usize) -> Vec<u32> {
    let mut out = vec![0u32; PIC_W * PIC_H];
    if fw == 0 || fh == 0 || src.len() < fw * fh {
        return out;
    }
    for y in 0..PIC_H {
        let (y0, y1) = (y * fh / PIC_H, ((y + 1) * fh / PIC_H).max(y * fh / PIC_H + 1));
        for x in 0..PIC_W {
            let (x0, x1) = (x * fw / PIC_W, ((x + 1) * fw / PIC_W).max(x * fw / PIC_W + 1));
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for sy in y0..y1.min(fh) {
                for &p in &src[sy * fw + x0..sy * fw + x1.min(fw)] {
                    r += p >> 16 & 0xFF;
                    g += p >> 8 & 0xFF;
                    b += p & 0xFF;
                    n += 1;
                }
            }
            let n = n.max(1);
            out[y * PIC_W + x] = ((r + n / 2) / n) << 16 | ((g + n / 2) / n) << 8 | ((b + n / 2) / n);
        }
    }
    out
}

/// A running machine as the generic slot code sees it (the traits are foreign, so a local
/// wrapper carries the impls).
pub struct Machine<'a> {
    pub c: &'a mut Console,
    /// The picture as BGR555, made when `Snapshot::picture` first asks for it.
    picture: std::cell::OnceCell<Vec<u16>>,
}

impl<'a> Machine<'a> {
    pub fn new(c: &'a mut Console) -> Self {
        Machine { c, picture: std::cell::OnceCell::new() }
    }
}

impl Snapshot for Machine<'_> {
    fn save_state(&self) -> Vec<u8> {
        self.c.save_state()
    }
    fn load_state(&mut self, body: &[u8]) -> Result<(), String> {
        self.c.load_state(body)
    }
    fn frame_count(&self) -> u64 {
        self.c.frame_count()
    }
    fn picture(&self) -> &[u16] {
        self.picture.get_or_init(|| self.c.picture())
    }
    /// The slot's `.png` for the Fruit Basket launcher: the 4:3 picture.
    fn picture_rgb(&self) -> Option<Vec<u8>> {
        Some(self.c.picture_rgb())
    }
}

/// The slots of `rom`.
pub fn scan_slots(rom: &Path) -> crate::slots::SlotSet {
    VCS_SLOTS.scan(rom)
}

/// The library's save id: no 2600 cartridge keeps a save.
pub fn save_kind() -> String {
    "none".to_string()
}

/// Longer save name for the library details row.
pub fn save_name(_save: &str) -> &'static str {
    "no save"
}

/// The system on a case's label.
pub fn system_tag() -> &'static str {
    "2600"
}

/// Frames a title capture runs (10 s of game time: past the power-on, into most attract modes).
pub const CAPTURE_FRAMES: u32 = 600;

/// The library's view of the 2600: `.a26`, `.bin` and `.zip` images, the bankswitching scheme,
/// slot pictures, and title captures run headless.
pub struct VcsPlatform;

/// A 256x192 BGR555 picture as art.
pub fn art_from_frame(fb: &[u16]) -> Art {
    Art::new(PIC_W, PIC_H, crate::pixels::bgr555_frame_rgb(&fb[..PIC_W * PIC_H]))
}

impl Platform for VcsPlatform {
    fn extensions(&self) -> &'static [&'static str] {
        &["a26", "bin", "zip"]
    }

    fn probe(&self, path: &Path) -> RomInfo {
        self.probe_system(path).0
    }

    /// The image's scheme, tagged [`SYSTEM_VCS`]; an image that does not load has no tag.
    fn probe_system(&self, path: &Path) -> (RomInfo, String) {
        let rom_len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let loaded =
            coconut_test::load_rom(path).and_then(|img| Atari::from_image(&img).map_err(|e| anyhow::anyhow!("{e}")).map(|a| (img, a)));
        match loaded {
            Ok((img, a)) => {
                let info = RomInfo {
                    rom_len: img.len() as u64,
                    code: a.bus.cart.scheme.name().to_string(),
                    version: 0,
                    save: save_kind(),
                    header_title: String::new(),
                    unreadable: None,
                };
                (info, SYSTEM_VCS.to_string())
            }
            Err(e) => (RomInfo { rom_len, unreadable: Some(format!("{e:#}")), ..RomInfo::default() }, String::new()),
        }
    }

    fn slot_art(&self, rom: &Path) -> Option<Art> {
        VCS_SLOTS.scan(rom).latest().map(|m| art_from_frame(&m.frame_full[..]))
    }

    /// Run `rom` for [`CAPTURE_FRAMES`] and write the picture to `out` (temp file + rename).
    fn capture_title(&self, rom: &Path, out: &Path) -> Result<Art> {
        let mut c = Console::open(rom)?;
        for _ in 0..CAPTURE_FRAMES {
            c.run_frame();
        }
        let rgb = c.picture_rgb();
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        }
        let tmp = out.with_extension("png.tmp");
        std::fs::write(&tmp, crate::slots::encode_png(PIC_W, PIC_H, &rgb)?).with_context(|| format!("writing {}", tmp.display()))?;
        std::fs::rename(&tmp, out).with_context(|| format!("renaming {}", tmp.display()))?;
        Ok(Art::new(PIC_W, PIC_H, rgb))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::library::capture::read_png;
    use crate::library::scan::scan_collect;
    use crate::slots::slot_path;
    use std::fs;

    /// Coconut's own hello (tests/roms, MIT): twelve background bands, HELLO in the playfield, a
    /// ball the left joystick moves (red while fire is held).
    pub const HELLO: &[u8] = include_bytes!("../../tests/roms/bin/hello.a26");

    pub fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("coconut-frontend-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// `hello.a26` written as `<dir>/<name>`.
    pub fn hello_in(dir: &Path, name: &str) -> PathBuf {
        let p = dir.join(name);
        fs::write(&p, HELLO).unwrap();
        p
    }

    pub fn console() -> Console {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = temp_dir(&format!("console-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
        Console::open(&hello_in(&dir, "hello.a26")).unwrap()
    }

    #[test]
    fn the_window_is_the_picture_lines_at_4_3() {
        let mut c = console();
        for _ in 0..60 {
            c.run_frame();
        }
        let (f, w, h) = c.frame();
        assert_eq!((w, h, f.len()), (160, 206, 160 * 206));
        // hello's bands start on line 39 of the frame (row 6 of the window): the rows above are
        // VBLANK, black; the window keeps all 192 picture lines
        assert!(f[..160 * 5].iter().all(|&p| p >> 16 < 0x20), "VBLANK above the picture");
        assert!(f[160 * 10..160 * 11].iter().any(|&p| p != f[0]), "the first band");
        // 160 columns at 12/7 of a line's height are 4:3 of 206 lines
        assert!((160.0 * 12.0 / 7.0 / 206.0 - 4.0 / 3.0_f64).abs() < 0.01);
        assert_eq!(c.picture_0rgb().len(), PIC_W * PIC_H);
        assert_eq!(visible(TvType::Pal).1, 250);
    }

    #[test]
    fn fit_4_3_averages_and_fills() {
        let src: Vec<u32> = (0..512 * 240).map(|i| if i % 2 == 0 { 0xFF0000 } else { 0x000000 }).collect();
        let out = fit_4_3(&src, 512, 240);
        assert_eq!(out.len(), 256 * 192);
        assert_eq!(out[0], 0x800000, "two dots, one red one black");
        let one = fit_4_3(&[0x123456], 1, 1);
        assert!(one.iter().all(|&p| p == 0x123456), "a single dot fills the picture");
        assert!(fit_4_3(&[], 0, 0).iter().all(|&p| p == 0));
    }

    #[test]
    fn a_joystick_game_stays_on_the_joystick() {
        let mut c = console();
        for _ in 0..120 {
            c.run_frame();
        }
        assert!(!c.paddles(), "hello never reads the paddle ports");
    }

    /// Kaboom! (COCONUT_ROMS, read only): the game's polling turns paddle mode on, the knob
    /// moves the buckets after GAME RESET (the stick outright, the keys by turns) and fire is the
    /// paddle button.
    #[test]
    fn kaboom_plays_with_the_paddle() {
        let Some(rom) = coconut_test::roms_dir().map(|d| d.join("Kaboom! (USA).a26")).filter(|p| p.is_file()) else {
            eprintln!("skipped: COCONUT_ROMS unset");
            return;
        };
        let play = |axis: i16, keys: u16| {
            let mut c = Console::open(&rom).unwrap();
            for f in 0..240 {
                c.set_axis(if f > 100 { axis } else { 0 });
                let held = match f {
                    60..70 => crate::input::RESET,
                    100..110 => crate::input::FIRE_A,
                    110.. => keys,
                    _ => 0,
                };
                c.set_buttons(held);
                c.run_frame();
            }
            (c.paddles(), c.paddle, coconut_test::frame_hash(&c.atari))
        };
        let (on, centre, still) = play(0, 0);
        assert!(on, "Kaboom! polls its paddle every line");
        assert_eq!(centre, coconut_core::PADDLE_MAX / 2);
        let (_, right, r) = play(32767, 0);
        let (_, left, l) = play(-32768, 0);
        assert_eq!((right, left), (0, coconut_core::PADDLE_MAX), "the stick sets the knob outright");
        assert!(r != still && l != still && r != l, "the buckets follow the knob");
        let (_, keyed, k) = play(0, crate::input::RIGHT);
        assert_eq!((keyed, k), (0, r), "held right, the keys turn the knob to its stop");
    }

    #[test]
    fn the_joystick_and_switches_reach_the_machine() {
        use crate::input::{B, DOWN, FIRE_A, RESET, RIGHT, SELECT};
        let mut c = console();
        c.set_buttons(RIGHT | DOWN | FIRE_A);
        // SWCHA: the left stick in D7-D4, active low (right D7, left D6, down D5, up D4)
        assert_eq!(c.atari.bus.riot.port_a() >> 4, 0b0101);
        assert_eq!(c.atari.bus.tia.inpt[4] & 0x80, 0, "fire pressed");
        c.set_buttons(B);
        assert_eq!(c.atari.bus.tia.inpt[4] & 0x80, 0, "B fires too");
        c.set_buttons(RESET | SELECT);
        assert_eq!(c.atari.bus.riot.pb_in & 0x03, 0, "GAME RESET and GAME SELECT, active low");
        c.set_buttons(0);
        assert_eq!(c.atari.bus.riot.pb_in & 0xCB, 0x0B, "colour, both difficulties B, nothing pressed");
        c.set_panel(Panel { bw: true, left_a: true, right_a: true, ..Panel::default() });
        assert_eq!(c.atari.bus.riot.pb_in & 0xC8, 0xC0, "B/W, both at A");
        c.set_panel(Panel { reset_frames: 2, ..c.panel });
        assert_eq!(c.atari.bus.riot.pb_in & 1, 0, "a panel press holds GAME RESET");
        c.run_frame();
        assert_eq!(c.atari.bus.riot.pb_in & 1, 0, "through its frames");
        c.run_frame();
        assert_eq!(c.atari.bus.riot.pb_in & 1, 1, "and no longer");
    }

    #[test]
    fn buttons_and_switches_survive_reset_and_load() {
        use crate::input::{FIRE_A, UP};
        let mut c = console();
        c.set_buttons(FIRE_A | UP);
        c.set_panel(Panel { left_a: true, ..Panel::default() });
        c.run_frame();
        let s = c.save_state();
        c.atari.set_joystick(0, 0);
        c.load_state(&s).unwrap();
        assert_eq!(c.atari.bus.tia.inpt[4] & 0x80, 0, "the buttons as the host holds them");
        c.reset().unwrap();
        assert_eq!(c.frame_count(), 0, "a fresh power-on");
        assert_eq!(c.atari.bus.tia.inpt[4] & 0x80, 0);
        assert_eq!(c.atari.bus.riot.pb_in & 0x40, 0x40, "left difficulty still A");
    }

    #[test]
    fn a_zip_is_listed_and_plays() {
        let dir = temp_dir("zip");
        let zip = dir.join("Hello (World).zip");
        {
            use std::io::Write;
            let mut z = zip::ZipWriter::new(fs::File::create(&zip).unwrap());
            z.start_file("Hello (World).a26", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(HELLO).unwrap();
            z.finish().unwrap();
        }
        let (info, tag) = VcsPlatform.probe_system(&zip);
        assert_eq!((info.code.as_str(), tag.as_str(), info.rom_len), ("4K", "a2600", 4096));
        assert_eq!(Console::open(&zip).unwrap().code(), "4K");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slot_format_is_ccnt_and_resume_is_slot_9() {
        assert_eq!(&VCS_SLOTS.magic, b"CCNT");
        assert_eq!((VCS_SLOTS.frame_w, VCS_SLOTS.frame_h), (256, 192));
        assert!(RESUME_SLOT as usize > crate::slots::SLOTS, "outside the eight slots");
        let p = slot_path(Path::new("C:/Games/Pitfall! (USA).a26"), RESUME_SLOT);
        assert_eq!(p, PathBuf::from("C:/Games/Pitfall! (USA).s9.state"));
    }

    #[test]
    fn probes_good_and_broken_images() {
        let dir = temp_dir("probe");
        hello_in(&dir, "Hello Test (World).a26");
        fs::write(dir.join("Empty.bin"), []).unwrap();
        fs::write(dir.join("Broken (USA).zip"), b"not a zip").unwrap();
        let got = scan_collect(std::slice::from_ref(&dir), &[], &VcsPlatform);
        assert_eq!(got.len(), 3, "{got:?}");
        let good = got.iter().find(|e| e.title == "Hello Test").expect("the cartridge");
        assert_eq!((good.subtitle.as_str(), good.code.as_str(), good.save.as_str()), ("World", "4K", "none"));
        for bad in ["Empty.bin", "Broken (USA).zip"] {
            assert!(got.iter().find(|e| e.path.ends_with(bad)).unwrap().unreadable.is_some(), "{bad}");
        }
        assert_eq!(VcsPlatform.probe_system(&dir.join("Empty.bin")).1, "", "an unreadable image has no tag");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slots_round_trip_a_real_machine() {
        use crate::slots::SlotError;
        let rom = temp_dir("slots-rt").join("game.a26");
        let mut c = console();
        for _ in 0..3 {
            c.run_frame();
        }
        let frame = c.frame_count();
        let meta = VCS_SLOTS.save(&Machine::new(&mut c), &rom, 2, 458).unwrap();
        assert_eq!((meta.slot, meta.frame, meta.play_secs), (2, frame, 458));
        assert!(meta.broken.is_none());
        assert_eq!(meta.frame_full, c.picture(), "the picture is the 4:3 copy in BGR555");
        let pic = read_png(&rom.with_file_name("game.s2.png")).expect("slot picture");
        assert_eq!((pic.w, pic.h), (PIC_W, PIC_H));
        assert_eq!(pic.rgb, c.picture_rgb());
        let shown = c.frame().0.to_vec();
        for _ in 0..5 {
            c.run_frame();
        }
        let m2 = VCS_SLOTS.load(&mut Machine::new(&mut c), &rom, 2).unwrap();
        assert_eq!((c.frame_count(), m2.frame), (frame, frame));
        assert_eq!(c.frame().0, &shown[..], "a loaded slot shows its own picture");
        // a future state version is listed, not loaded
        let mut bytes = VCS_SLOTS.encode(10, 0, 1, &vec![0u16; PIC_W * PIC_H], &c.save_state());
        bytes[32..36].copy_from_slice(&(STATE_VERSION + 1).to_le_bytes());
        fs::write(slot_path(&rom, 3), &bytes).unwrap();
        assert!(VCS_SLOTS.read_meta(&rom, 3).unwrap().broken.unwrap().contains("state format"));
        fs::write(slot_path(&rom, 4), b"nonsense").unwrap();
        assert!(matches!(VCS_SLOTS.load(&mut Machine::new(&mut c), &rom, 4), Err(SlotError::Corrupt(_))));
    }

    #[test]
    fn audio_has_the_emulated_length() {
        let mut c = console();
        let mut out = Vec::new();
        for _ in 0..60 {
            c.run_frame();
            c.drain_audio(&mut out);
        }
        // the audio clocks (two a line; RSYNC restarts a line, and with it the pair), resampled
        let clocks = c.atari.bus.tia.audio.clocks as f64;
        let lines = c.atari.bus.tia.clock as f64 / 228.0;
        assert!((clocks - 2.0 * lines).abs() <= 60.0 + 2.0, "{clocks} clocks in {lines} lines");
        let want = clocks * crate::config::AUDIO_RATE as f64 / c.atari.audio_rate();
        assert!((out.len() as f64 - want).abs() <= 1.0, "{} vs {want}", out.len());
    }

    #[test]
    fn colours() {
        assert_eq!(bgr555(0xFF0000), 0x001F);
        assert_eq!(bgr555(0x0000FF), 0x7C00);
        assert_eq!(save_name("none"), "no save");
    }

    #[test]
    fn title_capture_and_cover_are_named_by_the_stem() {
        let dir = temp_dir("capture");
        let rom = hello_in(&dir, "Hello Test (World).a26");
        let captures = dir.join("cache").join("captures");
        let capture = captures.join("title.png");
        let art = VcsPlatform.capture_title(&rom, &capture).expect("title capture");
        assert_eq!((art.w, art.h), (PIC_W, PIC_H));
        crate::library::capture::write_cover(&captures, &rom, &capture);
        assert!(crate::library::capture::cover_path(&captures, &rom).is_file(), "the cover");
        let _ = fs::remove_dir_all(&dir);
    }
}
