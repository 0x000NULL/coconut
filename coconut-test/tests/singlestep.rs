//! SingleStepTests 6502 (`65x02/6502/v1`, MIT): for every opcode, single-instruction cases with
//! the exact bus cycle list. Each case checks the final registers, memory, and every cycle's
//! address, value and direction.
//!
//! CI fetches only the head of each file (its first 1000 cases, `scripts/sst-files.txt`) into
//! `$COCONUT_TESTS_DIR/65x02-head/6502/v1`; a full clone at `$COCONUT_TESTS_DIR/65x02/6502/v1`
//! is used instead when present. By default the first 1000 cases of each file run;
//! `COCONUT_SST_FULL=1` runs all 10,000 (full clone only). `COCONUT_SST_OP=69` runs one opcode.
//!
//! Exclusions (docs/COMPAT.md "CPU"): the 12 KIL opcodes, which the vectors model as stopping the
//! clock (Coconut keeps re-reading $FFFF so time goes on).

use coconut_core::cpu::{Cpu, CpuBus};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Deserialize)]
struct State {
    pc: u16,
    s: u8,
    a: u8,
    x: u8,
    y: u8,
    p: u8,
    ram: Vec<(u16, u8)>,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    initial: State,
    #[serde(rename = "final")]
    fin: State,
    cycles: Vec<(u16, u8, String)>,
}

struct Ram {
    mem: HashMap<u16, u8>,
    log: Vec<(u16, u8, bool)>,
}

impl CpuBus for Ram {
    fn read(&mut self, addr: u16) -> u8 {
        let v = *self.mem.get(&addr).unwrap_or(&0);
        self.log.push((addr, v, false));
        v
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem.insert(addr, v);
        self.log.push((addr, v, true));
    }
    fn peek(&self, addr: u16) -> u8 {
        *self.mem.get(&addr).unwrap_or(&0)
    }
}

const KIL: [u8; 12] = [0x02, 0x12, 0x22, 0x32, 0x42, 0x52, 0x62, 0x72, 0x92, 0xB2, 0xD2, 0xF2];

fn run_case(c: &Case) -> Result<(), String> {
    let i = &c.initial;
    let mut cpu = Cpu::at(i.pc);
    cpu.a = i.a;
    cpu.x = i.x;
    cpu.y = i.y;
    cpu.s = i.s;
    cpu.p = i.p;
    let mut bus = Ram { mem: i.ram.iter().copied().collect(), log: Vec::new() };
    cpu.step(&mut bus);
    let f = &c.fin;
    let got = (cpu.pc, cpu.s, cpu.a, cpu.x, cpu.y, cpu.p);
    let want = (f.pc, f.s, f.a, f.x, f.y, f.p);
    if got != want {
        return Err(format!("regs (pc,s,a,x,y,p) got {got:02X?} want {want:02X?}"));
    }
    for &(addr, v) in &f.ram {
        let m = bus.peek(addr);
        if m != v {
            return Err(format!("ram[{addr:04X}] = {m:02X}, want {v:02X}"));
        }
    }
    let want_cycles: Vec<(u16, u8, bool)> = c.cycles.iter().map(|(a, v, k)| (*a, *v, k == "write")).collect();
    if bus.log != want_cycles {
        return Err(format!("cycles\n   got {:04X?}\n  want {:04X?}", bus.log, want_cycles));
    }
    Ok(())
}

/// The cases of a file, or of its head: every complete top-level object of the array, at most
/// `limit` of them. (The heads end right after a case, so no case is cut short.)
fn parse_cases(text: &str, limit: usize) -> Vec<Case> {
    let b = text.as_bytes();
    let (mut depth, mut start, mut in_str) = (0usize, 0usize, false);
    let mut out = Vec::new();
    for (i, &c) in b.iter().enumerate() {
        if in_str {
            in_str = c != b'"';
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    out.push(serde_json::from_str(&text[start..=i]).unwrap_or_else(|e| panic!("case {}: {e}", out.len())));
                    if out.len() == limit {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn sst_dir() -> Option<(PathBuf, bool)> {
    let base = coconut_test::tests_dir()?;
    let full = base.join("65x02/6502/v1");
    if full.exists() {
        return Some((full, true));
    }
    let head = base.join("65x02-head/6502/v1");
    if head.exists() {
        return Some((head, false));
    }
    if std::env::var("COCONUT_TESTS_REQUIRED").as_deref() == Ok("1") {
        panic!("{} missing (scripts/fetch-tests.ps1) and COCONUT_TESTS_REQUIRED=1", head.display());
    }
    None
}

#[test]
fn singlestep_6502() {
    let Some((dir, is_full)) = sst_dir() else {
        eprintln!("skipped: COCONUT_TESTS_DIR unset or the 6502 SingleStepTests are missing");
        return;
    };
    let want_full = std::env::var("COCONUT_SST_FULL").as_deref() == Ok("1");
    assert!(!want_full || is_full, "COCONUT_SST_FULL=1 needs the full clone in $COCONUT_TESTS_DIR/65x02");
    let limit = if want_full { usize::MAX } else { 1000 };
    let only: Option<u8> = std::env::var("COCONUT_SST_OP").ok().and_then(|s| u8::from_str_radix(&s, 16).ok());
    let mut failed_ops = Vec::new();
    let mut total = 0;
    for op in 0..=255u8 {
        if KIL.contains(&op) || only.is_some_and(|o| o != op) {
            continue;
        }
        let path = dir.join(format!("{op:02x}.json"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let cases = parse_cases(&text, limit);
        assert!(cases.len() >= 1000.min(limit), "{}: only {} cases", path.display(), cases.len());
        let mut fails = 0;
        let mut first = None;
        for c in &cases {
            total += 1;
            if let Err(e) = run_case(c) {
                fails += 1;
                first.get_or_insert_with(|| format!("{}: {e}", c.name));
            }
        }
        if fails > 0 {
            failed_ops.push(format!("${op:02X}: {fails} failed, first: {}", first.unwrap()));
        }
    }
    println!("SingleStepTests 6502: {total} cases, {} opcodes failing", failed_ops.len());
    assert!(failed_ops.is_empty(), "{} opcodes failed ({total} cases run):\n{}", failed_ops.len(), failed_ops.join("\n"));
}
