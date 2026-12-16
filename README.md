# Coconut

Coconut is an Atari 2600 emulator for Windows, macOS and Linux. It's part of Fruit Basket: 15 console emulators and one launcher. You don't need a BIOS file.

<img src="docs/media/hero.gif" alt="Coconut running Pitfall!" width="480">

[![Download the Fruit Basket launcher](https://img.shields.io/badge/download-Fruit%20Basket%20launcher-c0392b)](https://projects.ethanaldrich.net/fruit-basket/launcher/) [![Latest release](https://img.shields.io/github/v/release/0x000NULL/coconut?label=release)](https://github.com/0x000NULL/coconut/releases/latest) [![GitHub downloads](https://img.shields.io/github/downloads/0x000NULL/coconut/total?label=GitHub%20downloads)](https://github.com/0x000NULL/coconut/releases) [![License: MIT](https://img.shields.io/github/license/0x000NULL/coconut)](LICENSE)

Or download Coconut alone: https://projects.ethanaldrich.net/fruit-basket/coconut/ · Compatibility list: https://projects.ethanaldrich.net/fruit-basket/coconut/compat.txt.html

Coconut is Fruit Basket No. 22. It's a from-scratch Atari 2600 (VCS) emulator in Rust. It's written from public
hardware documentation. It plays cartridge images: `.a26`, or a `.zip` with one in it. The 2600 doesn't have a
BIOS, so you don't need anything else.

Version 1.0.0 came out on 2026-10-13. The desktop player for Windows, Linux and macOS is on the Fruit Basket site
and in its launcher. The Fruit Basket apps for Android and iOS play 2600 cartridges with Coconut's core.

- To play, see `QUICKSTART.md`.
- `CHANGELOG.md` has what changed.
- `docs/COMPAT.md` has every test and title with its result.
- `docs/SOURCES.md` has the sources Coconut is written from.
- `CONTRIBUTING.md` covers building, testing and the project's rules.

```
cargo run --profile dist -p coconut-frontend -- game.a26        # play (or no argument: the library)
cargo run --release -p coconut-frontend -- --headless --frames 60 --dump out.png game.a26
```

The arrows are the joystick, and X or Z is fire. Enter is GAME RESET and Right Shift is GAME SELECT. Q / W are the
left / right difficulty switches, and F8 is TV TYPE. Esc pauses, and the pause panel has every console switch. F5 /
F7 save and load a state. Gamepads work too, and you can rebind everything in Settings.

## How it's built

Most of this code is written by an AI coding agent. I set the rules it works under and the
documents it can use. I write some of the code myself and review the rest. I test the builds by
hand and decide what ships. `docs/SOURCES.md` lists what it's written from, and
`docs/COMPAT.md` lists what was tested.

## Licence

MIT licensed (see `LICENSE`). The Fruit Basket and Coconut names, marks and icons are not covered by the MIT
License. See `NOTICE`. Atari and Atari 2600 are trademarks of their owners. Coconut is not affiliated with them.
