//! Lists the sound-register writes (with line and colour clock) of one frame under an input
//! script. `cargo run --example audio_writes -- <rom> <script.toml> <frame>`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut a = coconut_test::open(std::path::Path::new(&args[1])).unwrap();
    let script = coconut_test::InputScript::load(std::path::Path::new(&args[2])).unwrap();
    let frame: u32 = args[3].parse().unwrap();
    coconut_test::run_with_input(&mut a, &script, frame - 1, |_, _| {}).unwrap();
    coconut_test::apply_input(&mut a, script.buttons(frame - 1).unwrap());
    let start = a.frame_count();
    let mut last = [0u8; 6];
    while a.frame_count() == start {
        a.step();
        let c = &a.bus.tia.audio.ch;
        let now = [c[0].audc, c[1].audc, c[0].audf, c[1].audf, c[0].audv, c[1].audv];
        if now != last {
            println!(
                "line {:3} clock {:3}: AUDC {:X} {:X} AUDF {:02} {:02} AUDV {:X} {:X}",
                a.bus.tia.line, a.bus.tia.hpos, now[0], now[1], now[2], now[3], now[4], now[5]
            );
            last = now;
        }
    }
}
