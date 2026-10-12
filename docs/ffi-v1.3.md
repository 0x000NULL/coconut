# coconut-ffi: CORE-ABI v1.3 for the 2600

Coconut (Atari 2600, Fruit Basket No. 22) on CORE-ABI as fruit-basket-ios `docs/CORE-ABI.md`
defines it, prefix `fb_coconut_`. **No new ABI**: everything below uses calls and types that v1.0,
v1.1 and v1.3 already froze. This document only says what they mean for a 2600. Accepted as
written on 2026-10-12 (M6), with the golden.

Coconut implements all of v1.0 and v1.1, and of v1.3 the 4:3 flag and `set_axes`;
`fb_coconut_abi_minor()` returns 3. It exports none of v1.2 (one screen, no touch, no lid) and
none of v1.3's discs, memory cards, pad kinds, analog LED or rumble (a 2600 has none). v1.1's
"optional is per core" rule covers that: the stitched `fbcore.h` declares only what the crate
exports.

## v1.0 / v1.1

| Call | Coconut |
|---|---|
| `fb_coconut_create(rom, len, bios, bios_len, out)` | A cartridge image (`.a26` bytes; unzipping is the app's). The bankswitching scheme is detected from the size and signatures (COMPAT "Bankswitching"); the standard, NTSC or PAL, from the frames the game draws (`host::probe_standard`: a copy runs 120 frames, a median of 290 lines or more is PAL), fixed for the core's lifetime. `bios` is ignored (the 2600 has none); pass NULL/0. An image no scheme fits, or whose reset vector (in the power-on bank) points outside the cartridge, is `FB_ERR_ROM` (so 4096 zero bytes are refused) |
| `FbInfo` | NTSC: `width 160, height 206`; `fps_num 3579545, fps_den 59736` (the CPU clock 3579545/3 Hz over 262 lines of 76 cycles; about 59.923 Hz). PAL: `height 250`; `fps 45473/912` (3546894/3 Hz over 312 lines of 76 cycles; about 49.861 Hz). `sample_rate 48000`; `ports 2` |
| `FbDisplay` | base = max = 160 x 206, `tv_par` 103/60 (160 columns at 103/60 of a line's height are 4:3 over 206 lines); PAL 160 x 250, `tv_par` 25/12; flags `FB_DISPLAY_ASPECT_4_3` (no `VARIABLE_SIZE`) |
| `fb_coconut_frame_size` | always 160 x 206 (PAL 160 x 250) |
| `fb_coconut_framebuffer` | the lines a television shows: lines 33-238 of each frame counted from VSYNC (`coconut_core::host::visible`), RGBA8888, A = 255, black below a short frame. Exactly the desktop frontend's window |
| `audio_read` | 48 kHz stereo (the TIA's two channels mixed, both sides alike), resampled from its 31.4 kHz audio clock (box filter, 20 Hz DC block); ring of 200 ms |
| input mask | below |
| `sram_*` | the 2600 keeps no saves: `sram_size` 0, `sram_read` 0, `sram_write` `FB_ERR_SAVE` (`FB_ERR_ARG` for NULL), `sram_dirty` false |
| `state_*` | Coconut's own format: `CCNT`, version (3), the cartridge's FNV-1a 64, then the machine (about 51 KB with hello: mostly the TIA's last frame; no ROM). Another cartridge's, another version's or garbage is `FB_ERR_STATE` and changes nothing |

**Why a fixed 160 x 206 and not each frame's own height.** This is a deliberate deviation from the
original specification's "a 160-wide frame at its per-frame height", approved 2026-10-12. A 2600 game sets its own line count
by when it strobes VSYNC: about 262 NTSC, but anything from about 250 to 280 happens, and some
games change it between screens. Handing the app the whole frame would put VBLANK's black
lines in the picture and make it jump whenever the count changes. A television shows a fixed
part of the frame instead, and so does the desktop frontend. The apps get the same window,
always 4:3, at a size that never changes. PAL is 160 x 250 with its own `tv_par` (M7), chosen
at create and fixed for the core's lifetime, as Fig's region is. SECAM draws PAL's frame and
cannot be told from it by the picture; the FFI offers no SECAM (no SECAM cartridge is an exit
title), and a SECAM cartridge plays with the PAL palette.

## The input mask

One layout for both ports, by position, matching the desktop frontend
(`coconut-frontend/src/input.rs`):

| bit | 0 A | 1 B | 2 Select | 3 Start | 4-7 Right Left Up Down | 8 R | 9 L | 10 X | 11 Y |
|---|---|---|---|---|---|---|---|---|---|
| port 0 | fire | fire | GAME SELECT (held) | GAME RESET (held) | the left joystick | each press flips the right difficulty (A/B) | each press flips the left difficulty | each press flips TV TYPE (colour / B&W) | - |
| port 1 | fire | fire | - | - | the right joystick | - | - | - | - |

- The CX40 joystick has one button: A and B both fire. Opposite directions held together
  cancel (a joystick cannot close both switches of an axis).
- The console's switches ride port 0, as the desktop frontend's buttons do. The difficulty and
  TV TYPE switches stay where a press leaves them. Their positions are host inputs: a reset and
  a state load keep them. The app's "TV type" menu toggle presses X; its difficulty toggles can
  press L and R.

## Paddles (v1.3 `set_axes`)

Paddles plug into the left jack in pairs. Coconut switches a core to **paddle mode** by itself
when the game polls the paddle ports, as the desktop frontend does: at least 64 reads of
INPT0-3 in one frame (a paddle kernel reads its pot every line; Kaboom! about 180 a frame, a
joystick game at most a handful). It stays on for the cartridge. In paddle mode:

- `fb_coconut_set_axes(core, port, axes, count)`: port p's **left X** is paddle p's knob
  (port 0 = paddle 0, port 1 = paddle 1, both on the left jack). Pushed past a dead zone (4000 of
  32767) it sets the knob outright: right is clockwise. Centred, the knob stays where the d-pad
  left it. The other axes are ignored.
- The d-pad's Left / Right turn the knob (a full turn in about a second), so a touch d-pad works
  without a stick.
- A or B is the paddle's button.
- The joystick directions are off.

The knob is the pot: the time INPT's capacitor takes to charge after VBLANK's dump, 40-180
lines over a full turn (COMPAT "Paddles"; calibrated on Kaboom!, which reads 46-165).

## Tests (`coconut-ffi/tests/abi.rs`)

CORE-ABI's list: NULL safety on every call; hello.a26 runs 120 frames to an opaque, coloured
160 x 206 frame; 48000 ± 2% audio frames per emulated second; a state round trip (save at 60,
run 60, load, run 60, same hash); garbage images (`FB_ERR_ROM`), garbage, truncated and
other-cartridge states (`FB_ERR_STATE`, the machine untouched); no save RAM. Then Coconut's own:
`info` and `display` as above; the console's switches through the mask (Start / Select held, R / L
/ X flip on the press only, positions kept across reset and state load, port 1 the right stick
only); Kaboom! (`COCONUT_ROMS`) turns paddle mode on, the axis moves the buckets, and hello never
does; the framebuffer is the desktop window byte for byte. `cargo check --target
aarch64-apple-ios`, `aarch64-apple-ios-sim` and `aarch64-linux-android` pass (CI builds the iOS
targets and checks Android).

## The garbage-ROM case

**The apps' garbage-ROM test:** for Coconut, 4096 zero bytes are `FB_ERR_ROM` (NULL returned),
because their reset vector $0000 points outside the cartridge. Any size a scheme fits is
otherwise a valid 2600 image, so the reset vector is the check. Pear, by contrast, created a core
from that input, so app tests that add Coconut must expect `FB_ERR_ROM` here.

## The golden

Coconut's own `tests/roms/bin/hello.a26` (MIT; the apps' CIs bundle it) through
`fb_coconut_create`, then 60 `fb_coconut_run_frame` calls with no input. The frame is 160 x 206,
and the FNV-1a 64 (offset basis cbf29ce484222325, prime 100000001b3) of its 160 x 206 x 4
framebuffer bytes is **`cabe7fa3072195f8`** (approved 2026-10-12): twelve background bands,
HELLO twice in the playfield, the ball at its start. `tests/abi.rs` also checks the frame is the
desktop frontend's window of the same machine byte for byte.
