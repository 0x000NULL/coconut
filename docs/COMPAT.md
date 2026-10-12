# Compatibility

Every test ROM and title checked, with its result. Each failure states its cause. Goldens live
in `tests/golden.toml` (test ROMs) and `tests/compat.toml` (titles, with xxh3 frame checkpoints
after scripted input); a golden is pinned only after review of a contact
sheet of the PNGs. The PNGs of commercial titles are never committed.

**Summary (2026-10-12, M1):** the 6507 passes the SingleStepTests 6502 heads (244,000 cases, every
opcode but the 12 KILs) and Dormann's functional test; the RIOT passes all 11 of
missingno-vcs-tests' RIOT self-tests. The TIA has timing, VSYNC/VBLANK, WSYNC, the background and
the playfield; players, missiles, the ball, HMOVE, collisions (M2) and sound (M4) are to come.

## The suite

| Test | Where | Result |
|---|---|---|
| CPU unit tests (RMW dummy write, page-cross read, BRK, decimal ADC/SBC) | coconut-core `cpu::tests` | PASS |
| SingleStepTests 6502 (first 1000 cases of each of 244 opcodes; registers, RAM, every bus cycle) | coconut-test/tests/singlestep.rs | PASS, 244,000 cases. `COCONUT_SST_FULL=1` (full clone) runs all 10,000 a file |
| Klaus Dormann 6502 functional test (decimal mode on) | coconut-test/tests/dormann.rs | PASS (success trap $3469 after 30,646,177 instructions) |
| missingno-vcs-tests self-tests (NTSC builds; RAM verdicts) | coconut-test/tests/missingno.rs + tests/missingno.toml | 54 gated passes, 43 pending (M5 cartridge schemes, M7 merged HMOVE pulses), 0 failing |
| RIOT unit tests (timer start and underflow, ports) | coconut-core `riot::tests` | PASS |
| Bankswitch detection (sizes, signatures, Superchip) | coconut-core `cart::detect::tests` | PASS |
| hello.a26 reaches its first VSYNC; 262-line frames | coconut-test/tests/own_roms.rs | PASS |
| `coconut --headless` end to end | coconut-frontend/tests/headless.rs | PASS |
| Save states round-trip (frames after a load repeat the frames after the save; the state bytes match again) | coconut-test/tests/savestate.rs | PASS: hello always; Pitfall! (4K), Solaris (F6), Kaboom! (2K) with COCONUT_ROMS |
| Pitfall! through the frontend: its input mask reaches the reviewed `running` checkpoint, and a slot file round-trips | coconut-frontend `app::tests::pitfall_plays_with_the_joystick_and_a_slot_round_trips` (COCONUT_ROMS) | PASS |
| Frontend (library, game window and pause panel, switches, slots, settings, rewind, run-ahead, renders, sound length) | coconut-frontend unit tests | PASS (106) |
| TIA audio: every AUDC row's period, the div-31 duty, AUDF division, the resampler's length and DC block, no allocation while running | coconut-core `audio::tests` | PASS |
| TIA audio by ear (Pitfall!, River Raid; Pitfall II's DPC music after M5) | FLACs for the listening pass (`coconut-test --wav`, tests/inputs/listen-*.toml) | M4: sent for review |
| TIA screenshot goldens (hello + 27 missingno screenshot tests, frame 60) | coconut-test/tests/golden.rs + tests/golden.toml | 16 pinned, PASS; 12 held `pending = "M7: ..."` (below) |
| Title checkpoints (scripted input, from COCONUT_ROMS) | coconut-test/tests/compat.rs + tests/compat.toml | 10 pinned, PASS |

## CPU

Exclusions from the SingleStepTests: the 12 KIL/JAM opcodes ($02 $12 $22 $32 $42 $52 $62 $72 $92
$B2 $D2 $F2), which the vectors model as stopping the clock; Coconut keeps re-reading $FFFF so the
TIA and RIOT go on. ANE ($8B) and LXA ($AB) are unstable on hardware; both use the magic constant
$EE, the vectors' value, and pass.

## missingno-vcs-tests

`tests/missingno.toml` lists every self-test (96, the Supercharger `ar-*` ones excluded) with
`"pass"` (gated) or the milestone that owns it. Gated at M1:

- riot: io-mirrors, io-output, io-ports, pa7-edge, pa7-polarity, ram, ram-mirrors, timer,
  timer-divisors, timer-underflow-read, timer-vblank-spin (all 11)
- cpu: floating-bus, open-bus, rmw-wsync, stack-aliases-ram
- tia-timing: wsync, wsync-line-end
- cartridge: bank-f4, bank-f6, bank-f8, mirror-2k, power-on-bank, ram-superchip
- harness: sanity

Gated at M2: cpu/partial-drive, cpu/rmw-strobe, cpu/stack-aliases-tia, and every collision,
tia-render and tia-timing self-test except the six below.

Pending M7 (the serialiser effects of merged HMOVE pulses): collision/latency-swallow (part B),
merge-delivery, merge-delivery-replant, merge-delivery-stretch, merge-delivery-train, stuck-drift.

Pending M5: the cartridge
tests for schemes not written yet (M5), including DPC (whose test images are 10,496 bytes, one
more than the Pitfall II dump: detection is widened in M5), and schemes outside v1.0 (BF, DF,
SB, 03E0, 0FA0, FC, Jane, MDM, WD: M5 decides whether each is in scope, and records it here).

### Screenshot tests

missingno's `_ntsc.png` references are another emulator's renders and are never used (CLEAN-ROOM).
Each screenshot test was checked against its own header's description, then reviewed on a contact
sheet (M2, 592d7c1) and pinned.

Pinned (match their headers): hello, calibration, colors, draw-delay, object-priority,
pf-priority, score-mode, hmove-comb, hmove-late, hmove-line-end, hmove-rewrite-race,
midline-color, midline-grp, midline-resp, midline-vblank, nusiz-draw.

Held with `pending = "M7: ..."` (hash recorded, not checked), to be re-reviewed at M7:

- hmove-values: the re-home rows. Bands 1-2 are blank where in-flight start pipelines (which
  begin 4 clocks before the pixel) should re-phase them to x=17. The settled columns match.
- midline-pf: the playfield cell sampling phase is unverified.
- hmove-live-reach, hmove-live-seam, hmove-strobe-line (strobe rows) and every hmove-stuck-* test
  (grid, latch, player, release, stretch, widths): their drift-beat (widen/swallow) rows depend on
  the merged-pulse serialiser. Their displacements match the headers.
- hmove-stuck-straddle: its NTSC binary is byte-identical to hmove-stuck-player (same hash), so it
  carries no independent evidence.

## TIA model

- Objects: a 160-state counter each; start decodes at the wrap and at copies 16/32/64; start
  delays 2 (missile, ball), 3 (player), 4 (stretched player).
- RESPx/RESMx/RESBL: the counter is planted at the first motion clock at or after E+2; the plant
  fires the start decode unless the strobe covers it (clocks E+1..E+2; the ball always fires); a
  pending start rides through. RESMP plants the missile as the player's scan reaches bit 2.
- HMOVE: a ripple counter from 15, first step at the first slot at or after E+7 on the hpos%4==1
  grid; an object stops when the counter equals its latched HM nibble ^ 7, compared with HM as it
  stood 3 clocks before the slot. HMOVE sets the comb latch, sampled at clock 64 (HBLANK ends at
  76 instead of 68) and cleared at 225. Pulses in HBLANK are real motion clocks; in the visible
  span an extra pulse merges with the regular clock.
- Collisions latch whenever VBLANK is off, HBLANK included. The playfield is latched per 4-clock
  cell. RSYNC: HBLANK starts in the cycle's last clock; the line restarts at its end.
- TIA writes land at the end of the CPU cycle; reads drive only D7-D6 (collisions) or D7 (inputs).

## The picture

The core's frame runs from one VSYNC to the next (262 lines on NTSC, VBLANK and overscan
included); goldens hash all of it. The frontend shows a fixed window anchored at the VSYNC, so a
game with an odd line count keeps a steady picture: NTSC lines 33-238 (206 lines: the Stella
guide's 192 picture lines start 40 lines after the VSYNC, so seven lines of margin each side),
PAL/SECAM lines 37-286 (250, provisional until M7). Shown at 4:3, the 160 columns by 206 lines
are the documented pixel aspect: a TIA pixel is one colour clock (3.58 MHz) wide, 12/7 of a
line's height. The exit titles' picture lines all fall in the NTSC window (39-237) except Space
Invaders' ground strip, drawn on to line 259, whose lower part a TV's overscan would hide too.

## Audio

`coconut-core/src/audio.rs`, from the Stella Programmer's Guide's AUDC/AUDF/AUDV description;
the model and its constants are Coconut's own (module docs):

- Two audio clocks a line, 114 colour clocks apart (31.4 kHz NTSC); a channel's divider passes
  one pulse in AUDF + 1.
- AUDC as two stages: D1-D0 what clocks the output (every pulse; the divide-by-31, two pulses in
  31 at 13 and 18; the 5-bit poly), D3-D2 the output (4-bit poly; divide by 2; the 9-bit, 5-bit
  or div-31 square; divide by 6). AUDC 0 and 11 hold the output at 1. Periods in divider pulses:
  1: 15, 2 and 3: 465, 4/5: 2, 6/10: 31 (a 13/18 square), 7: 31, 8: 511, 9: 31, 12/13: 6,
  14: 93, 15: 93.
- Polys: x^4+x^3+1, x^5+x^3+1, x^9+x^5+1 (maximal), all bits 1 at power-on.
- Mix: the two levels add (0-30), a one-pole DC block near 20 Hz (the output coupling), 1000 a
  level (no clipping, even from silence to both channels at full volume). Resampled to 44.1 kHz
  by a box filter (each output sample the average of the TIA's levels over its span).
- The sound is in a save state; the levels not yet drained are not (a state is taken between
  frames). Round trips check the sound after a load matches sample for sample.

Silence on many games is AUDC 0 with a volume: a constant level, which the DC block removes.
Pitfall! running into the brick wall underground plays a 4-bit-poly scrape (AUDC1 = 1 for most
of each frame), not a fault.

## Own test ROMs (tests/roms, MIT)

| ROM | Checks |
|---|---|
| hello.a26 | 262 lines a frame by VSYNC and the RIOT timer; twelve background bands; "HELLO" in the playfield; a ball (player 0) moved by the left joystick, red while fire is held. The apps' golden (its 60-frame hash is pinned at M6, after review) |

## Bankswitching

Detected from size and signatures (`coconut-core/src/cart/detect.rs`). Mappers present at M0:
2K, 4K, F8, F6, F4 and their Superchip variants. The rest (FE, E0, 3F, 3E, FA, E7, UA, DPC, 0840,
EF, F0) are detected and refused with "not supported yet" until M5. No sha1 overrides yet.

## Palettes

Computed (`coconut-core/src/palette.rs`): NTSC hue 1 (gold) at 160 degrees in the UV plane, each
hue 360/14 degrees later, saturation 0.21, eight luminance steps from Y 0.03 to 0.93. Tuned in M2
so the Stella Programmer's Guide's colour names fall in place (2 orange, 4 pink, 5 purple, 7-8
blue, 10 turquoise, 12 green); the titles read right on the reviewed M2 sheet. PAL and SECAM are
provisional until M7.

## Titles

Checkpoints in `tests/compat.toml`, pinned after review at M2 (PNGs are game art and never
committed; `COCONUT_COMPAT_RECORD=1` writes them to target/compat):

- Pitfall!: title, running and underground (`pitfall-run.toml`).
- Adventure: power-on, then the gold castle after RESET (`reset-at-120.toml`).
- Space Invaders: attract, then the game after RESET.
- River Raid, Solaris and Kaboom! at frame 300.

Space Invaders' attract shot has short black dashes down the left edge. They are HMOVE blanks
(the comb): `cargo run --example hmove_lines -- <rom> 100` lists the lines whose blank an HMOVE
extended (22, 59, 61, 67, 85, 103, 121, 139, 157, 172-194 every second line, 216, 219, 233). Line
22 is in VBLANK, and the other 23 are exactly the PNG's rows with black pixels 0-7 against the
green background. In the game shot the background behind those rows is black, so the same blanks
don't show (only line 233 does).

| Title | sha1 | Scheme | M2 |
|---|---|---|---|
| Adventure (USA) | e07e48d463d30321239a8acc00c490f27f1f7422 | 4K | renders; RESET starts at the gold castle with the key |
| Kaboom! (USA) | 40d4df4f8e4a69a299ae7678c17e72bedeb70105 | 2K | title renders (paddles at M5) |
| Pitfall! (USA) | 8d525480445d48cc48460dc666ebad78c8fb7b73 | 4K | renders; the scripted run and fall play correctly |
| Pitfall II - Lost Caverns (USA) | 920cfbd517764ad3fa6a7425c031bd72dc7d927c | DPC (10495 bytes) | refused until M5 |
| River Raid (USA) | 40329780402f8247f294fe884ffc56cc3da0c62d | 4K | attract mode renders |
| Solaris (USA) | 33b16fbc95c2cdc52d84d98ca471f10dae3f9dbf | F6 | title renders |
| Space Invaders (USA) | 31d9668fe5812c3d2e076987ca327ac6b2e280bf | 4K | attract and game render |
