# Status and handoff: Rust.Recomp.RED

Native PC port of **Resident Evil: Degeneration for iOS 1.03.00** by static recompilation (ARM/Thumb → C), built
on the player's PC from their own .ipa. Same architecture as `Rust.Recomp.ReVS` (see `HANDOFF-FROM-REVS.md`).
Day-by-day details: `DEVELOPMENT.md`.

## What works (2026-12-20)

- Boot → Airplay splash → attract demo (3D airport) → title menu → difficulty → story text → first cutscene →
  radio (Hunnigan) screens → **gameplay**, with the HUD, sound and music (AudioQueue).
- Keyboard, mouse and controller in gameplay and menus, laid out as the user decided on 2026-12-12
  (`DESIGN-CONTROLS.md`): the touch HUD is hidden (drawing only), mouse aim by distance through the game's own
  aim angles, knife toggle on F / LB, phone on Tab / Y, the actions rail in the left gutter, a "Quit game?"
  dialog on the title, the controls picture for keyboard, Xbox, PS5, Switch and Steam Deck. Table below.
- Button tables for every title-menu sub-screen reached so far, Settings, Language and About included.
- The game's state comes from its own code (hooked functions, `gamestate.rs`), never from the HUD pictures.
- Render scale (default 4x, `--scale=N` / `RED_RENDER_SCALE`), texture dump / replace / built-in upscale,
  Real-ESRGAN setup path, the release pipeline (no game code in the release, `red-prepare` builds it from the
  player's .ipa, fingerprint check for 1.03.00).

- **Saves are kept between launches** (2026-12-14; before, every launch started from the empty first save: the game
  deletes the other of its two save files with `remove`, which the port didn't have). CONTINUE checked with a copy
  of the user's save.

- **Every chapter was loaded and tried by script** on 2026-12-19, with all cutscenes and the three Tyrant fights (last section
  of `DEVELOPMENT.md`). The countdown is under the health bar, clear of the action prompt, which also names Enter, Exit, Check and Talk.

- **2026-12-20:** sound without gaps or stutter; cutscenes show Skip only with the game's skip arrow, in a slim row under the
  subtitles, with sounds for Skip, the radio and the timed circles; memos turn on Q / E; the game's icon on the window and the
  taskbar, with Desktop / Start menu shortcuts on Windows. Checked by the user on Windows.

- **2026-12-21:** a Recomp settings page in Options, at the title and in the phone (full screen, graphics, sharpness, laser
  color, overall volume), kept in `settings.json`; Esc opens the phone; levels load about twice as fast. Tried by the user on Windows; checked in hidden runs on the Mac and the Deck.

- **2026-12-26 (in 1.3.6):** the port's own labels, pages, controls picture and achievement descriptions are in the game's language (French, Italian, German,
  Spanish), with the game's own words where it has them; achievement names stay in English. One file has the words: `labels.rs`. Checked in hidden runs on Windows, the Mac and the Deck, with simulated controllers.

- **2026-12-28 (after 1.3.6, not released):** the player's own buttons, on a Controls page in Recomp settings (`bindings.rs`, `customize.rs`; `DEVELOPMENT.md`, last section). Checked in hidden runs on Windows, the Mac and the Deck.
  Not checked: real paddles, touchpads and side buttons, the Deck's back buttons through Steam, a "down" timed circle, the radio and chapter results with changed buttons.

A player has finished the story three times (their report, 2026-12-23, with a log from 1.2.3).

Not checked yet: real PS5 / Switch controllers, the Steam Deck's controls by hand
and in Gaming Mode, a real controller on a Mac (wired Xbox ones are
supported since 2026-12-19, SDL3 and libusb as in RE4, but only checked without one), Linux systems other than SteamOS.

## The engine is different: which handoff features apply

The handoff (`File/RE4-iOS-HANDOFF.md`) comes from Capcom's MT/Bio4-engine iOS games. RE:D is an Airplay SDK
game, so everything that hooks that engine's code by address does not carry over:

| Handoff feature | RE:D |
|---|---|
| Recompiler, runtime, OS / UIKit / GLES layer, threads as fibers | **Used** (with the RVCT and Airplay fixes in `DEVELOPMENT.md`) |
| Render scale | **Works** (`--scale=N`, default 4) |
| Texture dump / replace (`--dump-textures`, `textures/load/<hash>*.png`) | **Works** (2D and PVRTC 3D textures) |
| Built-in upscale (`--upscale`) + Real-ESRGAN at setup | **Works**; `tools/textures.txt` lists RE:D's HUD icons, control pad, logos and 29 text sheets |
| Controller / keyboard | **Done again for RE:D**: touches on the game's own HUD buttons (no engine hooks) |
| Release pipeline (`red-prepare`, RecompLauncher manifest, GitHub Actions) | **Renamed for RE:D**, libsqlite3 dropped (RE:D doesn't link it), fingerprint `78fd5c88ea91ca8a` |
| Debug switches (`RED_*`, `--watchdog`, `--tap`, `--key`, `--shots`) | **Work**; new ones listed below |
| 60 fps in-between frames (interp) | Not applicable: needs the Bio4 engine's camera / model / animation hooks. `--fps` has no effect (no render hook). |
| LYT menu edits, recolor, title-screen image edits | Not applicable (Bio4 layout files) |
| Bio4 player hooks (HUD bits, player state) | Not applicable; RE:D's own functions are hooked instead (`gamestate.rs`: gameplay, aiming, which screen) |
| Split-screen / Local Match (GameKit) | Not applicable (RE:D has no multiplayer) |

## Controls

Decisions and the rules behind them: `DESIGN-CONTROLS.md`. Gameplay (the mouse is captured while the window
has the focus; losing the focus in gameplay opens the phone, the game's pause):

| Action | Keyboard / mouse | Controller (Xbox names) |
|---|---|---|
| Move (up / down) and turn (left / right) | W A S D, arrows | left stick |
| Turn around (walking, weapon down; one press) | Shift + S (also S or Down twice within 0.3 s, not drawn on F1) | D-pad down (also the left stick flicked back and let go, not drawn) |
| Aiming - Dodge left / right (the game's quick step; gun up, not the knife) | Shift + A / D | D-pad left / right |
| Aiming - Step forward / back | Shift + W / S | D-pad up / down |
| Aim (hold); let go: lowers the gun | right mouse | LT |
| Turn / raise the aim while aiming, gun or knife | the mouse (by distance) | left stick |
| Fire; slash with the knife out | left mouse, Space | RT |
| Knife: out, again: away (never slashes; since 2026-12-14 the draw doesn't either) | F | LB |
| Reload (the game's own, a shake on the phone; nothing with a full clip, with the knife out or under F1) | R | X (PS5 Square, Switch Y) |
| Interact: door, ladder, drop down, window... (when the game shows its action icon) | E | A |
| Timed circles in cutscenes (the key shows on the circle) | W A S D, arrows (or click the circle) | D-pad, left stick |
| Taking an item: take, use now, leave | E / Enter, R, Esc / right click | A, X (Switch Y), B |
| The case is full: OK, Items (the phone, on Items) | E / Enter / Space / Esc / Backspace / right click, Tab | A or B, Y (Switch X) or Start |
| "You Are Dead": retry, quit | E / Enter / Space, Esc / Backspace / right click | A, B |
| "Results" after a Mercenary run: retry, scores | E / Enter / Space, Esc / Backspace / right click | A, B |
| Save lists (Load Game): five rows | Q / E (also Page Up / Down; wheel, drag) | LB / RB |
| Merchant: move, a page (Buy, Sell, weapon list), $ / hand, back | Up / Down (wheel), Page Up / Down (three rows, not shown), E / Enter / Space, Esc / Backspace / right click | D-pad / stick, LB / RB, A, B |
| Security keypad: type, press the key in the box, clear, leave | 0-9 * # (also the numpad), E / Enter / Space, Backspace, Esc / right click | D-pad + A, A, X (Switch Y), B |
| Memo: pages, close | Q / E, Left / Right (not A / D), Esc / Backspace / right click | LB / RB, D-pad (not the stick), B |
| Recomp settings: change, switch / Reset, back | Left / Right (click, wheel, drag), E / Enter / Space, Esc / Backspace / right click | D-pad / stick, A, B |
| Chapter end and unlock notices: continue; Credits: skip | E / Enter / Space; Esc / Backspace / right click | A; B |
| Phone (open and close; the game's pause); its pages | Tab, Esc; Q / E | Y, Start (Switch: X); LB / RB |
| Controls picture (the game keeps running) | F1 (Esc closes it; then a second Esc opens the phone) | View (B closes) |
| (nothing) | | B |

Keys win over the mouse, the mouse over the stick. **Mouse aim** writes the game's own angles: the yaw at
`*(P + 0x48) + 0x14` and the aim's pitch at `*(P + 0x20) + 0x554` (P the player; 4096 a turn, pitch -512..512), 2 units a
landscape point (up / down 3, `PITCH_GAIN`: the camera follows the pitch only in part, so the picture now moves
as far both ways), the fraction kept for the next pass (`aim.rs`), with the knife out too. Moving the mouse also ends
the game's auto-aim, as moving the pad does (`player::aim_moved`). (Until 2026-12-14 it went through the globals 0x239c94 / 0x239854: after Continue the first is
another object, and the mouse didn't turn Leon.) With no player it falls back to the old speed tilt of the pad. Left clicks in gameplay that are not firing are
dropped (no stray touches).

**Interact** (2026-12-13; the 2026-12-05 note "no context action" was wrong, it was only checked in the first
minutes): near a door, a ladder, a raised edge, a window..., the game shows its **action icon** (texture
0x2f40e92f67708114 and others, one per action) in the aim button's place (435, 194), and a touch there does the
action (a second one while a door swings kicks it). The port knows it from game code: 0xcb910 (state 3 of the
HUD's action-button state machine 0xcb8ca) runs every step while the icon is up (`gamestate::action`). E / A
then do the action by the game's own call (0xe53c4, `player.rs`, 2026-12-14; a door opens with a direction held too, 2026-12-27; a grab's Struggle and the kick still
tap (435, 192)). With the aim held or the knife out only Struggle counts (2026-12-24, issue #3). Take: an item counts for 0.25 s after its offer ended and, within 45 cm, whichever way Leon faces
(the game: in its volume, about 65 cm, and within 45 degrees of its centre). **Centred prompt (mock 7, approved 2026-12-13, `interact.rs`):** the game's right-edge icon
and glow are hidden for drawing (hud.rs); the port draws the game's icon cell 44 x 44 at (240, 258) with the
game's glow (blue; red for a grab), a faint disc, and under it the plate "label [key]" (y 284-308, centred on
x 240; the key follows the device: [E], Xbox / Switch / Deck (A), PS5 Cross); grab: plate 70 %, red line, a red
ring pulsing out of the key. 0.2 s fades, crossfade when the action changes. After E / A the prompt fades out from the press (the game keeps offering the action ~5 frames) and finishes its fade as it was when the climb, drop, jump or a cutscene leaves gameplay (fixed 2026-12-14: it was cut when gameplay ended); a known screen (phone, radio, story, title) cuts it at once, also on its first frame. Not after a grab's Struggle (pressed repeatedly). Which action: `action.rs` asks the
game's own 0xfd418(player `*(*(0x238d20)+0x1c)`, ...) on the game thread (the HUD's icon elements ask the
same, 0xda928); it returns the action's text id hash (the action object `*(0x238d48)+0x60` is empty for all
of these). Seen: `ID_Ingame_Open` door (locked or not) "Open" cell (0,2); `ID_Ingame_ClimbUp` ladder "Climb"
(5,1); `ID_Ingame_JumpDown` hatch "Drop down" (4,0); `ID_Ingame_JumpThrough` window "Jump" (1,2);
`ID_Ingame_Take` a pickup "Take" (2,3); `ID_Ingame_ShakeOff` zombie grab "Struggle" (3,1), urgent. In the table
but not seen: `ID_Ingame_Kick` "Kick" (4,1), `ID_Ingame_ClimbThrough` "Climb over" (1,1). Any other id: the cell
the game drew at its right-edge spot (drawing only) with the key alone. Not while aiming or with the knife out (the same place is the fire button then).
While the icon is offered, aim and fire send **no touch** there (the user, 2026-12-13: holding the right mouse
at the ladder climbed it): an aim pressed then waits and aims once the icon has gone (if still held), a held
fire is let go; only E / A do the action. An aim press held back plays the game's `ui_dud` once (not while held, not when the icon
appears under an aim already held).
**Under the game's in-level message** (2026-12-14; e.g. E at the first double door: "The door appears to be locked
from the other side", a banner low on the screen over the prompt's place): the prompt is not drawn while the
message is up and fades in again (0.2 s) when it closes, if the action is still offered. Known from game code:
the message object `m` (0xa9728(m, ms) opens it and sets byte `m + 0xa4`; 0xa974c(m) steps it every game step and
closes it with 0xa970c when its timer `m + 0xa8` runs out, 3000 ms for the door). `gamestate::message_up` = opened
during this frame, or stepped in the last 3 frames with the byte still set; gfx.rs drops the prompt's shapes at
draw time with it (exact on the message's first and last frames), input.rs hides the fade. E / A are unchanged:
pressed while the message is up they tap the icon and the game re-opens the message (timer restarts), as a touch
does; the game has no close-on-tap for it.
Reload (2026-12-14): R / X call 0xe363c, what the game's shake calls. Walking too: the control pad rests until it starts (2026-12-27). Fired empty, the gun also reloads by itself.

**The HUD** (`hud.rs`): in gameplay the pad (ring, centre, its four glowing arcs: textures found by hash, hidden
only where the pad sits) and the walk / aim / fire / knife buttons (cells of the HUD icon sheet, at x > 390) are
not drawn; touches still go there. The game's phone icon (cell 7,3, top left) is not drawn either (2026-12-18; Tab / Y still
touch its place): the game's own "?" (icon sheet cell 128,192) is in that corner with [F1] / (View) under it, and gives way to the
scheme notice's icon while that is up. On the title menus and the phone pages the
round X back icon (bottom left) is not drawn either. `RED_HUDLOG=1` logs each decision once.

**Menus and other screens** (tables in `screens.rs`: title, difficulty, options, Settings, Language, extras,
About, story pages, radio, the phone's map / items / log and key items / options pages): a selection box moved
by arrows / W A S D / D-pad / left stick (repeat after 0.22 s, then every 0.055 s) or by the mouse; the box
starts on the first entry the game has enabled, and greyed entries are never stepped onto or hovered
(`screens::Cond`, read from the game's save manager, below). E / Enter / Space / A select, E being the key shown; where Q / E turn pages (the phone's pages, the save
lists) Enter is shown and E only pages (2026-12-18, `actions::Confirm`). Esc / Backspace / B / right
click go back; in the phone Tab / Y also close it and Q / E (LB / RB) turn the pages. **Items** (2026-12-14,
`phone.rs`): up / down / the wheel move the game's own selection, the box is on the selected row (any of the three
slots), Enter / A open its actions page; the hand icon is not drawn and its place takes no click. The small arrows
over and under the list move the selection a row too (click, or hold), as Up / Down do; the rest of the strips over and
under the three slots takes no click (2026-12-15). **Settings** (`sliders.rs`, 2026-12-15): Left / Right (A / D, D-pad,
stick) move the selected slider a level, 0-9 the volumes, 0-15 brightness, at the title and in the phone. Actions (Use or
Equip, Examine, Discard, Cancel: only those the item allows), Examine and the Yes / No dialogs (also End game, Quit
game, Delete High Scores) have their rows read from the game; Yes / No starts on No. On the title, Back opens "Quit game?" (on No; Back / right click = No;
a right click never opens it). Story and radio: E / Enter / Space / A next, Esc / B skip. The port's own
pointer replaces the OS cursor there (2026-12-14): shown when the mouse moves, hidden by keys / controller buttons,
moved by the right stick, over the black bars too. **Take screen, radio buttons** (`take.rs`, 2026-12-14). Use on a real Green Herb pickup while hurt (health set by poke to 40), by R, pad X
and a click on the hand: 70, the herb gone, the bag unchanged; at full health Use isn't offered (2026-12-15). **"You Are Dead"** (`dead.rs`, 2026-12-15): Retry and Quit centred low
with their keys, pressed keys only (nothing held while dying acts); the game's own buttons are hidden and take no click.
Retry starts the level again; Quit goes to the title (Mercenary: to its high scores), nothing asked, no save touched. The
same screen and buttons serve Mercenary deaths. **Phone: Log, Key Items, notes, Map** (2026-12-16,
`phone.rs`, `pda.rs`): the Log and Key Items work as Items (first entry selected at opening; Enter / A reads a note); Left / Right or Q / E
turn a note's pages, with the page count; arrows, W A S D, D-pad, left stick or a mouse drag move the Map, + / - or RT / LT change floors. A Log
of more than 19 entries no longer stops the game. **Message window in a level** (`notes.rs`; the crank door): OK by Enter, Space, E, Esc, A, B
or the mouse. One press does one thing in every menu: what is held while the screen changes waits until it is let go
(`State::presses_done`; before, E on Equip also turned the page). Mouse only, but not
reachable by a player: the tutorial window (no level uses it) and "touch the screen to resume" (needs iOS's pause request). **Merchant, security keypad, memo, chapter end, Credits, unlock notices** (2026-12-16): all by keyboard, controller and mouse; nothing is
bought, sold or upgraded without Yes, a key held from before does nothing, and the radio is no longer mixed up with the merchant or
the keypad (`DEVELOPMENT.md`, last section). The F1 picture lists gameplay keys only since 2026-12-15 (no phone or
take rows, none for this screen: each shows its own), each drawing centred in the panel with its labels. The actions rail (left gutter, x 4, bottom 316, radio 266) shows Move / Page / Select / Back
(Quit) for the device in use; the scheme notice is always top left.

The HUD positions are in `tools/red-run/src/input.rs`, the screens in `screens.rs`, their signals in
`gamestate.rs`, the port's colours in `palette.rs`, the controls art in `controls_art.rs` (generated by
`tools/controls-art/gen_red.py rs` from RE4's approved drawings; `svg` mode writes them for review).

## Build and run (developer)

```
powershell -ExecutionPolicy Bypass -File tools\build-windows.ps1 -Ipa File\Resident_Evil__Degeneration_1.03.00_ios_2.2.1.ipa
target\release\red-run.exe build
```

By hand: `red-analyze functions <ipa> build`, the two libraries (`--base=0x700000` / `0x800000`),
`red-analyze recompile <ipa> build all --lib=build/lib/libgcc --lib=build/lib/libstdc++`, then
`cargo build --release -p red-run` (the C compiles on all cores, about 1 minute).

Useful runs:

```
target\release\red-run.exe build --frames=2400 --mute --screenshot=build\shot.bmp --shots=600,1200
target\release\red-run.exe build --tap=1200:240,138 --tap=1500:240,138 --tap=2400:240,205   (New Game, Normal)
```

Timing is real time, so scripted frame numbers drift by a few hundred frames between runs.

## Debug switches added for RE:D

| Switch | What it does |
|---|---|
| `RED_FSLOG=1` | Every file call (open, stat, read, lseek ...) with its result |
| `RED_CALLLOG=N` | The first N OS calls: name, r0-r3, return address |
| `RED_FNTEST=ADDR:r0,r1,r2,r3;...` | Runs one game function on these registers before `main` and prints r0-r3 |
| `RED_NO_AUDIOQUEUE=1` | No AudioQueue output |
| `RED_UPSCALE_ONLY=HASH,...` | `--upscale` only for these images |
| `RED_STALL=F:MS` | The host stalls MS ms after frame F (timing tests) |
| `RED_GLDEBUG=1` | Per distinct draw: vertex box (float or fixed point), eye / NDC position, the matrices |
| `--coverage=FILE --coverage-at=F1,F2,...` | The game functions that ran, one file per window (`FILE.F1` = start to F1, `FILE.F2` = F1 to F2, ...): diff them to find a screen's own function |
| `RED_TRACE_SPANS=1` | With `RED_TRACE_FN`: at exit, the frame spans each traced function ran in (`spans 0xADDR: a-b c-d`) |
| `RED_TRACE_MAX=N` | With `RED_TRACE_FN`: log only the first N calls (0: none, spans only) |
| `RED_EPOCH=S` | The game's clock (gettimeofday, time) starts at Unix time S (repeatable runs) |
| `RED_INPUTLOG=1` | Input lines live (keys, buttons, menu screens and presses) |
| `RED_RBCHECK=1` | With each screenshot: how bright the game's own renderbuffer is (is black the game's or the port's?) |
| `RED_GLSTATE=F` | From frame F: the GL state of the first draws (colour array, texture, blend, depth, framebuffer binding), the game's clears, depth range and framebuffer calls |
| `--key=F1-F2:NAME` | Also `MouseRight` (held), `MouseRightClick`, `MouseMove:dx,dy` (every frame), `Wheel:n`, `Pad:a`, `Axis:lefty=-1` / `rightx`, `Unfocus` (focus lost at F1, back at F2), `Hover:x,y`, `Click:x,y` |
| `--control=FILE` | A hidden run steered by lines added to FILE (key, shot, peek, poke, dump, trace, cov, unlock, quit; `ctl.rs`) |
| `RED_HIDDEN_FULL=1` | With `--hidden`: the hidden window at the size full screen uses (layout and mouse mapping) |
| `--hidden` / `RED_HIDDEN=1` | The window is never shown (no full screen); the mouse is never captured, warped or hidden (logged with `RED_INPUTLOG`). Use it for every scripted run |
| `--dump=F1,F2,...:FILE` | Memory dumps at several frames (`FILE.F1`, ...); one frame keeps `FILE` |
| `RED_DEVICE=xbox` / `ps5` / `switch` / `deck` | Forces the controller kind for prompts, the notice and the controls picture |
| `RED_BIND="controller.reload=b;keyboard.reload=G,MouseMiddle"` | Other buttons for this run (`-`: none; `keyboard.aim_mode=toggle`). The player's file isn't written |
| `RED_BIND_AT="1500:keyboard.aim_mode=toggle"` | The same, from that frame on |
| `RED_KEYS="W=Z,A=Q"` / `RED_MAC_KEYS=1` | Letters printed on the keyboard / the names of a Mac's keys |
| `RED_SETTINGS=1` | A test run (`--frames`, scripted, hidden) reads and writes `settings.json` in its `--home`; without it such runs do neither |
| `RED_GAMING_MODE=1` | As in the Deck's Gaming Mode: the Full screen row is dimmed |
| `RED_LZMA=check` / `game` | The game's LZMA decoder beside the native one, compared on every call / the game's alone |
| `RED_HUDLOG=1` | Each HUD draw decision once (pad textures and icon-sheet cells with their place, hidden or drawn), and each other one-quad sprite texture's place in gameplay |
| `RED_AUDIOLOG=1` | When an AudioQueue's buffers go from quiet to sound and back: queue, peak, frame |
| `RED_INPUTLOG=1` | Also "action icon shown / gone" (the game's action button) and "interact" |

The older ones (`RED_TRACE_FN`, `RED_GLERR`, `RED_TEXLOG`, `RED_WATCH`, `--watchdog`, ...) work as in ReVS.

## Known issues and next steps

1. **The intro movie plays** since 2026-12-18 (`movie.rs`, `mpeg4.rs`; it is the game's only movie). Its sound
   matches FFmpeg's, but nobody has listened to it in the game yet. Scripted runs that start a new game pass
   `--no-movies`, or their frame numbers move.
2. **The story by hand, start to end**: every chapter, scene and menu was loaded by script (2026-12-19), and a player has
   finished it three times (reported 2026-12-23, log from 1.2.3). An area not seen yet can still hit a function the analyzer missed: the run stops with
   `halt 2 at 0xADDR (lr ...)`. So far each such miss was a rule in `DEVELOPMENT.md` (mixed-mode factory
   functions, vtable pointers, setup instructions before a push): check the bytes there with a disassembler and
   extend the rule rather than adding the address.
3. ~~LOAD GAME > either row stops the game~~ **fixed 2026-12-15** (was `halt 2 at 0xd8301`): the analyzer missed the select handler
   0xd8300. New vtable-slot rule in `red-analyze` (`DEVELOPMENT.md`, last section): 7 functions added, no other function's C changed.
   **Load Game, Mercenary (stage, weapon set, results), High Scores and its lists have keys since 2026-12-15** (`menus.rs`,
   `results.rs`; brief `docs/design/menus2-2026-12-15.md`). The title's
   Yes / No questions and Settings from the phone have one since 2026-12-15. Add them as the others
   (`DEVELOPMENT.md`, "Finding a screen's function").
4. ~~Random black screen~~ **fixed 2026-12-05**: the software-frame path (`present_pixels`) bound framebuffer
   0 and never put the game's FBO back; whether a software frame came after the game's one-time FBO bind was
   timing (it also explains the old "four stalls during loading → black" note).
5. Ladders, windows, hatches and the other actions: on E / pad A with the centred prompt (`interact.rs`), each one named.
6. The release path was checked end to end on 2026-12-18 (zip, `red-prepare`, two hidden starts): setup takes about
   20 s on the developer's PC. Setup itself upscales nothing: all 38 listed images are made at run time, so a
   background worker upscales them one at a time while playing (`esrgan::later`), for the next start.
7. ReVS / RE4 leftovers: `--player`, `--gk-peer`, `--import-save` (it looked for another game's save) and the split-screen
   stubs were removed on 2026-12-20. Left: `--fps` and its in-between frames, part of the frame loop, with no effect.
8. 82 blob "functions" are not translated (NEON, coprocessor, `udf`): data decoded as code so far. If a run ever
   stops in one, look again.
9. **Greyed menu entries (fixed 2026-12-13)**: read from the same fields the game's setup functions test, in
   its save manager `S = *(0x238d18)` (`screens::refresh` every pass): CONTINUE = byte S+0x33d and a used save
   record in the list *(S+0x18) (count *(S+0x1c), 0x94 bytes each, used = first byte non-zero); LOAD GAME and
   Options' Delete Save Data = a used record in that list or in *(S+0x8) (count *(S+0xc)); Mercenary = byte
   S+0x319; High scores = *(S+0x2fc) or *(S+0x30c). The title box starts on NEW GAME with no save, on CONTINUE
   with one (the game's order). The Load Game screen's and High Scores' own rows are read from the rows themselves
   (`menus.rs`, 2026-12-15). Language starts on the current language since 2026-12-25.
10. **Mouse aim and the game's options**: done 2026-12-19 (`mouse_speed.rs`): the mouse follows Invert Y-Axis and has its own
    Mouse Speed row in Settings. The pitch's lower limit (+512) is assumed to mirror
    the measured upper one (-512).
11. The F1 picture is drawn over the running game (by decision, no pause); the game's keys still work under it,
    except interact (E / pad A, the grab's Struggle included), ignored while it is up (2026-12-14, the user: E at
    the ladder climbed and closed the picture); a press held through the close acts only after a fresh press
    (`build/review-2026-12-12/after7/`). Still working under it: move, aim, fire / slash, knife, phone (Tab / Y /
    Start: leaves gameplay, so it closes the picture), Esc / B (close the picture), focus loss (the phone).
    The centred interact prompt is hidden while it is up (2026-12-14: it showed faintly through the dim): gone on
    the first picture frame, fading in over 0.2 s after F1 closes if the action is still offered
    (`build/review-2026-12-12/after6/`). The other port overlays over gameplay don't cover it: the scheme notice
    is top-left, the quit dialog is on the title only.
12. **Menu sounds (done 2026-12-13)**: the port's box plays the game's own list sounds: `ui_highlight` when it
    moves (keys, D-pad, stick, mouse hover; every screen table), as the game's lists do; a press that can't move it is silent
    (`ui_dud` until 2026-12-27; now in play only: an aim held back, a circle missed) (0xa6cae; list+0x20 / +0x24, set by 0xa6d40). The quit dialog: `ui_highlight` between
    Yes / No, `ui_back` on No, `ui_select` on Yes (the game now quits after the 0.2 s fade, so it is heard). The
    game plays a sound by name with 0xa5160(`*(0x238d40)`, djb2 of the lowercased name, 0, 0); `sound.rs` queues
    the name and plays it on the game thread at the entry of the sound manager's per-step update 0xa509a (0xa5428 until 2026-12-20: issue 17).
    `RED_INPUTLOG=1` logs "sound NAME". The title's own buttons have no press sound (the game plays none).
13. ~~An empty ring in the aiming tutorial~~: the hints lit touch buttons the port doesn't draw. That ring was hidden since
    2026-12-13, but the knife's ring and four blue marks round the pad still pulsed. **Fixed 2026-12-26**: a hint lights
    nothing (`tutorial.rs` `highlights`; `DEVELOPMENT.md`, 2026-12-26).
14. In-level messages: only the locked-door message was checked (2026-12-14, `build/review-2026-12-12/after4/`).
    Other messages that use the same object (0xa9728 is also called from 0xa94cc) hide the
    prompt too; a message drawn by other code would not. The tutorial hints at the top are other code and leave
    the prompt alone (they do not overlap it).
15. **Achievements** (2026-12-14, looked at only): the game has its 36 (1000 points; names and texts in the string
    table) and unlocks them (Use a herb to full health: "Never felt better!", id 12, saved and read back), but shows
    nothing on an unlock and no menu opens its list screen (0xd41a4, `fe_Achievements`). Table in DEVELOPMENT.md.
    Reported to RecompLauncher since 2026-12-19 (`achievements.rs`, `launcher.rs`); in the game too
    (`achievements_ui.rs`): a popup at the bottom centre, a row in Extras and the page of 36.
16. **Full screen** is a borderless window one pixel taller than the display (2026-12-14, RE4's fix: recorders
    lose a window of exactly the display's size). Recording itself has to be tried by the user.
17. ~~The game stopped on taking the shotgun~~ (a player's log, v1.1.0: `call to 0, lr 0xd3979`): the
    port's menu sounds were started inside the game's walk over its playing sounds; now at the sound manager's update
    (2026-12-20). **That was not enough: 1.2.1 still stopped**, at the door after the shotgun (the end of chapter 2) and at the end of
    chapter 5, every time. E / A itself ran inside the same walk. **Fixed 2026-12-21**, reproduced before and gone after
    (`DEVELOPMENT.md`, last section). In 1.2.1 and before.

The designer's gaps of 2026-12-12 (`design/improvements-2026-12-12.md`) and how they stand:

| # | Gap | Now |
|---|---|---|
| 1 | Focus regain could re-capture the mouse behind another window | Fixed: captured only in gameplay with the focus |
| 2 | Alt+Tab did not pause | Fixed: focus loss in gameplay opens the phone |
| 3 | Title: Back quit with no confirm; right click did nothing | Fixed: "Quit game?" dialog; right click = back |
| 4 | Phone items past the two rows unreachable | Fixed 2026-12-14 (the game's own selection step) |
| 5 | Screens with no table; cutscene / message skip unchecked | Fixed: every screen has its table (issue 3) |
| 6 | Mouse aim by speed | Fixed: by distance, the game's own angles; Invert and Mouse Speed since 2026-12-19 (issue 10) |
| 7 | Controller layout off the cross-port decision | Fixed: knife LB toggle, slash RT, B nothing |
| 8 | Repeat timings, drawn pointer, bar order | Fixed: 0.22 / 0.055 s, OS cursor only, rail order |
| 9 | Xbox glyphs only | PS5, Switch, Deck prompts and pictures added (checked with `RED_DEVICE`; no real pad of those kinds tried) |
| 10 | Mercenary controls not checked | Checked 2026-12-19, both stages (scripted input): works; Results no longer takes a press left over from the fight |

## Rules (unchanged from ReVS)

No game code or assets in the repository or the release: `build/` and `*.ipa` are git-ignored; screenshots,
dumps and replacement textures stay in `build/`.
