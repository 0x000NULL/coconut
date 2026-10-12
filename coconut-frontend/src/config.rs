//! Command line and fixed tuning constants.

use clap::Parser;
use coconut_core::TvType;
use std::path::PathBuf;
use std::time::Duration;

/// The product name: window title, settings header, docs.
pub const APP_NAME: &str = "Coconut";

/// The frontend's picture for slots, thumbnails and the library: the visible window filled into
/// a fixed 4:3 256x192 (`glue::Console::picture`). The game window shows the window itself,
/// stretched to 4:3 (`screens::game`).
pub const SCREEN_W: usize = crate::glue::PIC_W;
pub const SCREEN_H: usize = crate::glue::PIC_H;
pub const SCREEN: crate::ui::Screen = crate::ui::Screen { w: SCREEN_W as u32, h: SCREEN_H as u32 };

/// Emulated frame rate: the CPU clock over a 262-line NTSC frame of 76 cycles a line (about
/// 59.92 Hz), or a 312-line PAL / SECAM one (about 49.86 Hz). A game sets its own line count;
/// these are the standard frames the pacing aims at.
pub fn fps(tv: TvType) -> f64 {
    match tv {
        TvType::Ntsc => coconut_core::CPU_HZ_NTSC / (262.0 * 76.0),
        TvType::Pal | TvType::Secam => coconut_core::CPU_HZ_PAL / (312.0 * 76.0),
    }
}

/// One emulated frame of wall time.
pub fn frame_period(tv: TvType) -> Duration {
    Duration::from_secs_f64(1.0 / fps(tv))
}

/// The audio rate: the TIA's sound, resampled from its 31.4 kHz clock.
pub const AUDIO_RATE: u32 = 44_100;

/// Audio ring buffer capacity (0.25 s); audio-clocked pacing keeps it near 0.05 s.
pub const AUDIO_BUFFERING: crate::audio::Buffering = crate::audio::Buffering { ring_secs: 0.25, target_secs: 0.05 };
/// Maximum relative speed adjustment applied by audio-clocked pacing (+-2%).
pub const AUDIO_PACE_MAX_ADJUST: f64 = 0.02;

/// Title bar refresh interval.
pub const TITLE_REFRESH: Duration = Duration::from_millis(500);
/// Minimum interval between window presents while fast-forwarding.
pub const FAST_FORWARD_PRESENT: Duration = Duration::from_millis(16);

#[derive(Parser, Debug, Clone)]
#[command(name = "coconut", about = "Coconut, an Atari 2600 emulator (Fruit Basket No. 22)", version)]
pub struct Cli {
    /// A cartridge image (.a26, .bin, or a .zip holding one). Without it the library opens.
    #[arg(value_name = "ROM")]
    pub rom: Option<PathBuf>,
    /// Fixed picture scale (206 lines * N, 4:3) and a window that fits it exactly; default: the
    /// 1280x800 design size with the largest whole-number picture that fits.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=10))]
    pub scale: Option<u32>,
    /// Start the game from save-state slot N (1-8); an empty or unreadable slot boots normally.
    #[arg(long, value_name = "N", requires = "rom", value_parser = clap::value_parser!(u8).range(1..=8))]
    pub slot: Option<u8>,
    /// Start the game from power-on, without the resume point. The resume point is kept;
    /// quitting this run replaces it as usual.
    #[arg(long, requires = "rom")]
    pub no_resume: bool,
    /// Borderless window covering the display, for this run only (nothing is saved).
    #[arg(long, conflicts_with = "scale")]
    pub fullscreen: bool,
    /// The pause menu's Quit exits the program (code 0) instead of returning to the library.
    #[arg(long)]
    pub exit_on_quit: bool,
    /// Extra library folder (repeatable). The folder of a cartridge given on the command line is
    /// always included.
    #[arg(long, value_name = "DIR")]
    pub library: Vec<PathBuf>,
    /// Do not open an audio device; pacing uses the wall clock only.
    #[arg(long)]
    pub no_audio: bool,
    /// Open the audio device but output silence (pacing still follows the audio clock).
    #[arg(long)]
    pub mute: bool,
    /// Run N frames as fast as possible, print the speed and the frame hash, then exit.
    #[arg(long, value_name = "N")]
    pub bench: Option<u32>,
    /// Disable frame pacing: run as fast as the host allows.
    #[arg(long)]
    pub fullspeed: bool,
    /// Quit after N emulated frames (automated smoke tests).
    #[arg(long, hide = true, value_name = "N")]
    pub exit_after: Option<u64>,
    /// Run without a window: `--frames` frames, then print the frame hash (coconut-test's).
    #[arg(long)]
    pub headless: bool,
    /// Frames to run headless.
    #[arg(long, default_value_t = 60)]
    pub frames: u32,
    /// Headless: write the last frame as a PNG at its native size (160 x the frame's lines).
    #[arg(long, value_name = "PNG")]
    pub dump: Option<PathBuf>,
    /// Headless / bench: an input script (coconut-test's TOML format).
    #[arg(long, value_name = "TOML")]
    pub input: Option<PathBuf>,
}

