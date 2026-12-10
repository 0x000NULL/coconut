//! Coconut's test harness library: loading cartridges, running with scripted input, hashing and
//! dumping the picture, for the headless runner, the `coconut-test` CLI and the integration tests.

use coconut_core::{Atari, Switches, joy};
use std::path::{Path, PathBuf};

/// A directory from env var `var`, relative paths taken from the workspace root. `None` when
/// unset (tests skip), unless `COCONUT_TESTS_REQUIRED=1`, which makes a missing test directory a
/// failure (CI sets it). `COCONUT_ROMS` (commercial carts) is never required.
fn env_dir(var: &str, required: bool) -> Option<PathBuf> {
    match std::env::var_os(var) {
        Some(d) => {
            let p = PathBuf::from(d);
            Some(if p.is_relative() { Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(p) } else { p })
        }
        None => {
            if required && std::env::var("COCONUT_TESTS_REQUIRED").as_deref() == Ok("1") {
                panic!("{var} is unset and COCONUT_TESTS_REQUIRED=1");
            }
            None
        }
    }
}

/// The downloaded test ROMs (`COCONUT_TESTS_DIR`, filled by `scripts/fetch-tests.ps1`).
pub fn tests_dir() -> Option<PathBuf> {
    env_dir("COCONUT_TESTS_DIR", true)
}

/// The commercial cartridges (`COCONUT_ROMS`). Read only: never write files beside them.
pub fn roms_dir() -> Option<PathBuf> {
    env_dir("COCONUT_ROMS", false)
}

/// The repository root.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Reads a cartridge image; a `.zip` yields its first `.a26` (or `.bin`) member.
pub fn load_rom(path: &Path) -> anyhow::Result<Vec<u8>> {
    let data = std::fs::read(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))?;
        for ext in [".a26", ".bin"] {
            for i in 0..zip.len() {
                let mut f = zip.by_index(i)?;
                if f.name()?.to_ascii_lowercase().ends_with(ext) {
                    let mut out = Vec::new();
                    std::io::Read::read_to_end(&mut f, &mut out)?;
                    return Ok(out);
                }
            }
        }
        anyhow::bail!("{}: no .a26 inside the zip", path.display());
    }
    Ok(data)
}

/// Loads a cartridge and powers on.
pub fn open(path: &Path) -> anyhow::Result<Atari> {
    let data = load_rom(path)?;
    Atari::from_image(&data).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
}

/// Loads a cartridge and runs it for `frames` frames with no input.
pub fn run(path: &Path, frames: u32) -> anyhow::Result<Atari> {
    let mut a = open(path)?;
    for _ in 0..frames {
        a.run_frame();
    }
    Ok(a)
}

/// The last frame: width, height, RGBA8.
pub fn picture(a: &Atari) -> (u32, u32, Vec<u8>) {
    let (w, h) = a.frame_size();
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    a.frame_rgba(&mut px);
    (w, h, px)
}

/// xxh3-64 of the last frame (width and height as u32 LE, then RGBA8 rows), the golden hash.
pub fn frame_hash(a: &Atari) -> u64 {
    let (w, h, px) = picture(a);
    let mut bytes = Vec::with_capacity(8 + px.len());
    bytes.extend_from_slice(&w.to_le_bytes());
    bytes.extend_from_slice(&h.to_le_bytes());
    bytes.extend_from_slice(&px);
    xxhash_rust::xxh3::xxh3_64(&bytes)
}

