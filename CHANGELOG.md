# Changelog

## Unreleased

- The site's compat list: STATUS rows for the River Raid and Solaris play checkpoints (compat.txt
  failed to build at v1.0.0); CI runs `scripts/site-data.py --self-test`.

## v1.0.0 — 2026-10-13

The first release: a cycle-accurate Atari 2600 emulator for Windows, Linux and macOS, and the core
for the Fruit Basket mobile apps. Shipped on the Fruit Basket site feed and in launcher v1.4.0,
and in the apps (Android v0.6.0, TestFlight 0.8.0).

- M0: the 6507, the RIOT, the cartridge loader with bankswitch detection, and a headless runner.
- M1: the CPU passes TomHarte's SingleStepTests and Klaus Dormann's functional test; the RIOT's
  timer and ports pass the missingno self-tests.
- M2: the colour-clock TIA (playfield, players, missiles, ball, HMOVE, collisions); reviewed
  screenshot goldens and title checkpoints.
- M3: the player: library, pause panel with the console's switches, save-state slots, rewind,
  run-ahead, settings, couch mode, gamepads.
- M4: the TIA's sound.
- M5: every v1.0 bankswitching scheme (F8/F6/F4 and Superchip, FE, E0, 3F, 3E, FA, E7, UA,
  0840, EF, F0) and Activision's DPC with its music (Pitfall II); paddles (Kaboom!).
- M6: coconut-ffi for the mobile apps (CORE-ABI v1.3, docs/ffi-v1.3.md); release packages.
- M7: accuracy: merged HMOVE pulses (players and missiles), every missingno self-test in its
  NTSC, PAL and SECAM builds (82 gated, all passing), a PAL palette measured from a real
  console, NTSC or PAL picked from the frames a game draws; every remaining failure documented
  with its cause (docs/COMPAT.md).
- M8: polish and speed: per-game COMPAT, River Raid and Solaris play checkpoints, each game drawn
  as a 2600 cartridge in the library, and the speed gate (`scripts/bench-m8.sh`) passed on
  Apple Silicon (A18 Pro) and on x86-64.
