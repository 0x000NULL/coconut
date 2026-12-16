# Contributing to Coconut

Coconut is a from-scratch, cycle-accurate Atari 2600 (VCS) emulator in Rust. It's Fruit Basket No.
22. The other fruits share its layout. Pear and Fig were the templates for the workspace, the test
harness, CI, the docs, releases and the FFI. Crabapple supplied the 6502, copied and never touched.
`docs/COMPAT.md` lists every test and title with its result. `docs/SOURCES.md` records the sources,
crates, tools and exposures.

## Ground rules

- Coconut is written from these sources only:
  - the *Stella Programmer's Guide*
  - Towers' *TIA Hardware Notes*
  - the 6502/6507/6532 datasheets
  - public bankswitching write-ups
  - AtariAge posts that describe hardware (not emulator code)
  - test-ROM sources and TomHarte's SingleStepTests data

  The source of Stella, Gopher2600, z26, MAME's a2600, ares, 6502.ts/Stellerator, js2600 or any
  other 2600 emulator is off-limits. That means no source, no diffs and no palette tables. I can't
  accept a contribution that's derived from one of them. Every source and exposure is recorded in
  `docs/SOURCES.md`.
- For missingno-vcs-tests, gate on the ROMs' own RAM verdicts only. Don't use its reference PNGs,
  because they're another emulator's renders. Don't open the missingno emulator's repository either.
- Cartridge images only (`.a26`, or inside a `.zip`). The 2600 has no BIOS. Bankswitching is
  detected by size and signature (`cart/detect.rs`). A sha1 override is used only where the
  heuristics can't tell. Each one gets a COMPAT note.
- No per-game hacks without a documented justification in `docs/COMPAT.md`.
- A milestone is done only when its gate passes headless through `cargo test`. Don't weaken, skip
  or special-case a test.
- Goldens are pinned only after a contact sheet of the PNGs has been reviewed. Commercial PNGs are
  never committed.
- ROMs are never committed except Coconut's own (`tests/roms/bin`). `COCONUT_TESTS_DIR` holds the
  downloaded test ROMs (`scripts/fetch-tests.*`). `COCONUT_ROMS` points at your own copies of the
  exit carts in `docs/COMPAT.md`. Their sha1s are in its `MANIFEST`. Coconut only reads them and
  never writes next to them. Tests that need them are skipped when the variable isn't set.
  `COCONUT_TESTS_REQUIRED=1` turns a skip into a failure (CI sets it).
- Read `docs/branding/README.txt` before touching any UI, README, icon, window title or about
  screen. In short:
  - a 16 x 16 sprite, whole-number scales only, never smoothed
  - a Cream/Shade/Ink/Red sprite and Paper/Ink/Seed chrome
  - an Archivo ExtraBold 72% width wordmark
  - Silkscreen at multiples of 8 px over a game
  - the mark only where no game is

  The names and marks are not MIT-licensed (see `NOTICE`).
- Mobile is the long-term target. iOS forbids a JIT, so the interpreter is the mobile engine. Keep
  the CPU, the TIA and the bus allocation-free and table-driven.
- Speed is judged only under `--profile dist`, never `--release`.
- Formatting: CI checks `cargo fmt --all -- --check`. Run `cargo fmt --all` before committing.
- Commits are signed. A change that causes a regression doesn't go in.

## Layout

