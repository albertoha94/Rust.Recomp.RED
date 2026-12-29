# Resident Evil: Degeneration (iOS) Recomp

A native PC port of **Resident Evil: Degeneration for iOS** (version 1.03.00). The build recompiles the game's own ARM
code to C on your computer, from your own copy of the game, and runs it natively: no emulator. Written in Rust, on the
toolchain of the [Resident Evil: Mercenaries VS.](https://github.com/albertoha94/Rust.Recomp.ReVS) and
[Resident Evil 4](https://github.com/albertoha94/Rust.Recomp.RE4) recomps (this game has another engine, the Airplay SDK).

| System | Status |
|---|---|
| Windows | ✅ Runs: release `.zip`, or built from source |
| macOS (Apple Silicon) | ✅ Runs: release `.dmg`, or built from source (`tools/build-unix.sh`) |
| Steam Deck (SteamOS) | ✅ Runs: release `.AppImage`, or built from source (`tools/build-unix.sh`) |
| Other Linux (x86_64) | ⚠️ Not tested: the same `.AppImage` |

**This repository contains no part of the game.** You need your own `.ipa`: see "Playing it" below.

## Features

✅ Tested: checked in real runs, by script or by hand. ⚠️ Not tested yet: the code is there but nobody has checked
it yet, please report what you find.

### Main features

| Feature | Status |
|---|---|
| Native recompiled game: 17,088 game functions translated, from the title into the levels | ✅ Tested: every chapter loads and plays, with its cutscenes and Tyrant fights. A player has finished the story on Normal (1.2.3) |
| Sound effects and music, without gaps or stutter | ✅ Tested |
| Saves, the language and the settings kept across restarts; Continue reaches the level in about 4 s | ✅ Tested |
| Full screen by default; **Alt+Enter** switches to a window, and the game starts as you left it; `--windowed`, `--fullscreen` | ✅ Tested on Windows |
| macOS: the system's own full screen (green button, or **Option+Return**); the game keeps running while the green button's menu is open | ✅ Tested. ⚠️ Going in with one and out with the other: not tested |
| Leaving the window in gameplay (Alt+Tab) frees the mouse and opens the phone, the game's pause | ✅ Tested |
| Sharper picture: renders several times the game's 480 x 320, picked from your screen (1080p: 4x, M1 MacBook Air: 6x); `--scale=1..8` | ✅ Tested (about 60 frames a second on an M1 MacBook Air and a Steam Deck) |
| **AI-upscaled menus, text and HUD:** made 4x larger on your own PC with Real-ESRGAN (bundled), one image at a time in the background while you play; each shows from the next start on | ✅ Tested |
| Without a Vulkan graphics card, the port enlarges those images itself | ⚠️ Not tested |
| The intro movie (the game's only movie), with sound, on every system; a key, button or click skips it | ✅ Tested |
| Windows: the game's icon (from your `.ipa`) on the window and the taskbar, and a Desktop and Start menu shortcut made at the first start (`--no-shortcut`: none) | ✅ Tested |

### Playing with mouse and keyboard, or a controller

| Feature | Status |
|---|---|
| Third person shooter controls: the mouse is captured in gameplay; hold the right button to aim, left click fires | ✅ Tested |
| Mouse aim: the aim goes as far as the mouse moved, slow or fast, with the gun and the knife | ✅ Tested |
| **Mouse Speed** in Settings, at the title and in the phone; the mouse also follows the game's Invert Y-Axis | ✅ Tested |
| Walking with W A S D or the left stick: turns in place with no slide; diagonals run as fast as W; aiming with keys or the stick at twice 1.1.0's speed | ✅ Tested |
| Turn around, and while aiming dodge and step, on Shift + W A S D or the D-pad | ✅ Tested |
| Timed circles in cutscenes: W A S D, arrows, D-pad, left stick or a click; the key shows on the circle; one sound for a hit, another for a wrong or late key | ✅ Tested in two of the five levels that have them |
| Actions (open, climb, jump, take, struggle) on one key, shown on screen when the game offers them | ✅ Tested |
| Controls picture on **F1** / View | ✅ Tested |
| **Choose your own buttons**: Recomp settings > Controls, for the controller and for keyboard and mouse. Prompts, hints and the controls picture follow. Aim can be held or switched on and off | ✅ Tested on Windows, the Mac and the Steam Deck with simulated input. ⚠️ Not tested with real paddles, touchpads or side buttons; the translations not read by native speakers |
| Steam Deck: the right trackpad turns the aim while L2 is held or the knife is out | ✅ Tested with simulated input. ⚠️ Not tested by hand, nor in Gaming Mode |
| Steam Deck: in Desktop Mode, the keys and clicks Steam makes from the controller are ignored | ✅ Tested with simulated input. ⚠️ Not tested by hand |
| macOS: Xbox One / Series controllers with a USB cable (macOS has no driver for them; the port brings its own). Bluetooth ones work without it | ⚠️ Built in, not tested with a real controller yet |
| Prompts and controls picture for Xbox, PS5, Switch and Steam Deck controllers, following the device you use | ✅ Tested with simulated input. ⚠️ Not tested with each real controller |
| The port's own labels (action bars, prompts, controls picture, Recomp settings, Achievements page) in the game's language: English, French, Italian, German and Spanish. Achievement names stay in English | ✅ Tested with keyboard and simulated controllers. ⚠️ Not read by native speakers |
| Tutorial hints name the key or button to press on the device you use, in the game's five languages | ✅ Tested with simulated input. ⚠️ Not tested with each real controller; not read by native speakers |

### Menus and windows

| Feature | Status |
|---|---|
| Selection box on the menus (arrows / W A S D / D-pad / mouse); **E** or A goes on (**Enter** where Q / E turn pages), Esc, B or a right click goes back. Enter and Space work everywhere | ✅ Tested |
| **Recomp settings** in Options, at the title and in the phone: full screen, graphics, sharpness, the laser sight's color, overall volume | ✅ Tested. ⚠️ Not tested: the Deck's real Gaming Mode; the full screen switch on macOS and the Deck |
| Quitting from the title asks first, with No selected | ✅ Tested |
| Actions bar: what each key or button does on the screen | ✅ Tested |
| Cutscenes: **Skip** shows (one slim row under the subtitles) and works only while the game's own skip arrow is up, with a click sound; the radio's Next and Skip have sounds too | ✅ Tested |
| Memos: Q / E (LB / RB) turn the pages; the arrows and the D-pad too | ✅ Tested |
| Phone: map, items, log, notes, key items and options with keys, controller and mouse | ✅ Tested |
| Treasure counter: the phone's Map shows how many of the 17 treasures you have in this playthrough, in the game's five languages | ✅ Tested with keyboard and simulated controllers |
| Load Game, merchant, security keypad, memos, radio, results, "You Are Dead", Mercenary menus | ✅ Tested |
| No room for an item: the screen shows the item, how full the case is and what the item needs; **Items** (Tab) opens the phone there to make room | ✅ Tested with keyboard, mouse and simulated controllers |
| Achievements: the game's own 36, which the iOS game never shows. A popup at the bottom when you earn one, all of them under Extras > Achievements, and reported to [RecompLauncher](https://recomplauncher.com) when it starts the game (the popup stays away while the launcher shows its own) | ✅ Tested, also with the real launcher on Windows |

## Playing it

### From a release

Releases (a Windows zip, a macOS `.dmg` and `.zip`, and a Linux / Steam Deck `.AppImage`) have **no game files in them**. A setup step recompiles the game on your computer from your own
`Resident_Evil__Degeneration_1.03.00_ios_2.2.1.ipa` (unedited, from your own purchase). It takes a few minutes at
most. On Windows and Linux nothing else needs to be installed: the download brings its own C compiler. All of them bring
[Real-ESRGAN](https://github.com/xinntao/Real-ESRGAN), which upscales the game's menu, text and HUD images in the
background during your first starts.

Only version **1.03.00** works for now. Setup checks the game's code first and says so if your copy is another version
or isn't the unedited game.

- **Windows, by hand:** unzip the release, then run:

  ```
  red-prepare.exe --ipa=<your .ipa>
  red-run.exe game
  ```

  `red-prepare` makes the `game` folder: a copy of your `.ipa`, maps, `rc_game.dll` (the recompiled game) and
  `textures/load` (the upscaled images, filled while you play). It's yours only: never share that folder.
  On the first start, `red-run` adds a Desktop and a Start menu shortcut, "Resident Evil Degeneration
  (Rust.Recomp.RED)", with the icon of your `.ipa` (the exe itself keeps a plain icon: the release holds
  nothing of the game). The window and the taskbar show that icon too.
  You can move or rename the folder later. The shortcuts keep pointing to the old place: delete `shortcut.txt` in
  `game\home` and start the game once to get new ones.
- **macOS (Apple Silicon):** open `Rust.Recomp.RED-v<version>-macos-arm64.dmg`, drag **RE Degeneration** into
  Applications and open it. It asks for your `.ipa`, sets the game up and starts it; later starts go straight to the
  game. Setup needs Apple's Command Line Tools (`xcode-select --install` in Terminal). The app isn't signed by an Apple
  developer account: the first time macOS blocks it, so open it once, then click **Open Anyway** in System Settings >
  Privacy & Security. The game, saves and log go in `~/Library/Application Support/Rust.Recomp.RED/`.
- **Steam Deck / Linux (x86_64):** in Desktop Mode, download `Rust.Recomp.RED-v<version>-linux-x86_64.AppImage`,
  make it executable (Properties > Permissions, or `chmod +x`) and open it. Same steps as on macOS, with nothing to
  install. Data goes in `~/.local/share/Rust.Recomp.RED/` (`game/`, `home/`). To play from Gaming Mode, add the
  AppImage to Steam as a Non-Steam Game.
- **[RecompLauncher](https://recomplauncher.com):** each package carries the launcher's file (`recomplauncher.json`; on macOS use the `-macos-arm64.zip`).
  ✅ Tested on Windows: installing, updating and playing. ⚠️ Not tried in the launcher on macOS or the Steam Deck yet.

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

On macOS or Linux: `tools/build-unix.sh <your RE: Degeneration 1.03.00 .ipa>` (Rust, CMake and a C compiler: on macOS
the Xcode Command Line Tools). Then `target/release/red-run build`.

**Never share what you build.** `build\` and a built `red-run` contain the recompiled game: they are yours only.
The same goes for anything made from your `.ipa`: textures, dumps, saves.

### Options

Most are in the game: **Options > Recomp settings**, at the title and in the phone.

| Setting | |
|---|---|
| Full screen | on or off, at once (as Alt+Enter) |
| Graphics | Upscaled: the menus, text and HUD made sharper on your PC. Original: as on the iPhone. After a restart |
| Sharpness | Auto (from your screen) or 1x to 8x the iPhone's picture. After a restart |
| Laser color | the laser sight's beam and dot: red, blue, green or yellow |
| Overall volume | music, effects and the movie together, on top of the game's own sliders |
| Reset to defaults | puts all of these back, but not the buttons |
| Controls | choose your own buttons, see [Controls](#controls) |

They are kept in `settings.json` in the save folder. If one ever stops the game from starting, delete that file, or start
the game with e.g. `--scale=1`.

The same can be given when starting the game, and wins over the page: that row is then dimmed and says where it was set.
On Windows options go after `red-run.exe game` (or `build`); on Linux after the AppImage, e.g.
`./Rust.Recomp.RED-...AppImage --windowed`. On macOS and Linux an `options.txt` in the data folder (see above; versions
1.0 and 1.1 made one) is still read, and wins over the page too: delete it to set everything in the game.

| Option | |
|---|---|
| `--windowed`, `--fullscreen` | how the game starts (Alt+Enter switches at any time) |
| `--scale=N` | render scale 1-8, or `auto` (from your screen); 1 = the original look |
| `--textures=original` | the iPhone's own images; `upscaled`: the sharper ones |
| `--laser=COLOR` | `red`, `blue`, `green` or `yellow` |
| `--volume=N` | overall volume, 0 to 100 |
| `--upscale=off` | no built-in enlargement of the 2D images (AI-upscaled files are still used) |
| `--mute` | no sound |
| `--no-movies` | skip the intro movie |
| `--home=DIR` | save folder (default `build\home` in the folder you start it from) |
| `--controller=N` | only controller N drives the game (0 = all) |
| `--no-shortcut` | Windows: don't make the Desktop and Start menu shortcuts on the first start |

## Controls

These are the buttons the game starts with. To change them, open **Recomp settings > Controls** (in Options, at the title or in the
phone). Each action has two places. Choose one, then press the new button. If another action had it, the two swap.

- **Delete** / X clears a place, **R** / Y gives the action its first buttons back, and the last row resets the whole list.
- **Aim mode**: Hold, or Toggle (one press aims, the next stops).
- Esc and Start always open the phone, and a page button always works, so you can always get back to this page.
- Menus keep their own keys (arrows, Enter, Esc, A, B). Only changing pages and the Map's floors can be moved.
- The buttons are in `settings.json` with the other settings.

| Action | Keyboard / mouse | Controller |
|---|---|---|
| Move | W A S D, arrows | left stick |
| Aim (hold) | right mouse; the mouse aims | LT; left stick aims (Steam Deck: the right trackpad too) |
| Fire | left mouse while aiming, Space | RT |
| Action (doors, ladders, pick up, take, next) | E | A |
| Knife out / away | F | LB |
| Slash (knife out) | left mouse, Space | RT |
| Reload | R | X (Switch: Y) |
| Phone (map, items, log; pauses the game) | Tab, Esc | Y (Switch: X), Start |
| Turn around | Shift + S, or S twice quickly | D-pad down |
| Dodge left / right while aiming | Shift + A / D | D-pad left / right |
| Step forward / back while aiming | Shift + W / S | D-pad up / down |
| Timed circles in cutscenes | W A S D, arrows, click | D-pad, left stick |
| Use an item instead of taking it | R | X (Switch: Y) |
| Go on in menus | E, Enter, Space (Enter, Space where Q / E turn pages) | A |
| Back in menus | Esc, Backspace, right click | B |
| Skip a cutscene (while its skip arrow is up) | Esc, Backspace (E, Enter too) | B (A too) |
| Turn a memo's page | Q / E, arrows | LB / RB, D-pad |
| Change page in menus | Q / E | LB / RB |
| Phone's map: move / change floor | W A S D, arrows, mouse drag / + and - | left stick, D-pad / RT and LT |
| Controls picture (Esc / B close it too) | F1 | View |
| Full screen / window | Alt + Enter (macOS: Option + Return) | |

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
- `vendor/LiberationSans/`: the Liberation Sans Bold font, for the port's labels on macOS and Linux, SIL Open Font
  License 1.1 (`vendor/LiberationSans/LICENSE`).
- Releases bundle Real-ESRGAN (BSD-3-Clause) with realesrgan-ncnn-vulkan (MIT). The Windows zip also bundles clang from
  llvm-mingw (Apache-2.0 with LLVM exceptions), the AppImage Zig (MIT) and the AppImage type2 runtime (MIT). See
  `THIRD-PARTY.txt` in the release. `tools/release/package-unix.sh` makes the macOS and Linux packages.
- Built at compile time, not stored here: SDL3 (zlib licence) through the sdl3 crate (MIT), on macOS libusb (LGPL-2.1,
  shipped unchanged beside the game as `libusb-1.0.dylib`), symphonia (MPL-2.0) and the other crates in `Cargo.lock` under their own licences.
- Resident Evil: Degeneration and everything in it belong to Capcom. This repository holds none of it, and it is not
  affiliated with or endorsed by Capcom.

## For developers

Where the port stands: `docs/STATUS.md`. How the recompiler, checker and native layer work, with every debug switch:
`docs/DEVELOPMENT.md`. The controls and the decisions behind them: `docs/DESIGN-CONTROLS.md`. What came from the RE:VS
port: `docs/HANDOFF-FROM-REVS.md`.
