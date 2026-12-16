# Sources

Coconut is written from hardware documentation and test-ROM sources only. It never copies
emulator source, and it needs no BIOS (the 2600 has none). This file records every source Coconut
uses, every third-party crate and its licence, and every known exposure to emulator source.

Most of the code is written by an AI coding agent. The lists below are the rules it worked
under: what it could open and what it could not. They cover what was read while the code was
written. What a model saw in training can't be checked the same way.

## Off-limits

**Stella, Gopher2600, z26, MAME's a2600 driver, ares, 6502.ts / Stellerator, js2600**, and any other
2600 emulator, with their forks, ports and wrappers: no source, no commit diffs, no issue threads
that quote code. Palette tables published by those projects are off-limits too (Coconut computes
its own, `coconut-core/src/palette.rs`). When a search result lands inside one of those
repositories (a test ROM vendored in an emulator's tree, say), the file is not opened: the test
ROM is fetched from its own repository instead, or not at all.

## Allowed sources

| Source | Used for |
|---|---|
| *Stella Programmer's Guide* (Steve Wright, 1979) | memory map, TIA and PIA registers, timing (228 clocks a line, 3 a CPU cycle), WSYNC/RDY, VSYNC/VBLANK, the playfield, the colour table's hue and luminance layout, INPT0-5, the console switches |
| Andrew Towers' *TIA Hardware Notes* | the TIA's counters, RSYNC, HMOVE, object start-up delays (M2/M7) |
| MOS 6502 / 6507 and 6532 (RIOT) datasheets | the CPU's bus cycles, the 6507 pinout (13 address lines, no /IRQ or /NMI), the RIOT's address decode, ports, timer and PA7 edge detector |
| Bruce Clark, "Decimal Mode" (6502.org tutorial, appendix A) | NMOS ADC/SBC in decimal mode: accumulator and flag rules (`cpu/ops.rs`) |
| "No More Secrets" (NMOS 6510 unintended opcodes, a public document) | ARR in decimal mode (`cpu/ops.rs`) |
| Kevin Horton's bankswitching write-up and the AtariAge hardware posts on bankswitching | the schemes' hotspots and the detection signatures (`cart/detect.rs`) |
| US Patents 4,368,515 and 4,432,067 (Atari bankswitching), 4,485,457 (CBS RAM Plus), 4,644,495 (Activision DPC) | the hotspot timing, FA's D0 gate, the DPC's registers, fetchers, flag comparators, RNG, music and draw-line (`cart/mod.rs`, `cart/dpc.rs`) |
| AtariAge forum, "How exactly does the Pitfall 2 DPC work?" (topic 144075, a hardware description) | the ~20 kHz figure for the DPC's music clock, used only to pick which in-tune clock (COMPAT "DPC") |
| TomHarte's SingleStepTests/65x02, `6502/v1` (MIT; commit 2f6980a, `scripts/sst-pin.txt`) | per-instruction register, memory and bus-cycle expectations. Data; Coconut reads the JSON heads (first 1000 cases a file) |
| Klaus Dormann's 6502 functional test (GPL-3.0-or-later; commit 7954e2d, the 64K binary SHA-256 pinned in `scripts/fetch-tests.*`) | CPU gate. Fetched at test time, never committed or shipped; its listing gives the success trap ($3469) |
| ajoneil/missingno-vcs-tests (MIT; commit 891c079), built from its own `.asm` with the pinned dasm; its `colors_pal_capture.png` (an RF capture of a real PAL console) measured for the PAL hue angles (M7) | RIOT, CPU-bus, TIA, collision and cartridge self-tests; its bank-* and dpc-* headers describe each scheme's decode (M5). Each `.asm` header documents the hardware behaviour it checks (verified on a PAL console, July 2026, per its README); Coconut reads the headers as test-ROM sources and gates on the ROMs' own RAM verdicts |

Audio (M4): the Stella Programmer's Guide's sound section (AUDC's sixteen rows, AUDF dividing
the ~30 kHz clock by 1-32, AUDV) is the source; the two-stage reading of AUDC, the poly taps
(maximal-length polynomials of the stated lengths), the div-31's 13/18 split, the mixing, the DC
block and the resampler are Coconut's own choices, recorded in COMPAT "Audio". No emulator's
sound code or tables were used.

Bankswitching and the DPC (M5): the mappers follow the sources above. The DPC's oscillator
value is Coconut's own fit of the music's note periods to equal temperament; the paddle charge
span is calibrated on Kaboom! itself. No emulator's mapper code, DPC code or constants were used.

## Inherited code: the 6502 from Crabapple

`coconut-core/src/cpu/` is a **copy** of Crabapple's 2A03 core (the crabapple repository's `nes-core/src/cpu`:
`mod.rs`, `ops.rs`, `tests.rs`, `trace.rs` as of Crabapple commit bb2abd0, copied 2026-10-12;
Crabapple itself is unchanged). Crabapple's core was written from the nesdev wiki and the 6502
datasheets, and pinned by the SingleStepTests 65x02 `nes6502` vectors and blargg's test ROMs (test
data, not emulator code). What changed in the copy:

- **Decimal mode added** (the 2A03 has it cut): ADC/SBC (and so RRA/ISC) from Clark's appendix A,
  ARR from "No More Secrets".
- **Interrupt pins removed**: the 6507 has no /IRQ or /NMI, so the NMI/IRQ sampling, the branch
  poll quirk and the interrupt sequence went; BRK keeps its own sequence through $FFFE.
