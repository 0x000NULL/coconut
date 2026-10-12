# Coconut

Fruit Basket No. 22: a from-scratch Atari 2600 (VCS) emulator in Rust, written from public
hardware documentation. It plays cartridge images (`.a26`, or a `.zip` holding one); the 2600 has
no BIOS, so nothing else is needed.

Work in progress; see `PROGRESS.md`. Compatibility is in `docs/COMPAT.md`, and the sources Coconut
is written from are in `docs/CLEAN-ROOM.md`.

```
cargo run --release -p coconut-frontend -- --headless --frames 60 --dump out.png game.a26
```

MIT licensed. Atari and Atari 2600 are trademarks of their owners; Coconut is not affiliated with
them.
