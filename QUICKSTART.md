# Coconut: quick start

Coconut is an Atari 2600 emulator. It's Fruit Basket No. 22. It has its own library, a pause panel
with the console's switches, save-state slots, rewind and fast-forward. It also resumes where you
left off. It plays cartridge images: `.a26` (or `.bin`), or a `.zip` holding one. The 2600 has no
BIOS, so none is needed. The bankswitching scheme is found from the image itself.

## Run it

- Windows: unzip, then double-click `coconut.exe` or run it from a terminal.
- macOS (x64 and arm64): run `tar xzf coconut-*.tar.gz`, then `./coconut`.
  - The binary isn't notarised. The first launch may need *System Settings › Privacy &
    Security › Open Anyway*.
- Linux: run `tar xzf coconut-*.tar.gz`, then `./coconut`. It needs ALSA (`libasound2`) and an X11
  or XWayland display.

Run it with no arguments and the library opens. Add your game folder in *Settings › System*, or
give it on the command line:

```
coconut --library "D:\Games\2600"
coconut "D:\Games\2600\Pitfall! (USA).a26"            # play straight away
coconut --slot 2 "Pitfall! (USA).a26"                 # start from save-state slot 2 (1-8)
coconut --no-resume "Pitfall! (USA).a26"              # start fresh, without the resume point
coconut --fullscreen --exit-on-quit "Pitfall! (USA).a26"   # for launchers and the couch
```

`--fullscreen` is for that run only (nothing is saved). With `--exit-on-quit`, Quit in the pause
panel closes the program. It doesn't open the library.

## The picture

The picture is the lines a television shows of each frame, at 4:3. Integer scaling scales them by
whole steps.

## Keys (defaults, rebindable in Settings)

| 2600 | Keyboard | Gamepad |
|---|---|---|
| Joystick | arrows | D-pad |
| Fire | X or Z | East or South |
| GAME SELECT / GAME RESET | Right Shift / Enter | Select / Start |
| Left / right difficulty (each press flips A and B) | Q / W | left / right bumper |

Other keys:

- Esc: pause (the pad's Guide button, or Select + Start held for a second)
- Tab: fast-forward
- Backspace (held): rewind
- N: frame step (paused)
- F5: save state
- F7: load state
- F2: the states screen
- F8: TV TYPE (colour / B&W)
- F4: power cycle
- F11: full screen
- F12: screenshot

The pause panel has every switch too.

When a game reads paddles, Coconut switches to them by itself and says so. Kaboom! is one. The
left stick turns the knob, or Left / Right turn it step by step. Fire is the paddle's button.

## Files

Save states go next to the cartridge as `<game>.s<N>.state`, each with a picture. Slot 9 is the
resume point. The 2600 keeps no saves of its own.

## What runs

`docs/COMPAT.md` lists every game and test checked. The cartridge schemes are:

- 2K and 4K
- Atari's F8, F6 and F4 (with or without Superchip RAM)
- FE, E0, 3F, 3E, FA, E7, UA, 0840, EF and F0
- Activision's DPC (Pitfall II, with its three-voice music)

Sound is the TIA's two channels.
