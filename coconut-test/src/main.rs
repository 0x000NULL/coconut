//! `coconut-test`: run a cartridge headless, print what loaded, hash or dump the picture.
//! Exit status: 0 pass, 1 a check failed (`--expect`), 2 error (bad image, I/O).

use clap::Parser;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(about = "Coconut's headless test harness")]
struct Args {
    /// A cartridge image (.a26, .bin, or a .zip holding one).
    rom: PathBuf,
    /// Frames to run.
    #[arg(long, default_value_t = 60)]
    frames: u32,
    /// Write the final frame as a PNG (160 x the frame's height).
    #[arg(long)]
    png: Option<PathBuf>,
    /// Input script (TOML, see `coconut_test::InputScript`).
    #[arg(long)]
    input: Option<PathBuf>,
    /// Also write `<png stem>-<frame>.png` at these frames.
    #[arg(long, value_delimiter = ',')]
    shots: Vec<u32>,
    /// Expected frame hash (16 hex digits); a mismatch exits 1.
    #[arg(long)]
    expect: Option<String>,
    /// Write the run's sound as a 44.1 kHz 16-bit stereo WAV.
    #[arg(long)]
    wav: Option<PathBuf>,
    /// Print a trace line for each of the first N instructions.
    #[arg(long)]
    trace: Option<u64>,
    /// The video standard: ntsc (default), pal or secam (the palette and the audio clock).
    #[arg(long, default_value = "ntsc")]
    tv: String,
}

fn run(args: &Args) -> anyhow::Result<bool> {
    let mut a = coconut_test::open(&args.rom)?;
    a.set_tv(match args.tv.to_ascii_lowercase().as_str() {
        "ntsc" => coconut_core::TvType::Ntsc,
        "pal" => coconut_core::TvType::Pal,
        "secam" => coconut_core::TvType::Secam,
        other => anyhow::bail!("--tv {other}: ntsc, pal or secam"),
    });
    println!("{}\tscheme={}\tsize={}", args.rom.display(), a.bus.cart.scheme.name(), coconut_test::load_rom(&args.rom)?.len());
    if let Some(n) = args.trace {
        let mut b = a.clone();
        b.step(); // the reset sequence
        for _ in 0..n {
            let t = &b.bus.tia;
            println!("{}", coconut_core::cpu::trace::trace_line(&b.bus, &b.cpu, t.line, t.hpos, b.bus.cycles));
            b.step();
        }
    }
    let script = match &args.input {
        Some(p) => coconut_test::InputScript::load(p)?,
        None => coconut_test::InputScript::default(),
    };
    let start = std::time::Instant::now();
    let mut shot_err = None;
    let mut sound = Vec::new();
    coconut_test::run_with_input(&mut a, &script, args.frames, |f, a| {
        if args.wav.is_some() {
            a.drain_audio(&mut sound);
        }
        if args.shots.contains(&f) {
            if let Some(base) = &args.png {
                let stem = base.file_stem().unwrap_or_default().to_string_lossy();
                if let Err(e) = coconut_test::write_png(a, &base.with_file_name(format!("{stem}-{f}.png"))) {
                    shot_err.get_or_insert(e);
                }
            }
            println!("shot {f}: {:016x}", coconut_test::frame_hash(a));
        }
    })?;
    if let Some(e) = shot_err {
        return Err(e);
    }
    let dt = start.elapsed().as_secs_f64();
    if let Some(p) = &args.wav {
        coconut_test::write_wav(&sound, p)?;
        println!("wav: {} samples ({:.1} s)", sound.len(), sound.len() as f64 / 44_100.0);
    }
    if let Some(p) = &args.png {
        coconut_test::write_png(&a, p)?;
    }
    let (w, h) = a.frame_size();
    let hash = format!("{:016x}", coconut_test::frame_hash(&a));
    println!("frames={} size={w}x{h} hash={hash} pc={:04x} ({:.1} fps)", args.frames, a.cpu.pc, args.frames as f64 / dt.max(1e-9));
    Ok(match &args.expect {
        Some(want) => {
            let ok = want.eq_ignore_ascii_case(&hash);
            if !ok {
                println!("FAIL: expected {want}");
            }
            ok
        }
        None => true,
    })
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(true) => ExitCode::from(0),
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::from(2)
        }
    }
}