```
coconut-core/   no deps by default (feature `savestate`: serde + bincode)
  cpu/          the 6507: mod.rs (registers, reset, BRK, the CpuBus trait: one call = one cycle),
                ops.rs (every opcode with its dummy cycles, NMOS decimal mode, unofficial
                opcodes; ANE/LXA magic $EE), trace.rs (disassembly, trace lines with TIA line/clock)
  bus.rs        13-bit decode (A12 cart, A7=0 TIA, A9 RIOT RAM vs I/O), data-bus latch (TIA reads
                drive D7-D6 only), WSYNC = RDY (a read waits for the next line), every cycle ticks
                the TIA 3 clocks and the RIOT once; the cart sees every access
  tia.rs        colour-clock TIA: 228 clocks a line, frames VSYNC to VSYNC (MAX_LINES 320),
                VBLANK, WSYNC, RSYNC, playfield (per 4-clock cell), players/missiles/ball (160-state
                counters, start delays, reset plants), HMOVE (ripple counter, comparator, comb),
                collisions, priority, INPT0-5; audio M4. COMPAT "TIA model" has the timing
  audio.rs      the TIA's two sound channels (AUDC as two stages, the 4/5/9-bit polys, div 31/2/6),
                clocked twice a line; levels kept without allocating (PENDING_MAX), drained by
                Atari::drain_audio to 44.1 kHz stereo (box filter, DC block). COMPAT "Audio"
                Paddles: tia.pot (charge lines, NO_POT unplugged), Atari::set_paddle (0..PADDLE_MAX);
                bus.pot_reads counts INPT0-3 reads (the frontend's paddle-mode trigger)
  riot.rs       6532: RAM, SWCHA/SWACNT/SWCHB/SWBCNT, timer (decrement at the write cycle's end,
                underflow -> flag + 1T), TIMINT, PA7 edge
  host.rs       what every host shares (frontend and ffi): visible() window, STATE_VERSION,
                paddle mode (PADDLE_POLLS) and turn_knob
  palette.rs    computed NTSC/PAL/SECAM palettes (index = colour register >> 1)
  cart/         mod.rs (Scheme, Cart: access() on every bus cycle and idle() under WSYNC; the window
                as 32 pages of 128 B (ROM / RAM read port / RAM write port) rebuilt by remap();
                every v1.0 scheme: F8/F6/F4(+SC), EF(SC), F0, FA, E0, E7, 3F, 3E, FE, UA, 0840),
                dpc.rs (the DPC: fetchers, flags, RNG, music on a 19,921 Hz oscillator,
                draw-line), detect.rs (size + signature heuristics). COMPAT "Bankswitching"/"DPC"
  lib.rs        Atari { cpu, bus, tv }: from_image, run_frame (to the next VSYNC), frame_size /
                frame_rgba, set_joystick (joy::UP/DOWN/LEFT/RIGHT/FIRE), set_switches (Switches)
coconut-test/   lib: tests_dir, roms_dir, repo_root, load_rom (.a26/.bin/.zip), open, run, picture,
                frame_hash (xxh3 of w, h, RGBA), write_png, InputScript (UP DOWN LEFT RIGHT FIRE,
                PADDLE_FIRE, `paddle = N`, P2_*, RESET, SELECT; every/until), run_with_input; bin
                coconut-test (--frames --png --input --shots --expect --trace N --wav out.wav;
                exit 0 pass / 1 check failed / 2 error);
                tests: own_roms.rs (MANIFEST, hello's first VSYNC, 262 lines), singlestep.rs
                (SST 6502 heads, 1000 a file; COCONUT_SST_FULL=1 with a full clone in
                $COCONUT_TESTS_DIR/65x02; COCONUT_SST_OP=69), dormann.rs (trap $3469),
                missingno.rs (self-test RAM verdicts vs tests/missingno.toml; promote pending
                ones that pass; COCONUT_MISSINGNO_ONLY=riot/timer prints one verdict),
                savestate.rs (round trips: hello, and Pitfall!/Solaris/Kaboom! from COCONUT_ROMS),
                golden.rs (test-ROM screenshot hashes vs tests/golden.toml; COCONUT_GOLDEN_RECORD=1
                writes target/golden; COCONUT_GOLDEN_ONLY=prefix), compat.rs (titles from
                COCONUT_ROMS vs tests/compat.toml: sha1 + MANIFEST + scheme, then hashes;
                COCONUT_COMPAT_RECORD=1 writes target/compat; COCONUT_COMPAT_ONLY=name; skipped
                when COCONUT_ROMS is unset); examples: probe.rs (missingno RESULT block per
                frame), hmove_lines.rs (the lines of a frame with an HMOVE blank), state_diff.rs
                (bytes that change between consecutive save states), audio_regs.rs /
                audio_writes.rs / audio_levels.rs / paddle_sweep.rs (a game's sound registers per
                frame, its writes within a frame, its mixed levels; a paddle game at fixed charge
                times)
coconut-frontend/ bin `coconut` on basket v0.6.0, a copy of Fig's frontend (SOURCES): library,
                game window + pause panel (with the console's switches: Select / Reset pressed for
                PANEL_PRESS_FRAMES and play on; TV TYPE; both difficulties), state slots (`CCNT`,
                slot 9 = resume, beside the cartridge), settings, couch mode, rewind, run-ahead,
                gilrs pads, rebinding. glue.rs: Console (the visible window, `glue::visible`:
                NTSC lines 33-238 at 4:3; the 256x192 slot picture), VcsPlatform (.a26 .bin .zip;
                code = the scheme). input.rs: CORE-ABI's mask (A/B fire, Select = GAME SELECT,
                Start = GAME RESET, R/L flip the difficulties on the press). F8 = TV TYPE, F4 =
                power cycle. No save files (the 2600 keeps none). LAUNCHER-CONTRACT flags;
                --headless (--frames --input --dump: the whole frame) / --bench N (the dist
                profile for speed). Review renders: `cargo test -p coconut-frontend -- render`
                -> target/ui-renders/ (Pitfall! from COCONUT_ROMS when set)
coconut-ffi/    rlib for the iOS and Android apps (fb_coconut_*): CORE-ABI v1.0 + v1.1 + v1.3's 4:3
                flag and set_axes (docs/ffi-v1.3.md): 160x206 window, 48 kHz, the switches on port
                0's mask (Start/Select held, R/L/X flip difficulty/TV TYPE), automatic paddle mode
                (left X per port), states `CCNT` + version + cart FNV-1a; tests/abi.rs (CORE-ABI's
                list, the golden: hello 60 frames, FNV-1a of 160x206x4)
tests/roms/     Coconut's own MIT test ROMs: common/coconut.h (equates from the Stella guide),
                hello/ (hello.asm, tables.py -> tables.inc, committed); bin/ (built ROMs + MANIFEST,
                committed; LF via .gitattributes)
tests/missingno.toml  every missingno self-test: "pass" (gated) or the milestone that owns it
tests/golden.toml     screenshot shots (hello + missingno screenshot tests); `pending = "M2 review"`
                until reviewed, `hash` + `pending = "M7: ..."` for a reviewed shot held for a later
                milestone (printed, not checked)
tests/compat.toml     title checkpoints; the PNGs are game art and never committed
tests/inputs/         input scripts (reset-at-120, pitfall-run, pitfall2-run, kaboom-paddle,
                      solaris-play, listen-*)
scripts/        dasm.ps1 / .sh (the pinned dasm, dasm-pin.txt, cached in tools/), build-test-roms.ps1
                / .sh, fetch-tests.ps1 / .sh (SST heads per sst-pin.txt + sst-files.txt, Dormann
                SHA-256 pinned, missingno-vcs-tests at a pinned commit built for NTSC/PAL/SECAM),
                sst-heads.py (re-measures sst-files.txt when the SST pin moves), contact-sheet.py
                (review sheets: `<dir> <out> --cols N --scale N --only substr`), spans.py (lit
                spans per row of a PNG, for checking screenshot tests against their headers),
                site-data.py (compat.txt for the launcher, a STATUS row per compat.toml entry, and
                the Windows nightly zip; `--self-test`), bench-m8.sh (the speed gate: 7 exit
                titles, best of two under dist, frame hashes checked; `scripts/bench-m8.sh ROMS`)
.github/        ci.yml (tests on every push and pull request); release.yml (tests, then four
                player packages; a tag publishes, a manual run uploads artifacts only)
```

