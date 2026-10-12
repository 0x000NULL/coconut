//! Coconut, the desktop player for coconut-core. The window, the library, save slots and the
//! console-switch panel arrive in M3 (on the fruit-basket crates); until then the binary runs
//! headless.
//!
//! `--headless --frames N [--dump out.png] game.a26` runs without a window and prints the frame
//! hash (`coconut-test`'s); `--bench N` measures the core's speed. The launcher-contract flags
//! (`--slot`, `--no-resume`, `--fullscreen`, `--exit-on-quit`) are accepted now and act from M3.

use anyhow::{Result, bail};
use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

#[derive(Parser)]
#[command(name = "coconut", version, about = "Coconut, an Atari 2600 emulator")]
struct Cli {
    /// The cartridge image (.a26, .bin, or a .zip holding one).
    rom: Option<PathBuf>,
    /// Run without a window.
    #[arg(long)]
    headless: bool,
    /// Frames to run headless.
    #[arg(long, default_value_t = 60)]
    frames: u32,
    /// Write the last frame as a PNG (headless; 160 x the frame's height).
    #[arg(long)]
    dump: Option<PathBuf>,
    /// Run N frames as fast as possible and print the speed.
    #[arg(long)]
    bench: Option<u32>,
    /// Start from this save slot (launcher contract).
    #[arg(long)]
    slot: Option<u8>,
    /// Do not resume from the resume slot (launcher contract).
    #[arg(long)]
    no_resume: bool,
    /// Start fullscreen (launcher contract).
    #[arg(long)]
    fullscreen: bool,
    /// Quit to the launcher instead of the library (launcher contract).
    #[arg(long)]
    exit_on_quit: bool,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = if cli.headless {
        headless(&cli)
    } else if let Some(n) = cli.bench {
        bench(&cli, n)
    } else {
        Err(anyhow::anyhow!("the window arrives in M3; use --headless or --bench"))
    };
    match result {
        Ok(()) => ExitCode::from(0),
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}

/// `--headless`: run the cartridge for `--frames`, print the frame hash, optionally dump it.
fn headless(cli: &Cli) -> Result<()> {
    let Some(rom) = &cli.rom else { bail!("--headless needs a cartridge") };
    let a = coconut_test::run(rom, cli.frames)?;
    if let Some(p) = &cli.dump {
        coconut_test::write_png(&a, p)?;
    }
    println!("{:016x}", coconut_test::frame_hash(&a));
    Ok(())
}

/// Headless speed measurement; the output format is consumed by performance tracking.
fn bench(cli: &Cli, frames: u32) -> Result<()> {
    let Some(rom) = &cli.rom else { bail!("--bench needs a cartridge") };
    let mut a = coconut_test::open(rom)?;
    let t0 = Instant::now();
    for _ in 0..frames {
        a.run_frame();
    }
    let dt = t0.elapsed().as_secs_f64();
    println!("{frames} frames in {dt:.2}s = {:.1} fps (hash {:016x})", frames as f64 / dt, coconut_test::frame_hash(&a));
    Ok(())
}
