//! Prints, for frames `from..to` under an input script, how many of each frame's sound levels
//! (0-30) differ from its most common one. `cargo run --example audio_levels -- <rom> <script.toml> <from> <to>`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut a = coconut_test::open(std::path::Path::new(&args[1])).unwrap();
    let script = coconut_test::InputScript::load(std::path::Path::new(&args[2])).unwrap();
    let (from, to): (u32, u32) = (args[3].parse().unwrap(), args[4].parse().unwrap());
    let mut sink = Vec::new();
    for f in 0..to {
        coconut_test::apply_input(&mut a, script.buttons(f).unwrap());
        a.run_frame();
        if f >= from {
            let p = a.bus.tia.audio.pending();
            let mut n = [0usize; 31];
            for &l in p {
                n[l as usize] += 1;
            }
            let common = (0..31).max_by_key(|&i| n[i]).unwrap();
            let odd: Vec<(usize, usize)> = (0..31).filter(|&i| n[i] > 0 && i != common).map(|i| (i, n[i])).collect();
            println!("frame {}: {} levels, mostly {common}, others {odd:?}", f + 1, p.len());
        }
        sink.clear();
        a.drain_audio(&mut sink);
    }
}
