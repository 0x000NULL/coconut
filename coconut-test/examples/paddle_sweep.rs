//! Paddle calibration: runs a paddle game with paddle 0's pot held at each of the given charge
//! times (lines) and writes the picture after `frames` frames, so the range a game reads can be
//! seen. `cargo run --release -p coconut-test --example paddle_sweep -- <rom> <out-dir> <frames>
//! <lines>...`

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let rom = std::path::Path::new(&args[1]);
    let out = std::path::Path::new(&args[2]);
    let frames: u32 = args[3].parse()?;
    for lines in &args[4..] {
        let n: u16 = lines.parse()?;
        let mut a = coconut_test::open(rom)?;
        a.bus.tia.pot[0] = n;
        for f in 0..frames {
            // GAME RESET at 60 for 10 frames, the paddle button from 120 for 10 frames
            let mut mask = if (60..70).contains(&f) { coconut_test::RESET } else { 0 };
            if (120..130).contains(&f) {
                mask |= coconut_core::joy::RIGHT as u32;
            }
            coconut_test::apply_input(&mut a, mask);
            a.run_frame();
        }
        coconut_test::write_png(&a, &out.join(format!("pot-{n:03}.png")))?;
        println!("{n}: {:016x}", coconut_test::frame_hash(&a));
    }
    Ok(())
}
