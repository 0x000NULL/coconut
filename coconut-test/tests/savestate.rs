//! Save states round-trip: a machine saved at frame N and loaded (into a fresh power-on of the
//! same cartridge) plays on frame-for-frame like the original under the same input, picture and sound. Run on
//! hello.a26 always, and on every bankswitching scheme the exit titles use when COCONUT_ROMS is
//! set (Pitfall! with its run script, Solaris on F6, Pitfall II on DPC with its music playing).

use coconut_core::Atari;
use coconut_test::InputScript;

/// Plays `frames` frames from `start` under `script`, draining the sound as a host does,
/// returning each frame's hash and its sound.
fn play(a: &mut Atari, script: &InputScript, start: u32, frames: u32) -> Vec<(u64, Vec<[i16; 2]>)> {
    (start..start + frames)
        .map(|f| {
            script.apply(a, f).unwrap();
            a.run_frame();
            let mut sound = Vec::new();
            a.drain_audio(&mut sound);
            (coconut_test::frame_hash(a), sound)
        })
        .collect()
}

fn round_trip(name: &str, image: &[u8], script: &InputScript, at: u32, after: u32) {
    let mut a = Atari::from_image(image).unwrap();
    play(&mut a, script, 0, at);
    let shown = coconut_test::frame_hash(&a);
    let state = a.save_state();
    let want = play(&mut a, script, at, after);

    let mut b = Atari::from_image(image).unwrap();
    b.run_frame();
    b.load_state(&state).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert_eq!(coconut_test::frame_hash(&b), shown, "{name}: a loaded state shows its own picture");
    assert_eq!(b.frame_count(), at as u64, "{name}: the frame count is the state's");
    let got = play(&mut b, script, at, after);
    let first_diff = want.iter().zip(&got).position(|(w, g)| w != g);
    assert_eq!(first_diff, None, "{name}: frames after the load differ from frame {}", at + first_diff.unwrap_or(0) as u32 + 1);
    // the state is the same bytes again after the same play
    assert_eq!(b.save_state(), a.save_state(), "{name}: the states match after {after} more frames");
}

#[test]
fn hello_round_trips() {
    let image = std::fs::read(coconut_test::repo_root().join("tests/roms/bin/hello.a26")).unwrap();
    let script: InputScript = toml::from_str("[[step]]\nat = 20\nbuttons = [\"RIGHT\", \"FIRE\"]\nframes = 40\n").unwrap();
    round_trip("hello", &image, &script, 30, 60);
}

#[test]
fn a_state_refuses_another_cartridge_and_keeps_the_machine() {
    let hello = std::fs::read(coconut_test::repo_root().join("tests/roms/bin/hello.a26")).unwrap();
    let mut a = Atari::from_image(&hello).unwrap();
    a.run_frame();
    assert!(a.load_state(b"nonsense").is_err());
    assert_eq!(a.frame_count(), 1, "untouched on failure");
    // a 2K image (another scheme): its state is refused by the 4K hello
    let mut small = Atari::from_image(&hello[2048..]).unwrap();
    small.run_frame();
    let err = a.load_state(&small.save_state()).unwrap_err();
    assert!(err.contains("2K"), "{err}");
    assert_eq!(a.frame_count(), 1);
}

#[test]
fn exit_titles_round_trip() {
    let Some(roms) = coconut_test::roms_dir() else {
        eprintln!("skipped: COCONUT_ROMS unset");
        return;
    };
    let root = coconut_test::repo_root();
    let run = InputScript::load(&root.join("tests/inputs/pitfall-run.toml")).unwrap();
    let reset = InputScript::load(&root.join("tests/inputs/reset-at-120.toml")).unwrap();
    let run2 = InputScript::load(&root.join("tests/inputs/pitfall2-run.toml")).unwrap();
    for (file, script, at) in [
        ("Pitfall! - Pitfall Harry's Jungle Adventure (USA).a26", &run, 250),
        ("Solaris (USA).a26", &reset, 150),
        ("Kaboom! (USA).a26", &reset, 150),
        ("Pitfall II - Lost Caverns (USA).a26", &run2, 400),
    ] {
        let image = coconut_test::load_rom(&roms.join(file)).unwrap();
        round_trip(file, &image, script, at, 150);
    }
}
