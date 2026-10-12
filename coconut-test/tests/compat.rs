//! Commercial-title checkpoints (tests/compat.toml), run from COCONUT_ROMS (read only; the test
//! skips when it is unset). Each title's image is sha1-checked against the toml and against
//! COCONUT_ROMS/MANIFEST first. Shots are xxh3 frame hashes after scripted input, pinned only
//! after the PNGs have been reviewed; the PNGs are never committed (game art).
//! `COCONUT_COMPAT_RECORD=1` writes them to target/compat/; `COCONUT_COMPAT_ONLY=name` runs one
//! title. A shot with `pending = "..."` is printed, not checked.

use coconut_test::InputScript;

#[derive(serde::Deserialize)]
struct Compat {
    #[serde(default)]
    title: Vec<Title>,
}

#[derive(serde::Deserialize)]
struct Title {
    name: String,
    /// File name in COCONUT_ROMS.
    file: String,
    sha1: String,
    /// The bankswitching scheme detection must pick.
    scheme: String,
    /// The standard `host::probe_standard` must pick ("NTSC" or "PAL").
    #[serde(default = "ntsc")]
    tv: String,
    /// Whether the run must turn the hosts' paddle mode on (`host::PADDLE_POLLS` pot reads in a
    /// frame) or must not.
    #[serde(default)]
    paddles: bool,
    input: Option<String>,
    frames: u32,
    shot: Vec<Shot>,
}

fn ntsc() -> String {
    "NTSC".into()
}

#[derive(serde::Deserialize)]
struct Shot {
    frame: u32,
    name: String,
    #[serde(default)]
    hash: String,
    pending: Option<String>,
}

#[test]
fn compat_titles() {
    let Some(roms) = coconut_test::roms_dir() else {
        eprintln!("skipped: COCONUT_ROMS unset");
        return;
    };
    let root = coconut_test::repo_root();
    let compat: Compat = toml::from_str(&std::fs::read_to_string(root.join("tests/compat.toml")).unwrap()).unwrap();
    let manifest = std::fs::read_to_string(roms.join("MANIFEST")).unwrap_or_default();
    let record = std::env::var("COCONUT_COMPAT_RECORD").as_deref() == Ok("1");
    let only = std::env::var("COCONUT_COMPAT_ONLY").ok();
    let out = root.join("target/compat");
    if record {
        std::fs::create_dir_all(&out).unwrap();
    }
    let mut failures = Vec::new();
    let (mut checked, mut pending) = (0, 0);
    for t in &compat.title {
        if only.as_ref().is_some_and(|o| o != &t.name) {
            continue;
        }
        let path = roms.join(&t.file);
        let image = coconut_test::load_rom(&path).unwrap_or_else(|e| panic!("{e:#}"));
        let sha1 = sha1_smol::Sha1::from(&image).digest().to_string();
        assert_eq!(sha1, t.sha1, "{}: sha1 mismatch (a different dump)", t.file);
        assert!(manifest.lines().any(|l| l.starts_with(&t.sha1)), "{}: sha1 not in COCONUT_ROMS/MANIFEST", t.file);
        let mut a = coconut_core::Atari::from_image(&image).unwrap_or_else(|e| panic!("{}: {e}", t.file));
        assert_eq!(a.bus.cart.scheme.name(), t.scheme, "{}: detected scheme", t.name);
        let tv = match coconut_core::host::probe_standard(&a) {
            coconut_core::TvType::Ntsc => "NTSC",
            _ => "PAL",
        };
        assert_eq!(tv, t.tv, "{}: detected standard", t.name);
        let mut paddles = false;
        let script = match &t.input {
            Some(i) => InputScript::load(&root.join("tests/inputs").join(i)).unwrap(),
            None => InputScript::default(),
        };
        coconut_test::run_with_input(&mut a, &script, t.frames, |f, a| {
            paddles |= a.bus.pot_reads >= coconut_core::host::PADDLE_POLLS;
            a.bus.pot_reads = 0;
            for s in t.shot.iter().filter(|s| s.frame == f) {
                let got = format!("{:016x}", coconut_test::frame_hash(a));
                if record {
                    coconut_test::write_png(a, &out.join(format!("{}-{}.png", t.name, s.name))).unwrap();
                }
                if record || s.pending.is_some() {
                    println!(
                        "{} {} frame {}: {got}{}",
                        t.name,
                        s.name,
                        s.frame,
                        s.pending.as_ref().map_or(String::new(), |r| format!(" (pending: {r})"))
                    );
                }
                if s.pending.is_some() {
                    pending += 1;
                } else {
                    checked += 1;
                    if got != s.hash {
                        failures.push(format!("{} {} (frame {}): {got}, want {}", t.name, s.name, s.frame, s.hash));
                    }
                }
            }
        })
        .unwrap();
        assert_eq!(paddles, t.paddles, "{}: paddle mode", t.name);
    }
    println!("compat: {checked} shots checked, {pending} pending review, {} failing", failures.len());
    assert!(failures.is_empty(), "compat mismatches:\n  {}", failures.join("\n  "));
}
