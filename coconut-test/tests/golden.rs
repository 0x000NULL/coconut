//! Test-ROM screenshot goldens (tests/golden.toml): each ROM runs headless with its input script
//! (if any) and the frame's xxh3 must match at every shot.
//! `COCONUT_GOLDEN_RECORD=1` writes each shot to target/golden/<program>-<name>.png and prints the
//! hashes for review; it never edits the file (pin by hand, after review of
//! the contact sheet). A shot with `pending = "..."` has not been reviewed yet: its hash is printed
//! and not checked.

use coconut_test::InputScript;

#[derive(serde::Deserialize)]
struct Golden {
    #[serde(default)]
    program: Vec<Program>,
}

#[derive(serde::Deserialize)]
struct Program {
    name: String,
    /// Relative to COCONUT_TESTS_DIR, or to the repository with `in_repo = true` (the own ROMs in
    /// tests/roms/bin).
    path: String,
    #[serde(default)]
    in_repo: bool,
    input: Option<String>,
    frames: u32,
    shot: Vec<Shot>,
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
fn golden_test_roms() {
    let root = coconut_test::repo_root();
    let golden: Golden = toml::from_str(&std::fs::read_to_string(root.join("tests/golden.toml")).unwrap()).unwrap();
    let dir = coconut_test::tests_dir();
    let record = std::env::var("COCONUT_GOLDEN_RECORD").as_deref() == Ok("1");
    let only = std::env::var("COCONUT_GOLDEN_ONLY").ok();
    let out = root.join("target/golden");
    if record {
        std::fs::create_dir_all(&out).unwrap();
    }
    let mut failures = Vec::new();
    let (mut checked, mut pending, mut skipped) = (0, 0, 0);
    for p in &golden.program {
        if only.as_ref().is_some_and(|o| !p.name.starts_with(o.as_str())) {
            continue;
        }
        let base = if p.in_repo {
            root.clone()
        } else {
            match &dir {
                Some(d) => d.clone(),
                None => {
                    skipped += 1;
                    continue;
                }
            }
        };
        let script = match &p.input {
            Some(i) => InputScript::load(&root.join("tests/inputs").join(i)).unwrap(),
            None => InputScript::default(),
        };
        let mut a = coconut_test::open(&base.join(&p.path)).unwrap_or_else(|e| panic!("{e:#}"));
        coconut_test::run_with_input(&mut a, &script, p.frames, |f, a| {
            for s in p.shot.iter().filter(|s| s.frame == f) {
                let got = format!("{:016x}", coconut_test::frame_hash(a));
                if record {
                    coconut_test::write_png(a, &out.join(format!("{}-{}.png", p.name, s.name))).unwrap();
                }
                if record || s.pending.is_some() {
                    println!(
                        "{} {} frame {}: {got}{}",
                        p.name,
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
                        failures.push(format!("{} {} (frame {}): {got}, want {}", p.name, s.name, s.frame, s.hash));
                    }
                }
            }
        })
        .unwrap();
    }
    if skipped > 0 {
        eprintln!("{skipped} programs skipped: COCONUT_TESTS_DIR unset");
    }
    println!("goldens: {checked} shots checked, {pending} pending review, {} failing", failures.len());
    assert!(failures.is_empty(), "golden mismatches:\n  {}", failures.join("\n  "));
}
