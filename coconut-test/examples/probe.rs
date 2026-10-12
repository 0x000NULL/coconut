//! Debug probe: run a ROM and print, per frame, the missingno RESULT block and the TIA's
//! collision registers. `cargo run --example probe -- <rom> [frames]`
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut a = coconut_test::open(std::path::Path::new(&args[1])).unwrap();
    let frames: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(10);
    for f in 1..=frames {
        a.run_frame();
        let r = &a.bus.riot.ram;
        let cx: Vec<String> = (0..8).map(|i| format!("{:02x}", a.bus.tia.read(i))).collect();
        println!("  {} enam0 {:02x} nusiz0 {:02x}", a.bus.tia.debug_objects(), a.bus.tia.reg(0x1D), a.bus.tia.reg(0x04));
        println!(
            "frame {f}: lines {} result {:02x} code {:02x} obs {:02x} exp {:02x} cx {}",
            a.frame_size().1,
            r[0],
            r[1],
            r[2],
            r[3],
            cx.join(" ")
        );
    }
}