impl Cli {
    /// The command-line game picks up where the last session quit: not when it starts from a
    /// slot, nor with `--no-resume`.
    pub fn offers_resume(&self) -> bool {
        self.slot.is_none() && !self.no_resume
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_is_ntsc_or_pal() {
        assert!((fps(TvType::Ntsc) - 59.923).abs() < 1e-3, "{}", fps(TvType::Ntsc));
        assert!((fps(TvType::Pal) - 49.861).abs() < 1e-3, "{}", fps(TvType::Pal));
        for tv in [TvType::Ntsc, TvType::Pal] {
            assert!((frame_period(tv).as_secs_f64() - 1.0 / fps(tv)).abs() < 1e-9);
        }
        assert_eq!(SCREEN, crate::ui::Screen { w: 256, h: 192 });
    }

    #[test]
    fn slot_flag_needs_a_rom_and_a_slot_in_range() {
        let cli = Cli::try_parse_from(["coconut", "--slot", "3", "game.a26"]).unwrap();
        assert_eq!(cli.slot, Some(3));
        assert_eq!(Cli::try_parse_from(["coconut", "game.a26"]).unwrap().slot, None);
        // Slot 9 is the resume point: the launcher can never ask for it.
        for bad in ["0", "9", "x"] {
            assert!(Cli::try_parse_from(["coconut", "--slot", bad, "game.a26"]).is_err(), "--slot {bad}");
        }
        assert!(Cli::try_parse_from(["coconut", "--slot", "2"]).is_err());
    }

    #[test]
    fn no_resume_needs_a_rom_and_turns_the_resume_offer_off() {
        assert!(Cli::try_parse_from(["coconut", "game.a26"]).unwrap().offers_resume());
        let cli = Cli::try_parse_from(["coconut", "game.a26", "--no-resume"]).unwrap();
        assert!(cli.no_resume && !cli.offers_resume());
        assert!(!Cli::try_parse_from(["coconut", "--slot", "2", "game.a26"]).unwrap().offers_resume());
        let cli = Cli::try_parse_from(["coconut", "game.a26", "--no-resume", "--fullscreen", "--exit-on-quit"]).unwrap();
        assert!(cli.fullscreen && cli.exit_on_quit && !cli.offers_resume());
        assert!(Cli::try_parse_from(["coconut", "--no-resume"]).is_err());
    }

    #[test]
    fn couch_flags_parse() {
        let cli = Cli::try_parse_from(["coconut", "game.a26", "--fullscreen", "--exit-on-quit", "--slot", "1"]).unwrap();
        assert!(cli.fullscreen && cli.exit_on_quit);
        assert!(Cli::try_parse_from(["coconut", "game.a26", "--fullscreen", "--scale", "3"]).is_err());
    }

    #[test]
    fn headless_command_line_parses() {
        let c = Cli::parse_from(["coconut", "--headless", "--frames", "60", "--dump", "out.png", "game.a26"]);
        assert!(c.headless);
        assert_eq!(c.frames, 60);
        assert_eq!(c.dump, Some(PathBuf::from("out.png")));
        assert_eq!(c.rom, Some(PathBuf::from("game.a26")));
        let c = Cli::parse_from(["coconut", "--bench", "1200", "--no-audio", "game.a26"]);
        assert_eq!((c.bench, c.no_audio, c.headless), (Some(1200), true, false));
    }
}
