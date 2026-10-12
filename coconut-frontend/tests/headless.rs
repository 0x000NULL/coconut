//! The headless runner end to end: `coconut --headless --frames N --dump out.png hello.a26` exits
//! 0, prints the 16-digit frame hash coconut-test computes, and writes a 160 x 262 PNG.

use std::process::Command;

#[test]
fn headless_dumps_the_frame() {
    let rom = coconut_test::repo_root().join("tests/roms/bin/hello.a26");
    let dir = std::env::temp_dir().join(format!("coconut-headless-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("out.png");
    let out =
        Command::new(env!("CARGO_BIN_EXE_coconut")).args(["--headless", "--frames", "10", "--dump"]).arg(&png).arg(&rom).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let printed = String::from_utf8(out.stdout).unwrap();
    let want = format!("{:016x}", coconut_test::frame_hash(&coconut_test::run(&rom, 10).unwrap()));
    assert_eq!(printed.trim(), want);
    let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&png).unwrap()));
    let info = dec.read_info().unwrap().info().clone();
    assert_eq!((info.width, info.height), (160, 262));
    std::fs::remove_dir_all(&dir).ok();
}
