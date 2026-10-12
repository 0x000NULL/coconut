# Changelog

## Unreleased

There is no public release before v1.0.0.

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
