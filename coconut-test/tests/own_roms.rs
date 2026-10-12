//! Coconut's own test ROMs (tests/roms, built into tests/roms/bin by scripts/build-test-roms.*).
//!
//! M0's exit: hello.a26 runs from the reset vector to its first VSYNC, and then keeps NTSC's 262
//! lines a frame.

use coconut_core::cpu::CpuBus;
use std::path::Path;

fn bin(name: &str) -> std::path::PathBuf {
    coconut_test::repo_root().join("tests/roms/bin").join(name)
}

#[test]
fn manifest_matches_the_roms() {
    let text = std::fs::read_to_string(bin("MANIFEST")).unwrap();
    let mut n = 0;
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let (sha, name) = line.split_once("  ").expect("MANIFEST line: <sha1>  <name>");
        let got = sha1_smol::Sha1::from(std::fs::read(bin(name)).unwrap()).digest().to_string();
        assert_eq!(got, sha, "{name}: rebuild with scripts/build-test-roms.ps1 and commit tests/roms/bin");
        n += 1;
    }
    assert!(n >= 1);
}

#[test]
fn hello_reaches_its_first_vsync() {
    let mut a = coconut_test::open(&bin("hello.a26")).unwrap();
    assert_eq!(a.bus.cart.scheme, coconut_core::Scheme::K4);
    a.step(); // the reset sequence
    assert_eq!(a.cpu.pc, 0xF000, "the reset vector");
    // The RAM clear (256 x 8 cycles), then VSYNC on: well inside one frame's 19,912 cycles.
    while !a.bus.tia.vsync() {
        a.step();
        assert!(a.bus.cycles < 19_912, "no VSYNC within a frame");
        assert!(a.cpu.pc >= 0xF000 && !a.cpu.jammed, "left the cartridge: pc {:04x}", a.cpu.pc);
    }
    assert_eq!(a.bus.tia.frames, 1);
    assert_eq!(a.bus.peek(0x80), 76, "PosX initialised before the first frame");
}

#[test]
fn hello_frames_are_262_lines() {
    let a = coconut_test::run(Path::new(&bin("hello.a26")), 10).unwrap();
    assert_eq!(a.frame_size(), (160, 262));
}
