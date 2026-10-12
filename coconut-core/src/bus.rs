//! The 2600's bus: 13 address lines and the decode of the Stella Programmer's Guide's memory map.
//!
//! | A12 | A9 | A7 | Device |
//! |---|---|---|---|
//! | 1 | - | - | cartridge ($1000-$1FFF) |
//! | 0 | - | 0 | TIA (writes: A5-A0, reads: A3-A0) |
//! | 0 | 0 | 1 | RIOT RAM (A6-A0) |
//! | 0 | 1 | 1 | RIOT I/O and timer |
//!
//! Every access is one CPU cycle: the TIA runs the cycle's three colour clocks and then sees the
//! access (it lands at the end of the cycle); the RIOT sees the access, then counts the cycle. A read while RDY is low (after a WSYNC write) first waits out whole
//! cycles until the TIA reaches the start of the next line. The TIA drives only D7-D6 (collisions)
//! or D7 (inputs) on a read; the other bits keep what was last on the data bus.

use crate::cart::Cart;
use crate::cpu::CpuBus;
use crate::riot::Riot;
use crate::tia::Tia;

#[cfg(feature = "savestate")]
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "savestate", derive(Serialize, Deserialize))]
pub struct Bus {
    pub tia: Tia,
    pub riot: Riot,
    pub cart: Cart,
    /// The last value on the data bus.
    pub data_bus: u8,
    /// CPU cycles since power-on.
    pub cycles: u64,
    /// Reads of the paddle ports INPT0-3 since the host last cleared it: paddle games poll them
    /// every line, so a host can tell when a game wants paddles.
    #[cfg_attr(feature = "savestate", serde(skip))]
    pub pot_reads: u32,
}

impl Bus {
    pub fn new(cart: Cart) -> Self {
        Bus { tia: Tia::new(), riot: Riot::new(), cart, data_bus: 0, cycles: 0, pot_reads: 0 }
    }

    /// One CPU cycle of time for the TIA and the RIOT.
    #[inline]
    fn tick(&mut self) {
        self.tia.tick();
        self.riot.tick();
        self.cart.idle();
        self.cycles += 1;
    }
}

impl CpuBus for Bus {
    #[inline]
    fn read(&mut self, addr: u16) -> u8 {
        while self.tia.wsync {
            self.tick();
        }
        // The TIA runs the cycle's three clocks first: the access reaches it at the cycle's end.
        self.tia.tick();
        let a = addr & 0x1FFF;
        let v = if a & 0x1000 != 0 {
            self.cart.access(a, self.data_bus, false)
        } else {
            let v = if a & 0x80 == 0 {
                if (0x08..0x0C).contains(&(a & 0x0F)) {
                    self.pot_reads += 1;
                }
                let m = Tia::read_mask(a);
                (self.tia.read(a) & m) | (self.data_bus & !m)
            } else if a & 0x200 == 0 {
                self.riot.ram[(a & 0x7F) as usize]
            } else {
                self.riot.read_io(a)
            };
            self.cart.access(a, v, false)
        };
        self.data_bus = v;
        self.riot.tick();
        self.cycles += 1;
        v
    }

    #[inline]
    fn write(&mut self, addr: u16, v: u8) {
        let a = addr & 0x1FFF;
        if a & 0x1080 == 0 {
            self.tia.tick_writing(a);
        } else {
            self.tia.tick();
        }
        self.data_bus = v;
        if a & 0x1000 == 0 {
            if a & 0x80 == 0 {
                self.tia.write(a, v);
            } else if a & 0x200 == 0 {
                self.riot.ram[(a & 0x7F) as usize] = v;
            } else {
                self.riot.write_io(a, v);
            }
        }
        self.cart.access(a, v, true);
        self.riot.tick();
        self.cycles += 1;
    }

    fn peek(&self, addr: u16) -> u8 {
        let a = addr & 0x1FFF;
        if a & 0x1000 != 0 {
            self.cart.peek(a)
        } else if a & 0x80 == 0 {
            self.tia.read(a)
        } else if a & 0x200 == 0 {
            self.riot.ram[(a & 0x7F) as usize]
        } else {
            self.riot.peek_io(a)
        }
    }
}
