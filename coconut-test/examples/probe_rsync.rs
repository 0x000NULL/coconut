//! Debug: step the rsync test and print object state around each RSYNC.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut a = coconut_test::open(std::path::Path::new(&args[1])).unwrap();
    for _ in 0..2 {
        a.run_frame();
    }
    let mut n = 0;
    let mut prev = a.bus.tia.clock;
    while n < 12 {
        let h0 = a.bus.tia.hpos;
        a.step();
        let dt = a.bus.tia.clock - prev;
        prev = a.bus.tia.clock;
        if a.bus.tia.hpos < h0 && (h0 as u64 + dt) < 228 {
            n += 1;
            println!(
                "RSYNC at h{h0}+{dt}: {} cx {:02x} vblank {:02x} enam0 {:02x}",
                a.bus.tia.debug_objects(),
                a.bus.tia.read(4),
                a.bus.tia.reg(1),
                a.bus.tia.reg(0x1d)
            );
        }
    }
}
