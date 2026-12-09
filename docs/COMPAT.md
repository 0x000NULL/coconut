# Compatibility

Every test ROM and title checked, with its result. Each failure states its cause. Goldens live
in `tests/golden.toml` (test ROMs) and `tests/compat.toml` (titles, with xxh3 frame checkpoints
after scripted input); a golden is pinned only after review of a contact
sheet of the PNGs. The PNGs of commercial titles are never committed.

**Summary (v1.0.0, 2026-10-13):** the 6507 passes the SingleStepTests 6502 heads (244,000 cases,
every opcode but the 12 KILs) and Dormann's functional test. 82 missingno-vcs-tests self-tests
pass in their NTSC, PAL and SECAM builds; 15 do not (14 schemes outside v1.0, and
merge-delivery-replant), each with its cause in the M7 failure register. 25 screenshot goldens and
23 title checkpoints pass; the 7 exit titles play (all in-game on the site's compat list), and the
speed gate passed on the A18 Pro and on x86-64. The listening pass found the sound good; the
hand-play is owed (waived for the tag).

## The suite

| Test | Where | Result |
|---|---|---|
| CPU unit tests (RMW dummy write, page-cross read, BRK, decimal ADC/SBC) | coconut-core `cpu::tests` | PASS |
| SingleStepTests 6502 (first 1000 cases of each of 244 opcodes; registers, RAM, every bus cycle) | coconut-test/tests/singlestep.rs | PASS, 244,000 cases. `COCONUT_SST_FULL=1` (full clone) runs all 10,000 a file |
| Klaus Dormann 6502 functional test (decimal mode on) | coconut-test/tests/dormann.rs | PASS (success trap $3469 after 30,646,177 instructions) |
| missingno-vcs-tests self-tests (NTSC builds; RAM verdicts) | coconut-test/tests/missingno.rs + tests/missingno.toml | 82 gated passes in all three regions (NTSC, PAL, SECAM builds), 0 failing; 15 not gated (14 schemes outside v1.0, merge-delivery-replant: the M7 failure register) |
| RIOT unit tests (timer start and underflow, ports) | coconut-core `riot::tests` | PASS |
| Bankswitch detection (sizes, signatures, Superchip) | coconut-core `cart::detect::tests` | PASS |
| Every v1.0 scheme's mapper (E0 slices, 3F residue latch, E7 / FA / Superchip RAM ports, FA's D0 gate, FE's D5 latch, UA, 0840, EF, F0) and the DPC (fetch and wrap, flag edges, RNG law, oscillator period) | coconut-core `cart::tests`, `cart::dpc::tests` | PASS |
| Paddles: Kaboom! turns paddle mode on, the stick and the keys move the buckets, fire is the paddle button; hello stays on the joystick | coconut-frontend `glue::tests::kaboom_plays_with_the_paddle` (COCONUT_ROMS), `a_joystick_game_stays_on_the_joystick` | PASS |
| hello.a26 reaches its first VSYNC; 262-line frames | coconut-test/tests/own_roms.rs | PASS |
| `coconut --headless` end to end | coconut-frontend/tests/headless.rs | PASS |
| Save states round-trip (frames after a load repeat the frames after the save; the state bytes match again) | coconut-test/tests/savestate.rs | PASS: hello always; Pitfall! (4K), Solaris (F6), Kaboom! (2K), Pitfall II (DPC, music playing) with COCONUT_ROMS |
| Pitfall! through the frontend: its input mask reaches the reviewed `running` checkpoint, and a slot file round-trips | coconut-frontend `app::tests::pitfall_plays_with_the_joystick_and_a_slot_round_trips` (COCONUT_ROMS) | PASS |
| Frontend (library, game window and pause panel, switches, slots, settings, rewind, run-ahead, renders, sound length) | coconut-frontend unit tests | PASS (108) |
| TIA audio: every AUDC row's period, the div-31 duty, AUDF division, the resampler's length and DC block, no allocation while running | coconut-core `audio::tests` | PASS |
| TIA audio by ear (Pitfall!, River Raid) | FLACs for the listening pass (`coconut-test --wav`, tests/inputs/listen-*.toml) | PASS: the verdict (2026-10-12): "All of the audio files sounded good" (M4 accepted) |
| DPC music by ear (Pitfall II) | `listen-pitfall2.toml`, `target/listen/coconut-m5-pitfall2.flac` | PASS: the same verdict covers Pitfall II and its pitch (OSC_HZ 19,921 Hz kept) |
| TIA screenshot goldens (hello + 27 missingno screenshot tests, frame 60) | coconut-test/tests/golden.rs + tests/golden.toml | 25 pinned, PASS; 3 held (hmove-values, hmove-stuck-player, -straddle; the M7 failure register) |
| CORE-ABI v1.3 for the apps: NULL safety, frames, 48 kHz audio, states, refusals, the switches on the mask, paddles on the axes (Kaboom!), the frontend's window byte for byte | coconut-ffi/tests/abi.rs (docs/ffi-v1.3.md) | PASS (10, PAL included); golden `cabe7fa3072195f8` pinned (hello, 60 frames) |
| Title checkpoints (scripted input, from COCONUT_ROMS) | coconut-test/tests/compat.rs + tests/compat.toml | 23 pinned, PASS (Pitfall II and Kaboom! with the paddle reviewed at M5); each title's standard (NTSC) and paddle mode checked; River Raid and Solaris play shots pinned at M8 (23 in all) |
| The speed gate: 7 exit titles, best of two under dist, each ending on its frame hash; p99 <= 16.7 ms and >= 59.92 fps | scripts/bench-m8.sh | PASS on the development PC (x86-64) and on the A18 Pro (worst p99 10.78 ms) |
| The site's compat list: every compat.toml entry has a STATUS row | `scripts/site-data.py --self-test` (CI) | PASS |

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

Gated at M5: every cartridge self-test for the v1.0 schemes (bank-0840, 3e, 3e-wide, 3f, e0,
e7, ef, f0, fa, fe, hotspot-window, ua) and all eleven dpc-* tests, beside the M0 ones (f4, f6,
f8, mirror-2k, power-on-bank, ram-superchip).

Post-v1.0, schemes outside v1.0: 03E0, 0FA0, 3E+ (3ep, 3ep-wide), BF, DF, FC, Jane, MDM,
SB, WD, WF8, X07 and CV (ram-cv). Each fails or is refused because Coconut has no such mapper;
none is needed by an exit title. They stay listed in tests/missingno.toml so the suite cannot
grow silently.

### Screenshot tests

missingno's `_ntsc.png` references are another emulator's renders and are never used (CLEAN-ROOM).
Each screenshot test was checked against its own header's description, then reviewed on a contact
sheet (M2, 6d29c7b) and pinned.

Pinned (match their headers): hello, calibration, colors, draw-delay, object-priority,
pf-priority, score-mode, hmove-comb, hmove-late, hmove-line-end, hmove-rewrite-race,
midline-color, midline-grp, midline-resp, midline-vblank, nusiz-draw.

hmove-rewrite-race was re-pinned at M7 (approved): `315dd4d9b33d2b0f` replaces
the M2 hash `c7f3fe88f9149fdb`. The M2 golden was Coconut's own render under a model where a
merged visible-span HMOVE pulse did nothing; the M7 missile rule (a merged pulse with two
start-delay clocks left widens the dot, with one left swallows it) is what the gated self-tests
collision/stuck-drift and collision/latency-swallow require, and the only change is the
drifting missile row (some dots two clocks wide, some missing). Every other golden is unchanged.

At M7 the twelve goldens held since M2 were rendered from their PAL builds under PAL and set
beside missingno's real-console captures of the same tests
(`target/m7/m7-held-goldens-vs-pal-hardware.png`), and reviewed.

Pinned at M7, re-recorded under the M7 model (merged pulses). For each: structure matches
missingno's real-PAL capture; single-clock/single-line detail unverifiable at RF resolution
(about 3.5 capture pixels a line):

- midline-pf (the stripes; the diagonal of PF2 runs stepping left a line at a time)
- hmove-live-reach, hmove-live-seam, hmove-strobe-line (the slopes and strobe rows)
- hmove-stuck-grid (the dash grid), hmove-stuck-latch (the latch column), hmove-stuck-release
  (the release columns), hmove-stuck-stretch and hmove-stuck-widths (the wide central blocks)

Still held (`pending`, hash recorded, not checked):

- hmove-values: the re-home rows of bands 1-4 are wrong (M7 failure register below). The broad
  shape matches the capture; a known-wrong picture is not pinned.
- hmove-stuck-player: our dashes break into "- --" groups where the capture's look smoother.
  RF blur could explain it; a widen/swallow phase difference is as plausible. Unverifiable at
  capture resolution; may stay open at v1.0 if no better source turns up.
- hmove-stuck-straddle: its NTSC binary (the pinned build) is byte-identical to
  hmove-stuck-player's, so it inherits that hold. (Its PAL and SECAM builds do differ.)

## M7 failure register

Every test that does not pass, with its cause as far as it is known (the M7 exit).

| Test | Result | Cause |
|---|---|---|
| missingno collision/merge-delivery-replant | FAIL code $01: observed $0C, expected $4D (legs 1-8 merge-pixel profile) | A quad-width player, a stuck train's merged pulse meeting its start decode, and a RESP0 landing in that decode. No test header gives quad-width merge rules; Coconut's quad player takes a merged advance only in the start decode. Hypothesis: the quad scan follows the double-width rule thinned by its H@2-only stepping (Towers: the 4x scan clock passes 1 in 4), and the reset's plant must keep the merge pixel; not fitted, for want of per-cell evidence |
| golden hmove-values (held) | re-home line of bands 1-4: blank, blank, x=15, blank; expected x=17 each | The header: a missile's start decode begins 4 clocks before its pixel, and a reset landing while that is in flight re-phases the dot 4 clocks after the reset. Coconut's in-flight window is its 2-clock start delay, so a reset landing 2-4 clocks before an old dot misses it. A rule re-phasing a draw whose decode was due within the 4 - delay counter steps fixed band 1 and broke band 0 (reverted): the plant has to be compared against the decode's 4-clock lead in colour clocks, not counter steps. Bands 0 and 5-15 are right |
| golden hmove-stuck-player, hmove-stuck-straddle (held) | unverified | "- --" dash groups against smoother hardware dashes at RF resolution: blur, or a widen/swallow phase difference (above) |
| missingno cartridge/bank-03e0, 0fa0, 3ep, 3ep-wide, bf, df, fc, jane, mdm, sb, wd, wf8, x07, ram-cv | FAIL or not detected | Schemes outside v1.0 (COMPAT "Bankswitching"); post-v1.0 |

Everything else passes: 82 gated missingno self-tests in all three regions, 25 screenshot
goldens, 17 title checkpoints, SST 6502, Dormann, and the unit and ABI tests.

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
  span an extra pulse merges with the regular clock: the counter moves once, but the merged pulse
  offers a second advance (M7, fitted to the missingno merge-delivery*, stuck-drift and
  latency-swallow headers' per-leg cells):
  - a single-width player's pattern scan takes it in the start decode (after the clock the
    decode fired, and not when it would finish the decode: the first bit is never skipped), on
    the first pattern bit at any phase, and while counting only at counter phase 1;
  - a double-width player's scan takes it in the start decode, on the 2nd bit's first clock,
    and from the 4th bit on only at counter phase 3 (the 1st and 3rd bits refuse it); a taken
    advance swallows the scan's natural step two clocks later;
  - a missile with two start-delay clocks left draws its dot a clock wider; with one left the
    dot is swallowed (residues 3 and 2 of stuck-drift);
  - the second advance is applied after the clock's pixel (it first shows at the next clock).
  A reset strobe also suppresses a start decode fired on the clock before the write lands.
  Quadruple-width players take it only in the start decode (no test pins more).
- Collisions latch whenever VBLANK is off, HBLANK included. The playfield is latched per 4-clock
  cell. RSYNC: HBLANK starts in the cycle's last clock; the line restarts at its end.
- TIA writes land at the end of the CPU cycle; reads drive only D7-D6 (collisions) or D7 (inputs).

## The picture

The apps (coconut-ffi) get the same fixed window as the desktop, 160 x 206 NTSC or 160 x 250 PAL
(fixed at create), not each frame's own height as first specified: games
choose their line counts and some change them between screens, so the whole frame would show
VBLANK and jump in size. Approved at M6 (docs/ffi-v1.3.md).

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

The listening verdict (2026-10-12): "All of the audio files sounded good" on the
listening-pass FLACs: Pitfall!, River Raid and Pitfall II (its DPC music). M4 accepted and
closed.

## Own test ROMs (tests/roms, MIT)

| ROM | Checks |
|---|---|
| hello.a26 | 262 lines a frame by VSYNC and the RIOT timer; twelve background bands; "HELLO" in the playfield; a ball (player 0) moved by the left joystick, red while fire is held. The apps' golden (its 60-frame hash is pinned at M6, after review) |

## Bankswitching

Detected from size and signatures (`coconut-core/src/cart/detect.rs`); no sha1 overrides. The
cart sees every bus cycle and maps its 4K window as 32 pages of 128 bytes (ROM, a RAM read port
or a RAM write port), rebuilt on each switch (`cart/mod.rs`). With no R/W line on the edge, a
read of a write port stores the bus residue into the RAM (the ghost write).

| Scheme | Size | Switching | Power-on |
|---|---|---|---|
| 2K, 4K | up to 4K | none (a 2K image mirrors) | |
| F8, F6, F4 (+SC: 128 B RAM, write $1000, read $1080) | 8K, 16K, 32K | any access to $1FF8-9 / $1FF6-9 / $1FF4-B; a hotspot read answers from the bank it selects (US 4,368,515 / 4,432,067) | last bank |
| EF (+SC) | 64K | $1FE0-$1FEF, as F8 | last bank |
| F0 | 64K | each access to $1FF0 steps the bank, 15 wrapping to 0 | bank 0 |
| FA | 12K + 256 B RAM (write $1000, read $1100) | $1FF8-$1FFA, only when D0 of the byte on the bus is 1: the written value, or the old bank's byte on a read (US 4,485,457) | bank 2 |
| E0 | 8K | $1FE0-$1FF7: segment (A4-A3) gets 1K slice (A2-A0); segment 3 is slice 7 | slices 4, 5, 6 |
| E7 | 16K + 2K RAM | $1FE0-6 ROM bank into $1000-$17FF, $1FE7 the 1K RAM (write $1000, read $1400), $1FE8-B the 256 B page (write $1800, read $1900); $1A00-$1FFF is bank 7's top | bank 0 |
| 3F | 2K banks | an access with A12, A7, A6 low arms; if A12 rises on the next cycle the bus residue (the stored value) picks the lower 2K bank, modulo the bank count | bank 0 |
| 3E | 2K banks + 32K RAM | writes to $3F (ROM bank) or $3E (1K RAM bank: read $1000, write $1400) | bank 0 |
| FE | 8K | the cycle after any access to $01FE latches D5 of the bus: 1 bank 0, 0 bank 1 | bank 0 |
| UA | 8K | A12 low, A9 high: A6-A5 = 01 bank 0, 10 bank 1 ($0220 / $0240) | bank 0 |
| 0840 | 8K | A12 low, A11 high: bank = A6 ($0800 / $0840) | bank 0 |
| DPC | 8K F8 + 2K graphics (10,240-10,496 bytes) | F8 hotspots; the chip below | bank 1 |

Detection: 3E needs stores to both $3E and $3F (`85 3E`, `85 3F`); EF an absolute NOP, BIT, LDA
or STA of $1FE0-$1FEF or $FFE0-$FFEF (F0's single hotspot is $1FF0). Power-on banks are undefined
on the hardware; the table's are the ones the games' reset vectors need.

## DPC

`coconut-core/src/cart/dpc.rs`, from US Patent 4,644,495 and the missingno dpc-* headers. The
registers answer $1000-$107F and the A11 mirror $1800-$187F. Direction is A6 alone (no R/W line),
so a write to a read window acts as a read and a read of a write window latches the bus residue.
Eight fetchers: 11-bit down-counters that read the 2K graphics ROM backwards (counter c gives the
byte at $7FF - c), with a flag from two comparators on the low byte (equal to Bottom resets,
equal to Top sets, set wins; a Top write resets first). Read windows: data, data AND flag,
nibble-swapped, bit-reversed, shifted right / left (zero fill), flag. The RNG is the patent's
8-bit LFSR (shift left, new bit 0 = XNOR of bits 3, 4, 5, 7), stepped by each read of
$1000-$1003; a write to $1070-$1077 resets it to 0. Draw-line (DF4) adds Top into its latch on
reads of $1004/$1005 and puts MOVAMT in the high nibble when the add carries.

Music: DF5-DF7 in music mode count their low byte down from Top, reloading after 0, so each flag
is a square wave of period Top + 1 clocks; $1004-$1007 sum them with weights 4, 5, 6 (0-15),
which Pitfall II writes to AUDV0 every line. The clock is the fetcher's read strobe (D5 = 0) or
the cart's RC oscillator (D5 = 1), which the cart runs from the bus cycles it sees (including
those under WSYNC). The oscillator is 19,921 Hz. The patent gives only 15-80 kHz (42 kHz
preferred) and the part varies cart to cart, so the value is fitted: the music's note
periods (Top + 1 = 60, 64, 72, 81, 86, 91, 96, 108, 121, 128, 144, 152, 161, 181, 215) land on
equal temperament at A440 to 5.6 cents RMS at this clock (an E-major scale, A at 110.1 and
218.9 Hz). In-tune clocks repeat every semitone; 19,921 Hz is the one nearest the ~20 kHz an
AtariAge hardware thread reports (CLEAN-ROOM). The listening pass (2026-10-12) found the
music good, so the fit stays.

## Paddles

A paddle is a pot charging a capacitor on INPT0-3: VBLANK D7 grounds them (D7 reads 0), and once
released, INPTx D7 rises after the pot's charge time, counted in lines (`tia.rs` `pot_line`).
`Atari::set_paddle(n, Some(pos))` sets the knob, 0 (fully clockwise) to `PADDLE_MAX` (1000),
as 40 + pos x 140 / 1000 lines; `None` unplugs it (never charges: a joystick game sees no pot).
The span is calibrated on Kaboom!, which reads 46 lines (buckets hard right) to 165 (hard left)
(`cargo run --example paddle_sweep`); other paddle games are checked per game at M8. A paddle's
button is its port's joystick line: paddle 0 on RIGHT (SWCHA D7), paddle 1 on LEFT (D6).

The frontend turns paddle mode on when a game reads INPT0-3 at least 64 times in a frame (a
paddle kernel reads its pot every line; Kaboom! about 180 times), and says so once in a toast.
Then the first pad's left stick X sets the knob outright (past a dead zone), left / right on the
keys or the d-pad turn it (a full turn in a second), and fire is the paddle button. Input
scripts take `paddle = N` on a step and the `PADDLE_FIRE` button.

## Palettes

Computed (`coconut-core/src/palette.rs`): NTSC hue 1 (gold) at 160 degrees in the UV plane, each
hue 360/14 degrees later, saturation 0.21, eight luminance steps from Y 0.03 to 0.93. Tuned in M2
so the Stella Programmer's Guide's colour names fall in place (2 orange, 4 pink, 5 purple, 7-8
blue, 10 turquoise, 12 green); the titles read right on the reviewed M2 sheet.

PAL (M7): hues 0, 1, 14 and 15 grey; hues 2-13 in pairs mirrored about the U axis (PAL's
alternating V phase), the even hue at 180 - theta degrees and the odd one at 180 + theta, theta
from 49.5 degrees (hues 2/3, gold and green) up 24.3 a pair to 171 (12/13, violet and blue).
Measured from missingno-vcs-tests' `colors_pal_capture.png`, an RF capture of a real PAL console
(hardware evidence, not another emulator's render): each hue band's most saturated row,
converted to YUV. The measured angles were 129, 110, 93, 63, 25, 3 (even) and 228, 246, 266,
298, 326, 345 (odd); the model is their straight-line fit. The capture's saturation (about 0.42)
is about twice NTSC's reviewed 0.21, most likely the capture chain; PAL keeps 0.21. Same
luminance steps as NTSC.

SECAM (M7): the hue is ignored; luminance picks one of eight colours in the order public
hardware write-ups give (black, blue, red, magenta, green, cyan, yellow, white), computed as
full primaries: luminance bit 0 is blue, bit 1 red, bit 2 green. This replaces an M0 table whose
values had no recorded source (CLEAN-ROOM "Exposures").

Both hosts pick NTSC or PAL by the frames a game draws (`host::probe_standard`: a copy of the
machine runs 120 frames with no input; a median of 290 lines or more is PAL), which sets the
palette, the visible window (lines 37-286 for PAL) and the pace. SECAM cannot be told from PAL by
the picture; it is not offered yet (no exit title is SECAM).

`coconut-test --tv pal|secam` renders a build under its standard; the missingno self-tests run
their PAL and SECAM builds under PAL and SECAM.

## Titles

Checkpoints in `tests/compat.toml`, pinned after review at M2 (PNGs are game art and never
committed; `COCONUT_COMPAT_RECORD=1` writes them to target/compat):

- Pitfall!: title, running and underground (`pitfall-run.toml`).
- Adventure: power-on, then the gold castle after RESET (`reset-at-120.toml`).
- Space Invaders: attract, then the game after RESET.
- River Raid, Solaris and Kaboom! at frame 300.
- M5, reviewed and pinned: Pitfall II (`pitfall2-run.toml`: the start, running, the bat, the
  underground river) and Kaboom! with the paddle (`kaboom-paddle.toml`: hard right, hard left, a
  catch scored, centred).
- M8, reviewed and pinned: River Raid in play (`listen-riverraid.toml`: flying, faster, a life lost)
  and Solaris in play (`solaris-play.toml`: the start, warp flight, a planet run).

Space Invaders' attract shot has short black dashes down the left edge. They are HMOVE blanks
(the comb): `cargo run --example hmove_lines -- <rom> 100` lists the lines whose blank an HMOVE
extended (22, 59, 61, 67, 85, 103, 121, 139, 157, 172-194 every second line, 216, 219, 233). Line
22 is in VBLANK, and the other 23 are exactly the PNG's rows with black pixels 0-7 against the
green background. In the game shot the background behind those rows is black, so the same blanks
don't show (only line 233 does).

### Per game (M8)

Every exit title is a USA NTSC cartridge. The compat test checks each one's sha1, detected scheme,
detected standard (`host::probe_standard`: NTSC for all seven) and paddle mode (Kaboom! only). No
title has a sha1 override or a per-game hack. Speed is `scripts/bench-m8.sh` on the development PC under
`--profile dist`, best of two (the gate is p99 <= 16.7 ms and 59.92 fps). "Hand-play" is what
the v1.0 hand-play pass checks.

The M8 speed gate on the A18 Pro (2026-10-12, a7ea18e): PASSED, 7 of 7 rows, best of
two under dist, every hash matching. p99: Pitfall! 7.46 ms, Pitfall II 10.16, Adventure 6.01,
Space Invaders 10.78 (the worst row, 305 fps), River Raid 9.00, Kaboom! 7.96, Solaris 3.73.

| Title | sha1 | Scheme | Controls | Checked headless | Speed (p99, fps) | Known differences | Hand-play |
|---|---|---|---|---|---|---|---|
| Adventure (USA) | e07e48d463d30321239a8acc00c490f27f1f7422 | 4K | joystick; GAME SELECT picks levels 1-3; the difficulty switches change the dragons | power-on, the gold castle after RESET | 0.82 ms, 1551 | none known | the dragons, the bat, the bridge and carrying items through walls; level select |
| Kaboom! (USA) | 40d4df4f8e4a69a299ae7678c17e72bedeb70105 | 2K | a paddle (automatic paddle mode: about 180 pot reads a frame) from a stick, the d-pad or the keys | the title; the paddle at hard right, hard left, a catch, centred; a save state round trip; the FFI's axes | 2.10 ms, 1161 | the knob's span is calibrated on this game (46-165 lines, COMPAT "Paddles"); a real paddle's travel and feel are not modelled | catching at every speed; the knob's reach to both walls from a stick and from the keys |
| Pitfall! (USA) | 8d525480445d48cc48460dc666ebad78c8fb7b73 | 4K | joystick | the title, running, underground; a save state round trip; the frontend's input and slot round trip | 0.86 ms, 1369 | none known; the sound passed the listening pass | vines, ladders, the crocodiles, the scorpion, the brick-wall scrape |
| Pitfall II - Lost Caverns (USA) | 920cfbd517764ad3fa6a7425c031bd72dc7d927c | DPC (10495 bytes) | joystick | the start, running, the bat, the underground river; a save state round trip with the music playing | 0.93 ms, 1315 | the music's pitch is OSC_HZ = 19,921 Hz, fitted to the music's note periods (COMPAT "DPC"); passed the listening pass | the music against memory of a real cart; the balloon, the river, the cross checkpoints |
| River Raid (USA) | 40329780402f8247f294fe884ffc56cc3da0c62d | 4K | joystick | attract; M8: flying, faster, a life lost at 860 points | 0.85 ms, 1399 | none known; the sound passed the listening pass | fuel, bridges, the speed changes, the explosion |
| Solaris (USA) | 33b16fbc95c2cdc52d84d98ca471f10dae3f9dbf | F6 | joystick | the title; a save state round trip; M8: the start, warp flight through space, a planet run | 1.30 ms, 1200 | none known | the galactic map, warps, planet and corridor stages, a long session (F6 bank switching) |
| Space Invaders (USA) | 31d9668fe5812c3d2e076987ca327ac6b2e280bf | 4K | joystick; GAME SELECT picks the variation (some for two players) | attract, the game after RESET | 0.86 ms, 1386 | the black dashes down the left edge in attract are HMOVE blanks, as on hardware (above) | a full wave, the mothership, a two-player game |
