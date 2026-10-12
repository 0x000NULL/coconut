# Compatibility

Every test ROM and title checked, with its result. Each failure states its cause. Goldens live
in `tests/golden.toml` (test ROMs) and `tests/compat.toml` (titles, with xxh3 frame checkpoints
after scripted input); a golden is pinned only after review of a contact
sheet of the PNGs. The PNGs of commercial titles are never committed.

**Summary (2026-10-12, M0):** the 6507 (Crabapple's 6502 plus decimal mode), the RIOT, the cart
loader with bankswitch detection, and a TIA with timing, VSYNC/VBLANK, WSYNC, the background and
the playfield. Players, missiles, the ball, HMOVE, collisions and sound are M2/M4.

## The suite

| Test | Where | Result |
|---|---|---|
| CPU unit tests (RMW dummy write, page-cross read, BRK, decimal ADC/SBC) | coconut-core `cpu::tests` | PASS |
| RIOT unit tests (timer start and underflow, ports) | coconut-core `riot::tests` | PASS |
| Bankswitch detection (sizes, signatures, Superchip) | coconut-core `cart::detect::tests` | PASS |
| hello.a26 reaches its first VSYNC; 262-line frames | coconut-test/tests/own_roms.rs | PASS |
| `coconut --headless` end to end | coconut-frontend/tests/headless.rs | PASS |
| SingleStepTests 6502, Dormann functional test | M1 | not run |
| RIOT timer test ROMs | M1 | not run |
| TIA test ROMs | M2 | not run |

## Own test ROMs (tests/roms, MIT)

| ROM | Checks |
|---|---|
| hello.a26 | 262 lines a frame by VSYNC and the RIOT timer; twelve background bands; "HELLO" in the playfield; a ball (player 0) moved by the left joystick, red while fire is held. The apps' golden (its 60-frame hash is pinned at M6, after review) |

## Bankswitching

Detected from size and signatures (`coconut-core/src/cart/detect.rs`). Mappers present at M0:
2K, 4K, F8, F6, F4 and their Superchip variants. The rest (FE, E0, 3F, 3E, FA, E7, UA, DPC, 0840,
EF, F0) are detected and refused with "not supported yet" until M5. No sha1 overrides yet.

## Palettes

Computed (`coconut-core/src/palette.rs`): NTSC hue 1 on the burst phase (-U), 25.7 degrees a hue,
eight luminance steps; PAL and SECAM provisional until M7. Hue 1 reads olive rather than gold at
M0: the phase origin and saturation are tuned in M2.

## Titles

| Title | sha1 | Scheme | M0 (120 frames, no input) |
|---|---|---|---|
| Adventure (USA) | e07e48d463d30321239a8acc00c490f27f1f7422 | 4K | runs, 262 lines; the room's playfield shows |
| Kaboom! (USA) | 40d4df4f8e4a69a299ae7678c17e72bedeb70105 | 2K | runs, 262 lines |
| Pitfall! (USA) | 8d525480445d48cc48460dc666ebad78c8fb7b73 | 4K | runs, 262 lines |
| Pitfall II - Lost Caverns (USA) | 920cfbd517764ad3fa6a7425c031bd72dc7d927c | DPC (10495 bytes) | refused until M5 |
| River Raid (USA) | 40329780402f8247f294fe884ffc56cc3da0c62d | 4K | runs, 262 lines |
| Solaris (USA) | 33b16fbc95c2cdc52d84d98ca471f10dae3f9dbf | F6 | runs, 262 lines |
| Space Invaders (USA) | 31d9668fe5812c3d2e076987ca327ac6b2e280bf | 4K | runs, 262 lines |
