//! CPU unit tests on a flat 64 KiB RAM bus with a cycle log. The exhaustive per-opcode check is
//! the SingleStepTests 6502 suite, driven from coconut-test/tests/singlestep.rs.

use super::*;

pub(crate) struct FlatBus {
    pub mem: Vec<u8>,
    pub log: Vec<(u16, u8, bool)>,
}

impl FlatBus {
    pub fn new() -> Self {
        FlatBus { mem: vec![0; 0x10000], log: Vec::new() }
    }
}

impl CpuBus for FlatBus {
    fn read(&mut self, addr: u16) -> u8 {
        let v = self.mem[addr as usize];
        self.log.push((addr, v, false));
        v
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.mem[addr as usize] = v;
        self.log.push((addr, v, true));
    }
    fn peek(&self, addr: u16) -> u8 {
        self.mem[addr as usize]
    }
}

fn boot(prog: &[u8]) -> (Cpu, FlatBus) {
    let mut bus = FlatBus::new();
    bus.mem[0xF000..0xF000 + prog.len()].copy_from_slice(prog);
    bus.mem[0xFFFC] = 0x00;
    bus.mem[0xFFFD] = 0xF0;
    bus.mem[0xFFFE] = 0x00;
    bus.mem[0xFFFF] = 0xF8; // BRK handler at $F800
    let mut cpu = Cpu::new();
    cpu.step(&mut bus);
    assert_eq!(cpu.pc, 0xF000);
    assert_eq!(cpu.s, 0xFD);
    assert_eq!(bus.log.len(), 7);
    bus.log.clear();
    (cpu, bus)
}

#[test]
fn rmw_dummy_write_and_page_cross_read() {
    // LDX #$FF; LDA $10FF,X (crosses: dummy read $10FE); INC $0200 (read, write old, write new)
    let (mut cpu, mut bus) = boot(&[0xA2, 0xFF, 0xBD, 0xFF, 0x10, 0xEE, 0x00, 0x02]);
    bus.mem[0x11FE] = 0x42;
    bus.mem[0x0200] = 0x07;
    cpu.step(&mut bus);
    bus.log.clear();
    cpu.step(&mut bus);
    assert_eq!(cpu.a, 0x42);
    assert_eq!(bus.log.iter().map(|l| l.0).collect::<Vec<_>>(), vec![0xF002, 0xF003, 0xF004, 0x10FE, 0x11FE]);
    bus.log.clear();
    cpu.step(&mut bus);
    assert_eq!(bus.log[3..], [(0x0200, 0x07, false), (0x0200, 0x07, true), (0x0200, 0x08, true)]);
}

#[test]
fn brk_vectors_through_fffe_with_b_set() {
    let (mut cpu, mut bus) = boot(&[0x00, 0x00, 0xEA]);
    cpu.step(&mut bus);
    assert_eq!(cpu.pc, 0xF800);
    assert_ne!(bus.mem[0x01FB] & B, 0);
    assert_eq!(bus.log.len(), 7);
    assert_eq!(bus.mem[0x01FD], 0xF0);
    assert_eq!(bus.mem[0x01FC], 0x02, "BRK pushes the address after its padding byte");
}

/// Runs `SED; CLC/SEC; LDA #a; ADC/SBC #v` and returns (A, P).
fn decimal(a: u8, v: u8, carry: bool, sub: bool) -> (u8, u8) {
    let op = if sub { 0xE9 } else { 0x69 };
    let (mut cpu, mut bus) = boot(&[0xF8, if carry { 0x38 } else { 0x18 }, 0xA9, a, op, v]);
    for _ in 0..4 {
        cpu.step(&mut bus);
    }
    (cpu.a, cpu.p)
}

#[test]
fn decimal_adc_and_sbc() {
    // Valid BCD: 58 + 46 + 1 = 105 -> 05, carry.
    let (a, p) = decimal(0x58, 0x46, true, false);
    assert_eq!((a, p & C), (0x05, C));
    // 12 + 34 = 46, no carry.
    let (a, p) = decimal(0x12, 0x34, false, false);
    assert_eq!((a, p & C), (0x46, 0));
    // 99 + 1 = 00 carry; Z reflects the binary sum ($9A), so Z is clear on the NMOS part.
    let (a, p) = decimal(0x99, 0x01, false, false);
    assert_eq!((a, p & (C | Z)), (0x00, C));
    // 46 - 12 = 34 (carry set = no borrow).
    let (a, p) = decimal(0x46, 0x12, true, true);
    assert_eq!((a, p & C), (0x34, C));
    // 40 - 13 = 27; 32 - 2 - borrow = 29.
    assert_eq!(decimal(0x40, 0x13, true, true).0, 0x27);
    assert_eq!(decimal(0x32, 0x02, false, true).0, 0x29);
    // 12 - 21 = 91 with a borrow (carry clear).
    let (a, p) = decimal(0x12, 0x21, true, true);
    assert_eq!((a, p & C), (0x91, 0));
}
