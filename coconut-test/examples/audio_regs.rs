//! Prints each frame's sound registers (AUDC/AUDF/AUDV of both channels) when they change, under
//! an input script. `cargo run --example audio_regs -- <rom> <script.toml> <frames>`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut a = coconut_test::open(std::path::Path::new(&args[1])).unwrap();
    let script = coconut_test::InputScript::load(std::path::Path::new(&args[2])).unwrap();
    let frames: u32 = args[3].parse().unwrap();
    let mut last = String::new();
    coconut_test::run_with_input(&mut a, &script, frames, |f, a| {
        let c = &a.bus.tia.audio.ch;
        let now = format!("c{:X} f{:02} v{:X} | c{:X} f{:02} v{:X}", c[0].audc, c[0].audf, c[0].audv, c[1].audc, c[1].audf, c[1].audv);
        if now != last {
            println!("{f:5}: {now}");
            last = now;
        }
    })
    .unwrap();
}
