//! Lists the lines of one frame whose horizontal blank an HMOVE extended (the 8-pixel black comb
//! at the left edge). `cargo run --example hmove_lines -- <rom> <frame>`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut a = coconut_test::open(std::path::Path::new(&args[1])).unwrap();
    let frame: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(1);
    while a.frame_count() + 1 < frame {
        a.run_frame();
    }
    let mut lines = Vec::new();
    let start = a.frame_count();
    while a.frame_count() == start {
        a.step();
        let t = &a.bus.tia;
        if t.hpos >= 100 && t.hmove_blank() && lines.last() != Some(&t.line) {
            lines.push(t.line);
        }
    }
    println!("frame {frame}: {} lines with an HMOVE blank: {lines:?}", lines.len());
}
