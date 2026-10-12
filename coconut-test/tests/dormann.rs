//! Klaus Dormann's 6502 functional test (GPL-3.0; fetched by scripts/fetch-tests.*, never
//! committed) on a flat 64K RAM: every instruction, addressing mode and flag, decimal mode
//! included (the binary is built with `disable_decimal = 0`). The program loads at $0000 and
//! starts at $0400; it ends in a `jmp *` trap, at $3469 on success (its listing), anywhere else
//! on a failure.

use coconut_core::cpu::{Cpu, CpuBus};

const SUCCESS: u16 = 0x3469;

struct Flat(Vec<u8>);

impl CpuBus for Flat {
    fn read(&mut self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.0[addr as usize] = v;
    }
    fn peek(&self, addr: u16) -> u8 {
        self.0[addr as usize]
    }
}

#[test]
fn dormann_functional_test() {
    let Some(dir) = coconut_test::tests_dir() else {
        eprintln!("skipped: COCONUT_TESTS_DIR unset");
        return;
    };
    let path = dir.join("dormann/6502_functional_test.bin");
    let Ok(image) = std::fs::read(&path) else {
        assert!(std::env::var("COCONUT_TESTS_REQUIRED").as_deref() != Ok("1"), "{} missing (scripts/fetch-tests.ps1)", path.display());
        eprintln!("skipped: {} missing", path.display());
        return;
    };
    assert_eq!(image.len(), 0x10000);
    let mut bus = Flat(image);
    let mut cpu = Cpu::at(0x0400);
    let mut steps: u64 = 0;
    loop {
        let pc = cpu.pc;
        cpu.step(&mut bus);
        steps += 1;
        if cpu.pc == pc {
            break;
        }
        assert!(steps < 100_000_000, "no trap after {steps} instructions (pc {:04x})", cpu.pc);
    }
    println!("Dormann: trapped at ${:04X} after {steps} instructions", cpu.pc);
    assert_eq!(cpu.pc, SUCCESS, "failure trap at ${:04X} (test case byte $0200 = {:02X})", cpu.pc, bus.0[0x200]);
}
