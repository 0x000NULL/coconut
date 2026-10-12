//! The 6507: a 6502 die (NMOS, decimal mode working) in a 28-pin package with 13 address lines
//! and no /IRQ or /NMI pin. Cycle by cycle.
//!
//! Adapted from Crabapple's 2A03 core (see docs/CLEAN-ROOM.md "Inherited code"). What changed:
//! decimal mode is back (the 2A03 cut it; 2600 games keep scores in BCD), the interrupt pins and
//! their sampling are gone (BRK still vectors through $FFFE), and so is the DMA hook.
//!
//! Contract with the bus: every call to [`CpuBus::read`] or [`CpuBus::write`] is exactly one CPU
//! cycle, including the dummy reads and writes the real chip performs. The CPU keeps 16-bit
//! addresses internally (the program counter really is 16 bits wide); the bus decodes only
//! A0-A12. RDY (TIA WSYNC) is the bus's business too: a halted read cycle simply takes longer
//! (the 6502 ignores RDY on write cycles, and WSYNC is always written by a store whose next cycle
//! is a read).

mod ops;
pub mod trace;

#[cfg(feature = "savestate")]
use serde::{Deserialize, Serialize};

pub const C: u8 = 0x01;
pub const Z: u8 = 0x02;
pub const I: u8 = 0x04;
pub const D: u8 = 0x08;
pub const B: u8 = 0x10;
pub const U: u8 = 0x20;
pub const V: u8 = 0x40;
pub const N: u8 = 0x80;

pub const RESET_VECTOR: u16 = 0xFFFC;
pub const IRQ_VECTOR: u16 = 0xFFFE;

/// What the CPU sees of the rest of the machine.
pub trait CpuBus {
    /// One read cycle (stretched while RDY is low).
    fn read(&mut self, addr: u16) -> u8;
    /// One write cycle.
    fn write(&mut self, addr: u16, v: u8);
    /// Side-effect-free read for tracing and debugging.
    fn peek(&self, addr: u16) -> u8;
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Cpu {
    pub a: u8,
    pub x: u8,
    pub y: u8,
    pub s: u8,
    pub p: u8,
    pub pc: u16,
    /// Executed a KIL/JAM opcode; only reset recovers.
    pub jammed: bool,
    pub instr_count: u64,
    /// Set by the reset line; the next `step` runs the reset sequence.
    pending_reset: bool,
}

impl Default for Cpu {
    fn default() -> Self {
        Self::new()
    }
}

impl Cpu {
    /// Power-on state. Call [`Cpu::request_reset`] (or let the first `step` do it) to fetch the vector.
    pub fn new() -> Self {
        Cpu { a: 0, x: 0, y: 0, s: 0, p: I | U, pc: 0, jammed: false, instr_count: 0, pending_reset: true }
    }

    /// A CPU that starts executing at `pc` immediately (no reset sequence): for test vectors.
    pub fn at(pc: u16) -> Self {
        Cpu { pc, pending_reset: false, ..Cpu::new() }
    }

    /// Request a reset; the sequence (7 cycles) runs on the next `step`.
    pub fn request_reset(&mut self) {
        self.pending_reset = true;
    }

    /// Run one instruction or one reset sequence.
    pub fn step(&mut self, bus: &mut impl CpuBus) {
        if self.pending_reset {
            self.pending_reset = false;
            self.reset_sequence(bus);
            return;
        }
        if self.jammed {
            // The bus keeps cycling on a jammed 6502 (it re-reads $FFFF); keep time moving.
            self.rd(bus, 0xFFFF);
            return;
        }
        let op = self.fetch(bus);
        self.execute(op, bus);
        self.instr_count += 1;
    }

    // ---- cycle primitives -------------------------------------------------------------------

    #[inline]
    pub(crate) fn rd(&mut self, bus: &mut impl CpuBus, addr: u16) -> u8 {
        bus.read(addr)
    }

    #[inline]
    pub(crate) fn wr(&mut self, bus: &mut impl CpuBus, addr: u16, v: u8) {
        bus.write(addr, v);
    }

    #[inline]
    pub(crate) fn fetch(&mut self, bus: &mut impl CpuBus) -> u8 {
        let v = self.rd(bus, self.pc);
        self.pc = self.pc.wrapping_add(1);
        v
    }

    #[inline]
    pub(crate) fn push(&mut self, bus: &mut impl CpuBus, v: u8) {
        self.wr(bus, 0x100 | self.s as u16, v);
        self.s = self.s.wrapping_sub(1);
    }

    #[inline]
    pub(crate) fn pull(&mut self, bus: &mut impl CpuBus) -> u8 {
        self.s = self.s.wrapping_add(1);
        self.rd(bus, 0x100 | self.s as u16)
    }

    #[inline]
    pub(crate) fn set_nz(&mut self, v: u8) {
        self.p = (self.p & !(N | Z)) | (v & N) | if v == 0 { Z } else { 0 };
    }

    #[inline]
    pub(crate) fn flag(&mut self, f: u8, on: bool) {
        if on { self.p |= f } else { self.p &= !f }
    }

    // ---- sequences --------------------------------------------------------------------------

    fn reset_sequence(&mut self, bus: &mut impl CpuBus) {
        // Same shape as an interrupt, but the three stack cycles are reads (writes suppressed).
        self.rd(bus, self.pc);
        self.rd(bus, self.pc);
        for _ in 0..3 {
            self.rd(bus, 0x100 | self.s as u16);
            self.s = self.s.wrapping_sub(1);
        }
        self.p |= I;
        let lo = self.rd(bus, RESET_VECTOR) as u16;
        let hi = self.rd(bus, RESET_VECTOR + 1) as u16;
        self.pc = hi << 8 | lo;
        self.jammed = false;
    }

    /// BRK (opcode already fetched): the padding byte, three pushes, the $FFFE vector.
    pub(crate) fn brk(&mut self, bus: &mut impl CpuBus) {
        self.fetch(bus);
        self.push(bus, (self.pc >> 8) as u8);
        self.push(bus, self.pc as u8);
        self.push(bus, self.p | U | B);
        self.p |= I;
        let lo = self.rd(bus, IRQ_VECTOR) as u16;
        let hi = self.rd(bus, IRQ_VECTOR + 1) as u16;
        self.pc = hi << 8 | lo;
    }
}

#[cfg(test)]
mod tests;