- **The DMA hook removed** (`take_dma`, the SH* DMA case): the 2600 has no DMA.
- LXA's magic constant is $EE (the 6502 vectors' value) where Crabapple uses $FF for blargg's NES
  test.
- `trace.rs` prints the TIA's line and colour clock where Crabapple printed the PPU's.

## Inherited code: the frontend from Fig

`coconut-frontend/src/` is a **copy** of Fig's frontend (the fig repository's `fig-frontend/src` as of
2026-10-12, itself ported from Pear's; Fig is unchanged), on the shared basket crates. It holds
no emulator code. What changed in the copy:

- `glue.rs`, `input.rs`, `config.rs`, `main.rs` rewritten for the 2600: the visible window of the
  VSYNC-to-VSYNC frame, the joystick and console-switch mask in CORE-ABI's order, the `CCNT` slot
  format, the 2600's frame rates.
- The PS1-only parts removed: memory cards (and Settings › Autosave), the DualShock, rumble,
  multi-disc sets and playlists, the Analog and next-disc hotkeys.
- Added: the console's switches (the pause panel's Select / Reset buttons, TV TYPE and both
  difficulty switches; the L / R buttons flip the difficulties; F8 flips TV TYPE).
- `assets/drawings/controller-controls.svg` redrawn (a CX40-style joystick and the switch
  strip, Coconut's own drawing); the library's television is still Fig's; at M8 the jewel cases gave way to Coconut's own
  2600 cartridge drawing (`draw_cart`).

### missingno-vcs-tests: what is used and what is not

The suite was developed alongside the missingno emulator. Coconut uses only the test repository:
its sources, headers and the verdicts the ROMs compute themselves. **Not used:** the missingno
emulator's repository (never opened; it also holds prebuilt copies of the ROMs, which Coconut
builds itself instead), and the suite's reference PNGs (`<test>_ntsc/_pal/_secam.png`), which its
README says are missingno's renders: another emulator's output is not an oracle here. The
`*_pal_capture.png` files are real-console RF captures and may be looked at as hardware evidence;
Coconut's screenshot goldens are its own, pinned after review. The
Supercharger tests (`ar-*`) need the suite's Python wrapper and are not built.

## Tools

| Tool | Licence | Use |
|---|---|---|
| dasm 2.20.14.1 (github.com/dasm-assembler/dasm; release assets SHA-256 pinned in `scripts/dasm-pin.txt`) | GPL-2.0 | assembles Coconut's own test ROMs and missingno-vcs-tests. A build tool: nothing of it is linked into Coconut. Coconut's own ROMs include only `tests/roms/common/coconut.h` (written from the Stella Programmer's Guide); dasm's `machines/atari2600/vcs.h` and `macro.h` (the "standard" companion headers shipped in the dasm release) are used only to build missingno's ROMs, which need them |

## Third-party crates

`coconut-core` has no dependencies by default; its `savestate` feature adds serde and bincode.
Direct dependencies:

| Crate | Licence | Where |
|---|---|---|
| serde 1 | MIT OR Apache-2.0 | coconut-core (savestate), coconut-test |
| bincode 1.3 | MIT | coconut-core (savestate) |
| anyhow 1, clap 4, toml 1, serde_json 1, png 0.18 | MIT OR Apache-2.0 | coconut-test, coconut-frontend |
| minifb 0.29, gilrs 0.11, tiny-skia 0.12, dirs 7, chrono 0.4, windows-sys 0.61 | MIT OR Apache-2.0 / MIT / BSD-3-Clause | coconut-frontend (as in Fig) |
| xxhash-rust 0.8 (xxh3) | BSL-1.0 | coconut-test (frame hashes) |
| zip 8 (deflate through flate2 and zlib-rs) | MIT | coconut-test (carts inside a .zip), coconut-frontend (dev: a zipped test cartridge) |
| sha1_smol 1 | BSD-3-Clause | coconut-test (dev: MANIFEST checks) |
| basket-app, basket-ui, basket-build (fruit-basket v0.6.0) | MIT (our own) | coconut-frontend |

The transitive set (through basket's window, audio and input crates) is all permissive, as in
Fig: MIT / Apache-2.0 / Zlib / ISC / BSD / BSL / Unlicense, plus `option-ext` (MPL-2.0, through
`dirs`, unmodified). coconut-core and coconut-ffi (the mobile build) link none of it.

## Exposures

**SECAM palette (found at M7, 2026-10-12, removed).** The M0 SECAM palette in
`coconut-core/src/palette.rs` was a table of eight specific RGB values (`21 21 FF`, `F0 3C 79`,
`FF 50 FF`, `7F FF 00`, ...) with no recorded source. Its exact values are most likely recalled
from another emulator's SECAM palette, which this record puts off-limits. It was replaced at M7 by
eight colours computed from the publicly documented order (black, blue, red, magenta, green,
cyan, yellow, white) as full primaries, recorded in COMPAT "Palettes". Nothing else from that
table remains. No golden or test depended on it (all goldens are NTSC).

One near miss: a web search for the DPC's oscillator listed a MAME
source file (`bus/vcs/dpc.cpp`) among its results, and the search tool's summary said the file
models the oscillator as a timer without giving a value. The file was not opened. Nothing from
it was used; the clock comes from the fit in COMPAT "DPC".