/// Writes the last frame as an RGB PNG, each TIA pixel `sx` screen pixels wide (1 = native).
pub fn write_png_scaled(a: &Atari, path: &Path, sx: u32) -> anyhow::Result<()> {
    let (w, h, px) = picture(a);
    let mut rgb = Vec::with_capacity((w * sx * h * 3) as usize);
    for p in px.as_chunks::<4>().0 {
        for _ in 0..sx {
            rgb.extend_from_slice(&p[..3]);
        }
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, w * sx, h.max(1));
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    if h == 0 {
        rgb = vec![0; (w * sx * 3) as usize];
    }
    enc.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

/// Writes the last frame as an RGB PNG at its native size (160 x the frame's height).
pub fn write_png(a: &Atari, path: &Path) -> anyhow::Result<()> {
    write_png_scaled(a, path, 1)
}

/// An input script: buttons held from frame `at` (0-based, the frame they are held during) for
/// `frames` frames. With `every = N` the step repeats every N frames until frame `until`
/// (exclusive). Names: UP DOWN LEFT RIGHT FIRE (left joystick), P2_UP ... P2_FIRE (right),
/// RESET and SELECT (the console switches, held), PADDLE_FIRE (paddle 0's button: the left port's
/// RIGHT line). A step's `paddle` (0 = fully clockwise .. `coconut_core::PADDLE_MAX`) plugs in
/// paddle 0 at that knob position while it is held; the last such step stays in force.
///
/// ```toml
/// [[step]]
/// at = 300
/// buttons = ["RESET"]
/// frames = 4
/// ```
#[derive(serde::Deserialize, Default, Clone)]
pub struct InputScript {
    #[serde(default)]
    pub step: Vec<Step>,
}

#[derive(serde::Deserialize, Clone)]
pub struct Step {
    pub at: u32,
    #[serde(default)]
    pub buttons: Vec<String>,
    #[serde(default = "one")]
    pub frames: u32,
    /// Repeat every this many frames ...
    pub every: Option<u32>,
    /// ... up to this frame (exclusive; required with `every`).
    pub until: Option<u32>,
    /// Paddle 0's knob while the step is held.
    pub paddle: Option<u16>,
}

impl Step {
    /// The step is held during `frame`.
    pub fn covers(&self, frame: u32) -> bool {
        match (self.every, self.until) {
            (Some(n), Some(end)) if n > 0 => frame >= self.at && frame < end && (frame - self.at) % n < self.frames,
            _ => frame >= self.at && frame < self.at + self.frames,
        }
    }
}

fn one() -> u32 {
    1
}

/// Writes 44.1 kHz 16-bit stereo samples as a WAV file.
pub fn write_wav(samples: &[[i16; 2]], path: &Path) -> anyhow::Result<()> {
    let data = (samples.len() * 4) as u32;
    let mut b = Vec::with_capacity(44 + data as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&2u16.to_le_bytes()); // stereo
    b.extend_from_slice(&44_100u32.to_le_bytes());
    b.extend_from_slice(&(44_100u32 * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for [l, r] in samples {
        b.extend_from_slice(&l.to_le_bytes());
        b.extend_from_slice(&r.to_le_bytes());
    }
    std::fs::write(path, b).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
}

/// Input mask bits: the left joystick in bits 0-4 and the right in 8-12 ([`joy`] order), the
/// GAME RESET and GAME SELECT switches in bits 16 and 17.
pub const RESET: u32 = 1 << 16;
pub const SELECT: u32 = 1 << 17;

/// The mask bit for a button name (case-insensitive).
pub fn button_bit(name: &str) -> Option<u32> {
    let n = name.to_ascii_uppercase();
    let (port, key) = match n.strip_prefix("P2_") {
        Some(k) => (8, k.to_string()),
        None => (0, n.strip_prefix("P1_").unwrap_or(&n).to_string()),
    };
    let bit = match key.as_str() {
        "UP" => joy::UP,
        "DOWN" => joy::DOWN,
        "LEFT" => joy::LEFT,
        "RIGHT" => joy::RIGHT,
        "FIRE" => joy::FIRE,
        "PADDLE_FIRE" if port == 0 => joy::RIGHT,
        "RESET" if port == 0 => return Some(RESET),
        "SELECT" if port == 0 => return Some(SELECT),
        _ => return None,
    };
    Some((bit as u32) << port)
}

impl InputScript {
    pub fn load(path: &Path) -> anyhow::Result<InputScript> {
        let text = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        Ok(toml::from_str(&text)?)
    }

    /// The input mask held during `frame` (see [`button_bit`]).
    pub fn buttons(&self, frame: u32) -> anyhow::Result<u32> {
        let mut held = 0;
        for s in &self.step {
            if s.covers(frame) {
                for b in &s.buttons {
                    held |= button_bit(b).ok_or_else(|| anyhow::anyhow!("unknown button {b}"))?;
                }
            }
        }
        Ok(held)
    }

    /// Paddle 0's knob at `frame`: the position of the last step with a `paddle` that has begun
    /// (held or since let go), or `None` (no paddle plugged in) before any.
    pub fn paddle(&self, frame: u32) -> Option<u16> {
        self.step.iter().filter(|s| s.paddle.is_some() && s.at <= frame).max_by_key(|s| s.at).and_then(|s| s.paddle)
    }

    /// Applies frame `frame`'s inputs: the buttons and switches, and the paddle.
    pub fn apply(&self, a: &mut Atari, frame: u32) -> anyhow::Result<()> {
        apply_input(a, self.buttons(frame)?);
        a.set_paddle(0, self.paddle(frame));
        Ok(())
    }
}

/// Applies an input mask to the machine (joysticks and the two momentary switches; the other
/// switches keep their defaults).
pub fn apply_input(a: &mut Atari, mask: u32) {
    a.set_joystick(0, mask as u8);
    a.set_joystick(1, (mask >> 8) as u8);
    a.set_switches(Switches { reset: mask & RESET != 0, select: mask & SELECT != 0, ..Switches::default() });
}

/// Runs `frames` frames with an input script, calling `each(frame_number, atari)` after each one
/// (frame numbers start at 1).
pub fn run_with_input(a: &mut Atari, script: &InputScript, frames: u32, mut each: impl FnMut(u32, &mut Atari)) -> anyhow::Result<()> {
    for f in 0..frames {
        script.apply(a, f)?;
        a.run_frame();
        each(f + 1, a);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeating_steps_and_names() {
        let s: InputScript = toml::from_str(
            "[[step]]\nat = 10\nbuttons = [\"fire\"]\nframes = 2\nevery = 5\nuntil = 21\n\
             [[step]]\nat = 3\nbuttons = [\"RESET\", \"P2_LEFT\"]\nframes = 2\n",
        )
        .unwrap();
        let held: Vec<u32> = (0..30).filter(|&f| s.buttons(f).unwrap() != 0).collect();
        assert_eq!(held, [3, 4, 10, 11, 15, 16, 20]);
        assert_eq!(s.buttons(3).unwrap(), RESET | (joy::LEFT as u32) << 8);
        assert_eq!(s.buttons(10).unwrap(), joy::FIRE as u32);
        assert!(button_bit("P2_RESET").is_none());
    }
}
