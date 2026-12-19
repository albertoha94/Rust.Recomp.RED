# Resident Evil: Degeneration (iOS) Recomp

A native PC port of **Resident Evil: Degeneration for iOS** (version 1.03.00). The build recompiles the game's own ARM
code to C on your computer, from your own copy of the game, and runs it natively: no emulator. Written in Rust, on the
toolchain of the [Resident Evil: Mercenaries VS.](https://github.com/albertoha94/Rust.Recomp.ReVS) and
[Resident Evil 4](https://github.com/albertoha94/Rust.Recomp.RE4) recomps (this game has another engine, the Airplay SDK).

| System | Status |
|---|---|
| Windows | ✅ Runs (beta) |
| macOS, Linux, Steam Deck | ⚠️ Not tested: can be built from source (`tools/build-unix.sh`) |

**This repository contains no part of the game.** You need your own `.ipa`: see "Playing it" below.

## Features

✅ Tested: checked in real runs, by script or by hand. ⚠️ Not tested yet: the code is there but nobody has checked
it yet, please report what you find.

### Main features

| Feature | Status |
|---|---|
| Native recompiled game: 17,085 game functions translated, from the title into the levels | ✅ Tested in the first levels. ⚠️ The story hasn't been played to the end |
| Sound effects and music | ✅ Tested |
| Saves kept across restarts | ✅ Tested |
| Full screen by default; **Alt+Enter** switches to a window; `--windowed` | ✅ Tested |
| Leaving the window in gameplay (Alt+Tab) frees the mouse and opens the phone, the game's pause | ✅ Tested |
| Sharper picture: renders several times the game's 480 x 320, picked from your screen (1080p: 4x); `--scale=1..8` | ✅ Tested |
| **AI-upscaled menus, text and HUD:** made 4x larger on your own PC with Real-ESRGAN (bundled), one image at a time in the background while you play; each shows from the next start on | ✅ Tested |
| Without a Vulkan graphics card, the port enlarges those images itself | ⚠️ Not tested |
| The game's movies | ❌ Skipped for now. Cutscenes drawn by the game itself play |

### Playing with mouse and keyboard, or a controller

| Feature | Status |
|---|---|
| Third person shooter controls: the mouse is captured in gameplay; hold the right button to aim, left click fires | ✅ Tested |
| Mouse aim: the aim goes as far as the mouse moved, slow or fast, with the gun and the knife | ✅ Tested |
| Turn around, and while aiming dodge and step, on Shift + W A S D or the D-pad | ✅ Tested |
| Timed circles in cutscenes: W A S D, arrows, D-pad, left stick or a click; the key shows on the circle | ✅ Tested in two of the five levels that have them |
| Actions (open, climb, jump, take, struggle) on one key, shown on screen when the game offers them | ✅ Tested |
| Controls picture on **F1** / View | ✅ Tested |
| Prompts and controls picture for Xbox, PS5, Switch and Steam Deck controllers, following the device you use | ✅ Tested with simulated input. ⚠️ Not tested with each real controller |

### Menus and windows

| Feature | Status |
|---|---|
| Selection box on the menus (arrows / W A S D / D-pad / mouse); **E** or A goes on (**Enter** where Q / E turn pages), Esc, B or a right click goes back. Enter and Space work everywhere | ✅ Tested |
| Quitting from the title asks first, with No selected | ✅ Tested |
| Actions bar: what each key or button does on the screen | ✅ Tested |
| Phone: map, items, log, notes, key items and options with keys, controller and mouse | ✅ Tested |
| Load Game, merchant, security keypad, memos, radio, results, "You Are Dead", Mercenary menus | ✅ Tested |

## Playing it

### From a release

The release (a Windows zip) has **no game files in it**. A setup step recompiles the game on your computer from your own
`Resident_Evil__Degeneration_1.03.00_ios_2.2.1.ipa` (unedited, from your own purchase). It takes a minute or a few and
needs nothing else installed: the zip brings a small C compiler (clang from llvm-mingw) and
[Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN), which upscales the game's menu, text and HUD images in the
background during your first starts.

Only version **1.03.00** works for now. Setup checks the game's code first and says so if your copy is another version
or isn't the unedited game.

- **By hand:** unzip the release, then run:

  ```
  red-prepare.exe --ipa=<your .ipa>
  red-run.exe game
  ```

  `red-prepare` makes the `game` folder: a copy of your `.ipa`, maps, `rc_game.dll` (the recompiled game) and
  `textures/load` (the upscaled images, filled while you play). It's yours only: never share that folder.
- **[RecompLauncher](https://recomplauncher.com):** the zip carries the launcher's file (`recomplauncher.json`).
  ⚠️ Not tested in the launcher yet.

### Building it from your own copy

You need:
- **The game:** `Resident_Evil__Degeneration_1.03.00_ios_2.2.1.ipa`, unedited, from your own purchase.
- **Tools:** [Rust](https://rustup.rs) (MSVC toolchain), Visual Studio Build Tools (C++) and CMake.

```powershell
powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1 -Ipa <your RE: Degeneration 1.03.00 .ipa>
```

```powershell
target\release\red-run.exe build
```

On macOS or Linux (not tested): `tools/build-unix.sh <your RE: Degeneration 1.03.00 .ipa>`.

**Never share what you build.** `build\` and a built `red-run` contain the recompiled game: they are yours only.
The same goes for anything made from your `.ipa`: textures, dumps, saves.

### Options

They go after `red-run.exe game` (or `build`).

| Option | |
|---|---|
| `--windowed` | start in a window (Alt+Enter switches at any time) |
| `--scale=N` | render scale 1-8 (default: from your screen; 1 = the original look) |
| `--upscale=off` | no built-in enlargement of the 2D images (AI-upscaled files are still used) |
| `--mute` | no sound |
| `--home=DIR` | save folder (default `build\home` in the folder you start it from) |
| `--controller=N` | only controller N drives the game (0 = all) |

## Controls

| Action | Keyboard / mouse | Controller |
|---|---|---|
| Move | W A S D, arrows | left stick |
| Aim (hold) | right mouse; the mouse aims | LT; left stick aims |
| Fire | left mouse while aiming, Space | RT |
| Action (doors, ladders, pick up, take, next) | E | A |
| Knife out / away | F | LB |
| Slash (knife out) | left mouse, Space | RT |
| Reload | R | X (Switch: Y) |
| Phone (map, items, log) | Tab | Y (Switch: X), Start |
| Turn around | Shift + S, or S twice quickly | D-pad down |
| Dodge left / right while aiming | Shift + A / D | D-pad left / right |
| Step forward / back while aiming | Shift + W / S | D-pad up / down |
| Timed circles in cutscenes | W A S D, arrows, click | D-pad, left stick |
| Use an item instead of taking it | R | X (Switch: Y) |
| Go on in menus | E, Enter, Space (Enter, Space where Q / E turn pages) | A |
| Back in menus | Esc, Backspace, right click | B |
| Skip a cutscene | Esc, Backspace | B |
| Change page in menus | Q / E | LB / RB |
| Phone's map: move / change floor | W A S D, arrows, mouse drag / + and - | left stick, D-pad / RT and LT |
| Controls picture (Esc / B close it too) | F1 | View |
| Full screen / window | Alt + Enter | |

Controller buttons go by the letter printed on them. LB / RB are L1 / R1 on a PS5 controller and L / R on a Switch one.

## Layout

| Tool | What it does |
|---|---|
| `tools/red-analyze` | Reads the `.ipa`: function map, imports, vtables, switches; translates ARM / Thumb to C |
| `tools/red-check` | Checks translated functions against a real ARM CPU (dynarmic) |
| `tools/red-run` | Native runner: guest memory, dyld-like linking, iOS / UIKit / GL ES / audio layers, run loop |
| `tools/red-prepare` | Release setup on the player's PC (recompile their own `.ipa` into `rc_game.dll`) |

## Licences and credits

- This project's code: MIT, see `LICENSE`.
- `tools/red-run/src/gles/`: from [touchHLE](https://github.com/touchHLE/touchHLE), Mozilla Public License 2.0
  (see each file's header). The build downloads touchHLE's open-source ARM libraries (libgcc, libstdc++; their
  licences come with them).
- `vendor/PVRTDecompress/`: Imagination Technologies' PVRTC decoder, MIT (`vendor/PVRTDecompress/LICENSE.md`).
- Releases bundle Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT) and clang from llvm-mingw
  (Apache-2.0 with LLVM exceptions): see `THIRD-PARTY.txt` in the release.
- Built at compile time, not stored here: SDL2 (zlib licence) through touchHLE's rust-sdl2 fork (MIT), symphonia
  (MPL-2.0) and the other crates in `Cargo.lock` under their own licences.
- Resident Evil: Degeneration and everything in it belong to Capcom. This repository holds none of it, and it is not
  affiliated with or endorsed by Capcom.

## For developers

Where the port stands: `docs/STATUS.md`. How the recompiler, checker and native layer work, with every debug switch:
`docs/DEVELOPMENT.md`. The controls and the decisions behind them: `docs/DESIGN-CONTROLS.md`. What came from the RE:VS
port: `docs/HANDOFF-FROM-REVS.md`.
