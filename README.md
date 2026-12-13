# Coconut

Coconut is an Atari 2600 emulator for Windows, macOS and Linux, part of Fruit Basket: 15 console emulators and one launcher; no BIOS file needed.

<img src="docs/media/hero.gif" alt="Coconut running Pitfall!" width="480">

[![Download the Fruit Basket launcher](https://img.shields.io/badge/download-Fruit%20Basket%20launcher-c0392b)](https://projects.ethanaldrich.net/fruit-basket/launcher/) [![Latest release](https://img.shields.io/github/v/release/0x000NULL/coconut?label=release)](https://github.com/0x000NULL/coconut/releases/latest) [![GitHub downloads](https://img.shields.io/github/downloads/0x000NULL/coconut/total?label=GitHub%20downloads)](https://github.com/0x000NULL/coconut/releases) [![License: MIT](https://img.shields.io/github/license/0x000NULL/coconut)](LICENSE)

Or download Coconut alone: https://projects.ethanaldrich.net/fruit-basket/coconut/ · Compatibility list: https://projects.ethanaldrich.net/fruit-basket/coconut/compat.txt.html

Fruit Basket No. 22: a from-scratch Atari 2600 (VCS) emulator in Rust, written from public
hardware documentation. It plays cartridge images (`.a26`, or a `.zip` holding one); the 2600 has
no BIOS, so nothing else is needed.

Version 1.0.0 (2026-10-13). The desktop player for Windows, Linux and macOS is on the Fruit Basket
site and in its launcher; the Fruit Basket apps for Android and iOS play 2600 cartridges with
Coconut's core. See `QUICKSTART.md` to play, `CHANGELOG.md` for what changed, `docs/COMPAT.md` for
every test and title with its result, and `docs/CLEAN-ROOM.md` for the sources Coconut is written
from. `CONTRIBUTING.md` covers building, testing and the project's rules.

```
cargo run --profile dist -p coconut-frontend -- game.a26        # play (or no argument: the library)
cargo run --release -p coconut-frontend -- --headless --frames 60 --dump out.png game.a26
```

Keys: arrows = joystick, X or Z = fire, Enter = GAME RESET, Right Shift = GAME SELECT, Q / W =
the left / right difficulty switch, F8 = TV TYPE, Esc = pause (the pause panel has every console
switch), F5 / F7 = save / load state. Gamepads work too; everything is rebindable in Settings.

MIT licensed (see `LICENSE`). The Fruit Basket and Coconut names, marks and icons are not covered
by the MIT License; see `NOTICE`. Atari and Atari 2600 are trademarks of their owners; Coconut is not affiliated with
them.
