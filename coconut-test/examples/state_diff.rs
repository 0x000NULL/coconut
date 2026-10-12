//! Bytes that differ between consecutive save states (rewind cost). `cargo run --example state_diff -- <rom>`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut a = coconut_test::open(std::path::Path::new(&args[1])).unwrap();
    for _ in 0..60 {
        a.run_frame();
    }
    let mut prev = a.save_state();
    for _ in 0..4 {
        a.run_frame();
        let s = a.save_state();
        let diff: Vec<usize> = prev.iter().zip(&s).enumerate().filter(|(_, (x, y))| x != y).map(|(i, _)| i).collect();
        println!("len {} -> {}, {} bytes differ, first {:?} last {:?}", prev.len(), s.len(), diff.len(), diff.first(), diff.last());
        prev = s;
    }
}