## Commands

```powershell
pwsh -File scripts/fetch-tests.ps1              # SST heads, Dormann, missingno into tools/tests
pwsh -File scripts/build-test-roms.ps1          # after editing tests/roms; commit tests/roms/bin
$env:COCONUT_TESTS_DIR = "$PWD\tools\tests"
cargo test --workspace
cargo run --release -p coconut-test -- <rom.a26> --frames 60 --png out.png --trace 20
cargo run --release -p coconut-frontend -- --headless --frames 60 --dump out.png <rom.a26>
cargo run --profile dist -p coconut-frontend -- <rom.a26>     # the player (a copy of the ROM: it writes slots beside it)
cargo run --profile dist -p coconut-frontend -- --bench 1200 <rom.a26>
cargo run --release -p coconut-test -- <rom.a26> --frames 3600 --input tests/inputs/listen-pitfall.toml --wav out.wav
ffmpeg -i out.wav -c:a flac out.flac   # listening-pass FLACs (target/listen/, never committed)
```

On Linux and macOS, `sh scripts/fetch-tests.sh tools/tests` and `sh scripts/build-test-roms.sh`
do what the `.ps1` scripts do. Run `.ps1` scripts with `pwsh -File`. Paths with `!` or `'`
(Pitfall!) fail through Git Bash's path conversion. Run those from PowerShell. Linux builds need
the ALSA and udev headers (`libasound2-dev libudev-dev`).

## Shared docs

The fruit-basket repository's `docs/` (ECOSYSTEM, LAUNCHER-CONTRACT, RELEASING, DEPS) cover
re-pins, releases and launcher flags. CORE-ABI is defined in the fruit-basket-ios repository's
`docs/CORE-ABI.md`. Fig's v1.3 mapping is in the fig repository's `docs/ffi-v1.3.md`.

## CI

`.github/workflows/ci.yml` runs on GitHub-hosted runners on every push and pull request. It:

- checks `cargo fmt --all -- --check`
- runs `scripts/site-data.py --self-test`
- rebuilds the own ROMs with the pinned dasm and fails if `tests/roms/bin` differs
- fetches the test data (SST heads and Dormann cached between runs)
- runs `cargo test --workspace` with `COCONUT_TESTS_REQUIRED=1`
- builds coconut-ffi for aarch64-apple-ios(-sim) and checks it for aarch64-linux-android

`release.yml` runs the tests, then builds the four player packages (windows-x64, linux-x64,
macos-x64, macos-arm64; `--profile dist`). Only a `v*` tag publishes a release. It adds `.sha256`
files and the golden hello.a26 (with its NOTICE and LICENSE).
