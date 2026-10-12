//! ajoneil/missingno-vcs-tests (MIT), built by scripts/fetch-tests.*: the self-tests, judged by
//! their own verdict in RAM (`$80` = $A5 pass / $5A fail, `$81` the failing check, `$82`/`$83`
//! observed/expected). Only those verdicts are used. The suite's reference PNGs are another
//! emulator's renders and are never an oracle here (docs/CLEAN-ROOM.md); its screenshot tests get
//! Coconut's own reviewed goldens in tests/golden.toml instead.
//!
//! `tests/missingno.toml` gives every self-test a status: `"pass"` (gated: it must pass) or a
//! pending note naming the milestone that owns it. A self-test missing from the table fails the
//! run, so the suite cannot grow silently. A pending test that passes is reported (promote it).
//! `COCONUT_MISSINGNO_ONLY=riot/timer` runs one test (or every test whose name starts with it) and
//! prints the verdicts; `COCONUT_MISSINGNO_VERBOSE=1` prints every verdict.
//!
//! Each test's NTSC, PAL and SECAM builds all run (M7), each under its own standard; the
//! verdicts are region-independent, so a test passes only when all three builds do.

use std::collections::BTreeMap;
use std::path::Path;

const RESULT: u16 = 0x80;
/// The suite's three builds of each test and the standard Coconut runs each under.
const REGIONS: [(&str, coconut_core::TvType); 3] =
    [("ntsc", coconut_core::TvType::Ntsc), ("pal", coconut_core::TvType::Pal), ("secam", coconut_core::TvType::Secam)];
/// Frames a self-test gets to write its verdict.
const MAX_FRAMES: u32 = 600;

#[derive(serde::Deserialize)]
struct Table {
    status: BTreeMap<String, String>,
}

enum Verdict {
    Pass,
    Fail { code: u8, observed: u8, expected: u8 },
    Timeout,
    Error(String),
}

fn run(rom: &Path, tv: coconut_core::TvType) -> Verdict {
    let mut a = match coconut_test::open(rom) {
        Ok(a) => a,
        Err(e) => return Verdict::Error(format!("{e:#}")),
    };
    a.set_tv(tv);
    let ram = |a: &coconut_core::Atari, addr: u16| a.bus.riot.ram[(addr & 0x7F) as usize];
    for _ in 0..MAX_FRAMES {
        a.run_frame();
        match ram(&a, RESULT) {
            0xA5 => return Verdict::Pass,
            0x5A => return Verdict::Fail { code: ram(&a, 0x81), observed: ram(&a, 0x82), expected: ram(&a, 0x83) },
            _ => {}
        }
    }
    Verdict::Timeout
}

fn describe(v: &Verdict) -> String {
    match v {
        Verdict::Pass => "PASS".into(),
        Verdict::Fail { code, observed, expected } => format!("FAIL code ${code:02X} observed ${observed:02X} expected ${expected:02X}"),
        Verdict::Timeout => format!("no verdict in {MAX_FRAMES} frames"),
        Verdict::Error(e) => format!("error: {e}"),
    }
}

/// Every self-test in the suite, as "subsystem/name", Supercharger ones excluded.
fn self_tests(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for sub in std::fs::read_dir(root.join("roms")).unwrap() {
        let sub = sub.unwrap().path();
        for f in std::fs::read_dir(&sub).unwrap() {
            let p = f.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if !name.ends_with(".asm") || name.starts_with("ar-") {
                continue;
            }
            // A screenshot test ships reference PNGs; every other test is a self-test (one,
            // merge-delivery-replant, says so only through its OBSERVED/EXPECTED notes).
            if !p.with_file_name(format!("{}_ntsc.png", name.trim_end_matches(".asm"))).exists() {
                out.push(format!("{}/{}", sub.file_name().unwrap().to_string_lossy(), name.trim_end_matches(".asm")));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn missingno_self_tests() {
    let Some(dir) = coconut_test::tests_dir() else {
        eprintln!("skipped: COCONUT_TESTS_DIR unset");
        return;
    };
    let root = dir.join("missingno-vcs-tests");
    if !root.join("roms").exists() {
        assert!(std::env::var("COCONUT_TESTS_REQUIRED").as_deref() != Ok("1"), "{} missing (scripts/fetch-tests.ps1)", root.display());
        eprintln!("skipped: {} missing", root.display());
        return;
    }
    let table: Table = toml::from_str(&std::fs::read_to_string(coconut_test::repo_root().join("tests/missingno.toml")).unwrap()).unwrap();
    let only = std::env::var("COCONUT_MISSINGNO_ONLY").ok();
    let verbose = only.is_some() || std::env::var("COCONUT_MISSINGNO_VERBOSE").as_deref() == Ok("1");
    let tests = self_tests(&root);
    let mut failures = Vec::new();
    let mut promote = Vec::new();
    let (mut passed, mut pending) = (0, 0);
    for t in &tests {
        if only.as_ref().is_some_and(|o| !t.starts_with(o.as_str())) {
            continue;
        }
        // Every build: NTSC, PAL and SECAM. A test passes when all three do; the first region
        // that does not gives the verdict.
        let v = REGIONS
            .iter()
            .map(|&(suffix, tv)| (suffix, run(&root.join("roms").join(format!("{t}_{suffix}.a26")), tv)))
            .find(|(_, v)| !matches!(v, Verdict::Pass))
            .map_or(Verdict::Pass, |(suffix, v)| match v {
                Verdict::Error(e) => Verdict::Error(format!("{suffix}: {e}")),
                Verdict::Timeout => Verdict::Error(format!("{suffix}: no verdict in {MAX_FRAMES} frames")),
                v => {
                    if verbose {
                        println!("  ({t}: first failing build {suffix})");
                    }
                    v
                }
            });
        let status = table.status.get(t);
        if verbose {
            println!("{t}: {} (table: {})", describe(&v), status.map_or("missing", |s| s.as_str()));
        }
        match (status.map(|s| s.as_str()), &v) {
            (None, _) => failures.push(format!("{t}: not in tests/missingno.toml ({})", describe(&v))),
            (Some("pass"), Verdict::Pass) => passed += 1,
            (Some("pass"), _) => failures.push(format!("{t}: {}", describe(&v))),
            (Some(_), Verdict::Pass) => promote.push(t.clone()),
            (Some(_), _) => pending += 1,
        }
    }
    for t in table.status.keys() {
        if only.is_none() && !tests.contains(t) {
            failures.push(format!("{t}: in tests/missingno.toml but not a self-test in the suite"));
        }
    }
    println!("missingno self-tests: {} run, {passed} gated passes, {pending} pending, {} failing", tests.len(), failures.len());
    if !promote.is_empty() {
        println!("pending but passing now (promote to \"pass\"): {}", promote.join(", "));
    }
    assert!(failures.is_empty(), "missingno failures:\n  {}", failures.join("\n  "));
}
