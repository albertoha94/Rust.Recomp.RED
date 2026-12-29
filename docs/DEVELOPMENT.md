# Development log

Game: Resident Evil: Degeneration for iOS 1.03.00 (`Resident_Evil__Degeneration_1.03.00_ios_2.2.1.ipa`, executable
`residentevil`, iPhone OS 2.2.1). It is **not** a Capcom MT Framework / Bio4 engine game like RE4 or RE:VS: it was
made with Ideaworks3D's **Airplay SDK 3.7.0beta** (later called Marmalade). Addresses below are game addresses
(the executable's first slice).

## 2026-12-02: project set up from the RE4 / ReVS recomp

Started from `Rust.Recomp.ReVS` 0.3.2 by way of the RE4 port (`File/RE4-iOS-HANDOFF.md`, copied to
`docs/HANDOFF-FROM-REVS.md`). Tools renamed `red-*`, env vars `RED_*`.

### How an Airplay game is laid out

- The Mach-O is a small Objective-C **loader** (symbols kept: `s3e*_platform`, `-[S3EViewController ...]`,
  `_s3eStackSwitchCallS3EFuncR12`, `_RunOnMainThread`, ...) plus the game itself, linked by RVCT as one blob:
  `_g_s3e_code` at 0x35600. Game code runs to about 0x114150, its read-only tables (vtables, constants) to about
  0x134740, its data to 0x21da84, where the loader's own ARM code starts.
- The blob has no symbols. Game code calls the loader (and so the OS) through import thunks that put the target
  in `ip` and call `_s3eStackSwitchCallS3EFuncR12` (0x291ac).
- Code fingerprint (first slice `__text`, FNV-1a 64): `78fd5c88ea91ca8a` (`red-analyze check`).
- Data files: `main.dz` (a DTRZ archive) and `data-gles1/...` group files, read through Airplay's own file layer.

### Analyzer (function discovery) for RVCT code

RVCT mixes ARM and Thumb functions freely, puts tiny virtual functions after literal pools and calls helpers in
the middle of others. Rules added (`tools/red-analyze/src/main.rs`, `code.rs`, `data.rs`):

1. **Read-only table scan** of the blob: an odd word pointing into Thumb code, or a 4-aligned one into ARM code, is
   a function start when it sits on a boundary (after an end, padding or a literal pool). Tiny leaves (`bx lr`, one
   instruction + `bx lr`) are accepted in either mode. The scan repeats until it finds nothing new (each start
   narrows the ranges the next round judges by: type-name getters `adr r0; bx lr` followed by their string).
2. **RVCT static-constructor table** (`ldr r4; add r4,pc; ldr r5; add r5,pc`): self-relative offsets.
3. **Thumb push prologue** with up to three set-up instructions before the push (`ldr` literal, `mov` hi, `movs`
   imm), longest first. (`movs rd, rm` set-up was tried and dropped: it made bogus starts in ARM division helpers.)
4. **Mixed-mode factory functions** (`mov r0,#size; push {r4,lr}; bl alloc; ...`) alternate ARM and Thumb: a Thumb
   push right after an ARM function's end, and an ARM `<insn>; push {..lr}` right after a Thumb end (or its padding
   halfword), are starts.
5. **Tail calls into the middle of a function split it** (RVCT's division helpers share tails), on instruction
   boundaries only. Switch cases that land past the end of the piece holding the switch split the same way.
6. A Thumb conditional branch leaving its function is a tail call. Starts inside the blob's data are dropped.
7. **`__ARM_common_switch8`** (0x104f58), called by Thumb `blx` with a byte table after the call: decoded as a
   switch (`thumb_switch8_call`), translated to a C `switch` on r3.
8. `bx rN` Thumb returns: walk back over `add sp` / ALU instructions to the `pop` that loaded rN.

Result: 17,078 game functions translated of 17,156 found (95.9 % of the code bytes; the rest is mostly data decoded
as code: NEON / coprocessor / `udf`), libgcc and libstdc++ 2,590 / 2,592.

### Translator fixes

- **Computed jump `add pc, pc, rM, lsl #k` with no table.** It matched the `addls pc, pc, rX, lsl #2` jump-table
  form first and became an empty `switch`, so RVCT's 64-bit division (`__aeabi_uldivmod`, 0x357a4, an unrolled
  loop entered this way) always ran all 8 steps: every 64-bit divide was wrong (2^32 / 3 gave 0x2aaaaaaaa). The
  projection matrix is built with it: the far plane came out 32 times too big and **every frame was black**. Now an
  always-executed `add pc` with no table of `b` after it is the computed jump (`switch (r << k)` over the
  function's own instructions). `RED_FNTEST=3570c:0,14,fff40000,ffffffff` runs one function on given registers.
- **MSVC miscompile**: after a 64-bit value was truncated to 32 bits, a following `switch` indexed its jump table
  with the full 64-bit register. `rc_add` (rc_cpu.h) now works in 32 bits only.
- `fldmx` / `fstmx` with an odd word count; out-of-function switch cases call the next piece.

### Runner (Airplay loader and OS)

- `airplay.rs`: the stack-switch layer is native. `_s3eStackSwitchIsEnabled` → 0, `IsSwapDisabled` → 1, and the
  bridge 0x291ac copies the 8 stack arguments and calls the target on the same stack (the loader's own version
  pushed 9 registers first, so stack arguments were off: glTexImage2D got a bogus border).
- `audioqueue.rs`: AudioQueue output (Airplay's sound and music: 16 kHz mono 16-bit), mixed into the SDL output.
  `RED_NO_AUDIOQUEUE=1` turns it off.
- Fixed-point GL entry points (`gl*x`), `exit`, `CFRunLoop*`.
- **Reference counting for the game's own classes**: `release` to zero sends `dealloc` to instances of classes the
  game defines. Airplay's movie controller (`S3EViewController`) unlinks itself from the list
  `s3eVideoIsPlaying` reads only in `dealloc`; without it the game waited for the (skipped) intro movie forever.
- `presentRenderbuffer:` yields to the main thread (window events, `--frames`): Airplay's game thread draws in a
  loop of its own.
- **Built-in upscaling runs on its own thread** and the result is uploaded at the next draw. Done inline (30 ms per
  text sheet), four or more stalls while the game loaded left every later frame black (a single stall of the same
  length after a frame does not; the cause inside the game is not known).
- Crash report on Windows (vectored exception handler: module offset, data address, stack limits, last OS call).
- Debug switches added: `RED_FSLOG`, `RED_CALLLOG=N`, `RED_FNTEST`, `RED_UPSCALE_ONLY`, `RED_STALL=F:MS`,
  `RED_GLDEBUG` now also reads fixed-point vertices and prints the matrices.

### Build speed

`tools/red-run/build.rs` compiles the generated C on all cores (one static library per file, linked whole-archive):
a C rebuild went from about 8 minutes to 46 s.

### State at the end of 2026-12-02

Boots through the Airplay splash, the attract demo (3D airport), the title menu, the difficulty menu, the story
text, the first cutscene, the radio screen and into gameplay; the player walks, turns, aims, shoots and uses the
knife from keyboard and controller. See `STATUS.md`.

## 2026-12-05: third person shooter controls and the port's UI (RE4 / ReVS handoffs)

### Gameplay and screen signals (no HUD pictures)

The touch HUD will be hidden later, so the port never reads it to know the game's state. Instead a few game
functions are hooked (`main.rs` `add_hook` sets bit 2 in the coverage table; `rc_trace` calls
`gamestate::on_enter`), and the presented frame each last ran in says what is up:

| Signal | Function | Runs |
|---|---|---|
| gameplay | 0x86d14 | every step of gameplay (not menus, phone, cutscenes, radio, attract demo) |
| not aiming | 0xe4b00 | every gameplay step except while aiming |
| title / difficulty / radio | 0xaee70 / 0xbced0 / 0x9a76c | every step of that screen (0x9a76c also on the phone) |
| story (cutscenes) | 0xa7934 with the manager's +0x74 not 0, in a level | every step of a scene (0xf72ec until 2026-12-19, wrong: last section) |
| options / extras / phone | 0xa8838 / 0xa08c8 / 0xa8a50 | every step of that screen |
| phone pages: map / items / log + key items / options | 0xdf6d4 / 0xd3a38 / 0x7b0b4 / 0xf55be | once, as the page opens (the handlers that run every step: 2026-12-16, last section) |

**Finding a screen's function**: run to the screen with `--coverage=F --coverage-at=A,B` (window A..B on the
screen), subtract the windows of other screens and of gameplay (a set difference of the address lists), then run
the candidates with `RED_TRACE_FN=... RED_TRACE_SPANS=1 RED_TRACE_MAX=0` and keep one whose span covers the
screen exactly (and ends when you go back). Note the attract demo runs player code, so gameplay must be diffed
against it too. Taps for that: title after the demo (tap at 1200 dismisses the demo, 1500 hits the menu).

### The random black screen

About half the runs drew nothing but the port's UI. `RED_RBCHECK` showed the game's renderbuffer itself black;
`RED_GLSTATE` showed the depth buffer as 24 bits in black runs and 16 in good ones: the game was drawing into the
window's framebuffer, not its FBO. RE:D binds its FBO once at start and never again; `present_pixels` (the CG
splash's software frames) bound framebuffer 0 and did not restore it. A software frame after that one bind
(timing) lost the game's binding for good. Now saved and restored (and the 2D texture binding). This is also
what the old "stalls during loading → black" note saw.

### The port's UI

`palette.rs` (all colours, picked from RE:D's teal phone / radio frames), `systext.rs` (Arial via GDI for
labels), `screens.rs` (per-screen button tables, back / next / page buttons), `actions.rs` (actions bar, bottom
left right of the game's own round back icon, x 52), `notice.rs` (scheme notice and icon), `controls.rs`
(controls picture, F1 / View). Mouse: `window.rs` relative mode in gameplay (`set_relative`), the system cursor
hidden in menus (the port's pointer instead).

## 2026-12-12: controls review carried out (decisions in `DESIGN-CONTROLS.md`)

The designer's review (`design/improvements-2026-12-12.md`, mocks in `build/review-2026-12-12/mocks`) and the
user's four decisions (rail in the left gutter; knife toggle that never slashes; F1 picture without pause; the
scheme notice always top left, the radio's skip icon kept), built in this order: focus and capture, layout,
menus, the port's UI, the HUD, mouse aim, docs.

### Hidden test runs

`--hidden` (or `RED_HIDDEN=1`): the SDL window is created hidden, never full screen, and the mouse is never
captured, warped or hidden (`window.rs` logs "mouse would be captured / let go" under `RED_INPUTLOG`). Screenshots
and frames work as usual. Every scripted run uses it with `--mute`.

### Drawing-only HUD filter (`hud.rs`)

`glVertexPointer` / `glTexCoordPointer` are recorded; `glDrawArrays` / `glDrawElements` (client-side indices)
ask `hud::filter` first, which can skip the draw or redraw only some of its triangles:

- the pad: textures by hash (`textures.rs`: ring 0x6bc6fcb755bc6a7c, centre 0x754013118359aef2, the glowing
  up / down / left / right arcs 0xbaadcbdd273bc18b, a 64 x 64 PVRTC glow), skipped in gameplay only where the
  pad sits (centre x < 170, y > 150): Airplay draws its 2D HUD through a perspective projection as well, so
  "orthographic" can't tell HUD from scene;
- the HUD icon sheet 0x93334f7e46ba0015 (512 x 256, 8 x 4 cells of 64): per triangle, the cell from the centre's
  texture coordinates and the place from the centre's position through modelview x projection → NDC →
  landscape (rotation aware). **Airplay's SHORT texture coordinates are 12-bit fixed point** (4096 = 1.0,
  IW_GEOM_ONE), not pixels and not 0..1: dividing by the texture size gave nonsense cells. Cells (col, row):
  walk (0,3), aim (5,3), fire (2,2), knife (3,0), phone (7,3), back X (7,2), skip >> (6,0), "?" (2,3).
  Gameplay hides the four button cells at x > 390 (not all icons there: the phone's zoom + / - pass through
  that place for ~8 frames); menus hide the X at x < 60, y > 260.

State never comes from this: `gamestate.rs` sets the mode, the filter only draws.

### Screen signals added

Found as before (coverage diff, then `RED_TRACE_SPANS`):

| Screen | Function | Note |
|---|---|---|
| Settings | 0x9db26 | 0xa1710, 0xaf52c, 0xd1b28, 0x10aaec, 0x10ab54, 0x112b50 span it too |
| Language | 0xaece4 | |
| About | 0x99288 | no buttons, back only |

### Mouse aim by distance: the game's angles

Memory dumps (`--dump=F1,F2,...`) while aiming with turns right, right, left, then a pitch, searched for words
that move with the turn (a small Python diff of the dumps): Leon's matrix (object `*(0x237d0c)`, rows at
+0x88) is rebuilt every frame, so writing it does nothing; the angle it comes from is
`*(0x239c94) + 0x1fc`, an Airplay angle (4096 a turn: 3387 = 297.7 degrees matched the matrix's atan2). The
aim's pitch is `*(0x239854) + 0x56c`: 0 level, holding up goes to -512 (45 degrees) at ~4.6 a frame and stops
there; letting go of the aim sets 0. Both objects start with 0x11fd6c (one class). Writing either takes at once
and stays (yaw +512 turned Leon 45 degrees; pitch -200 raised the gun). `aim.rs` adds 2 units per landscape point
of mouse motion, keeps the fraction, clamps the pitch, and falls back to the old speed tilt if the class word
doesn't match. Checked: 200 px slow (100 frames) and 200 px fast (10 frames) both turned exactly 200 units;
150 px up raised 150. The game's Invert and the port's Mouse Speed apply since 2026-12-19.

### Controls art for five devices

`tools/controls-art/`: RE4's generators (lib2, ps_ns, ps7, grp, d3, kbd2) and the recorder (`conv_rec.py`)
copied; `gen_red.py svg DIR` writes the five pictures as SVG (byte-identical to the approved mock's
`assets/ctl_*.svg`), `gen_red.py rs FILE` the Rust tables in `controls_art.rs` (polygons triangulated at build,
with a test that every label stays inside 40..440). Device by USB ids (Sony 054c → PS5, Nintendo 057e →
Switch, Valve 28de:1205 → Deck, else Xbox), `RED_DEVICE` forces one. SDL3 names face buttons by place; `window::Button::of`
gives the printed letter (a Switch's A is A), so no face-letter swap.

### Still open

Greyed title entries from game code (the title's object is a tree of UI elements, `this` of 0xaee70 =
0x404bcdb8 on a fresh home; the saves' bytes don't show a plain "empty" mark); Settings sliders by Left /
Right (done 2026-12-15, below); Language starting on the current language (done 2026-12-25, last section); the quit dialog's sounds; item scrolling past two rows
untested (STATUS.md, issues 9 to 11).

## 2026-12-13: Interact (the game's action icon), greyed menu entries

### Doors: the action icon was never pressed

The user could not open a door. RE:D does have a context action (the 2026-12-05 "no context action" was wrong):
near a door, ladder, raised edge or window the game draws its action icon (door: texture 0x2f40e92f67708114) at
landscape (435, 194), the aim button's place, and a touch there does it; nothing in the port touched it there
outside aiming. Found by a coverage diff (`--coverage-at`) between walking up to the door and away: 9 functions
ran only while the icon was up, all ending as Leon left; 0xcb910 is state 3 of the HUD action-button state
machine 0xcb8ca and reads the action object `*(0x238d48)+0x60` (type via +0x14). `gamestate::action` = 0xcb910
ran in the last 3 steps. E / controller A (Cross on PS5) tap (435, 192) then, unless aiming or knife out; the
prompt is drawn under the game's icon (435, 222). Hidden runs (scratch homes): the first double door ("locked
from the other side", the game's own answer), the ladder right of the start (climbed), the hatch upstairs
(dropped down), the window on 1F (Leon jumped through into the next corridor). Script pitfall: a key held across
a cutscene or climb is stale, release and press W again.

Aim blocked at the icon (the user's decision, same day): the tester climbed the ladder by holding aim, since
aim taps the same spot. While `gamestate::action` is true an aim press sends no tap (`aim_wait`, it aims when the
icon goes) and the fire hold there is released. Hidden run (ladder script): right mouse held 5710-5800 at the
ladder, "aim held back", no climb, the icon stayed; E at 5850 climbed (screenshots); aim at 4401 / 5610 away
from it worked.

### Greyed entries

The title's setup (in 0xaee70) enables CONTINUE by 0x8b53e and LOAD GAME by 0x8b876 || 0x8b7d2 (the save
manager `*(0x238d18)`, 0x94-byte records); Extras (0xa08c8) Mercenary by byte +0x319, High scores by +0x2fc /
+0x30c; Options (0xa8918) Delete Save Data by the LOAD GAME check. `screens::refresh` reads them each pass and
`Btn::when` marks the rows. Tested: a copy of the fresh home (box on NEW GAME, LOAD GAME / Mercenary / High
scores skipped) and a save record poked used after the title opened, then Options and back (the game whitened
CONTINUE / LOAD GAME, the box started on CONTINUE). No real progress save exists on this PC (build/home's two
saves are the same as the fresh one's: options only).

### Menu sounds: the game's own list sounds

The game's music is a sample-based tracker in its own mixer (s3eSound channel callback 0x88f90 → 0x88cd8, state
at 0x238dac, 0x24-byte voices); only one s3eSound channel is ever played (frame ~369), so audio logs can't tell
effects apart. Tracing play calls around the aim and a shot found the effects call: 0xa5160(manager
`*(0x238d40)`, name hash, 0, 0) → 0xa4e9c (look the sound up) → 0xa50ea (play). The hash is 0x46244: djb2
(5381, x33) of the lowercased name. Listing its callers with the names they hash: phonebuzz (0xc0e34),
guncock, noammo, suspend, zombiemoan, and 0xa6bb0 / 0xa6bcc, which play a list's sounds at +0x24 / +0x20.
They are called only by 0xa6cae, the game's own list step (+1 / -1, with wrap), and 0xa6d40 sets them to
ui_highlight (moved) and ui_dud (can't move) for every list; the title and Options lists hold 0x17817eba /
0x206c741f. ui_select and ui_back are used by in-game menus (0xd253c, 0xdc548). A title tap plays nothing (its
buttons have no sound), which is why the first coverage diffs found no sound call.

`sound.rs` queues a name and plays it on the game thread at the entry of 0xa509a (the sound manager's per-step
update, every step from the title on; 0xa5428 until 2026-12-20, wrongly), through `guest_call`, as the game's own call does. Checked (hidden runs,
`RED_TRACE_FN=0xa5160,0xa50ea`): every port move called 0xa5160 with 0x17817eba and 0xa50ea got sound object
0x40682658; Up at the top: ui_dud (0x40682730); quit dialog Left / Right: ui_highlight; No: ui_back
(0x406826e8); Yes: ui_select (0x406826a0), then the window closed after the fade.

### Still open

The Load Game screen's and High Scores' greyed rows (no tables); an unlocked door not yet opened in a
test run (the action fires, see above); the empty ring during the aiming tutorial.

## 2026-12-13: the centred interact prompt (mock 7)

Which action the game offers: the action object `*(0x238d48)+0x60` (named in the first notes) is 0 for the
door, ladder, hatch, window and grab; 0xcb910 then takes its other path, 0xfd418(player `*(*(0x238d20)+0x1c)`,
&id, &aux, &flag, &extra), and its icon setter 0xcba18 never runs in this HUD mode (byte `*(0x238d68)+0xc` set).
The icons are separate HUD elements, each tagged with an id at +0x14; 0xda928 (one call per element per step)
asks 0xfd418 and shows the element whose tag matches. The id is the djb2 hash of a text id: 0xfd418 itself
returns ID_Ingame_ShakeOff (grab), ID_Ingame_Kick, ID_Ingame_Use or asks the object in reach (virtual +0x60).
`action.rs` makes the same call on the game thread at the entry of 0xa509a (per-step sound update, 0xa5428 until 2026-12-21; scratch
words below sp, the fifth argument at [sp]) while `gamestate::action` is up. Logged ids (RED_INPUTLOG "action
id"): door 0x10db9433 ID_Ingame_Open, ladder 0xd37915cd ID_Ingame_ClimbUp, hatch 0x76c0b0f5 ID_Ingame_JumpDown,
window 0x1ec0c9be ID_Ingame_JumpThrough, a pickup 0x10de1306 ID_Ingame_Take, grab 0xc0043f28 ID_Ingame_ShakeOff
(ClimbUp / JumpDown / Take are not plain strings in memory: found by hashing candidate names). Cells: the
icon-sheet cell the game drew at (435, 194) with each id (RED_HUDLOG). `interact.rs` draws the mock (new
`Ui::Ring` for the glow and the pulse); hud.rs hides the game's icon cell and glow texture 0x2f40e92f67708114 at
that spot while it is up.

### Mock 7 glitches (tester, after3)

Reproduced frame by frame (hidden run, `--shots` every frame) and fixed:
1. The game's right-edge icon showed at full strength for 2 frames (5704-5705) before the port hid it: hiding
   waited for `gamestate::action`, which lags the game's draw. Now hud.rs hides, in gameplay, every icon-sheet cell
   and the glow texture at the action spot (395-475, 154-234) from their first frame: only action icons and the
   (hidden) aim / fire buttons are ever drawn there (RED_HUDLOG). After: no edge icon in 5702-5707; the prompt fades
   in from 5706. (The aim tutorial's ring at that spot goes too: it was an empty ring, STATUS issue 13.)
2. Fade-out: once the game stops naming the action, 0xfd418 returns no id while the signal still holds for a few
   frames; the prompt switched to the no-label look ("Clin[E]"). Now no id = not offered, so it fades out as it
   was ("Climb [E]" in 5725-5732).
3. The first gameplay frame after a radio / story screen showed the pad, aim, knife and the radio rail (6436-6437):
   the HUD mode and the port UI came from the input pass, which had not seen gameplay yet. Now
   `gamestate::gameplay_now` (the player update ran during this frame) makes hud.rs hide in gameplay mode, and
   gfx.rs skips a menu-built port UI (`ui_gameplay` false) on such a frame. After: 6435, the first gameplay frame,
   shows neither (and no port prompts for that one frame).
The prompt still ended abruptly when the action started a climb or cutscene (gameplay ends): fixed 2026-12-14, below.

## 2026-12-14: the interact prompt under the game's in-level message

The locked double door's message ("The door appears to be locked from the other side. It won't budge.") is a
banner low on the screen, drawn over the centred prompt (tester, after3 04c). Found by a coverage diff
(`--coverage-at=4980,5008,5040,5100`, doorE script: E at 5010): functions that ran in both message windows and
not in the prompt-only window were exactly one, 0xa974c. Read in the recompiled C: a message object `m` keeps its
state at `m + 0xa0`: byte +4 (`m + 0xa4`) shown, +5 timed, word +8 (`m + 0xa8`) the timer in ms, byte +0xc a HUD
state copy (0xa774c of `*(0x238d48)`; a change closes it). 0xa9728(m, ms) opens (from 0xa98fe, an event
handler, with 0xbb8 = 3000 ms for the door; also from 0xa94cc), 0xa96fc steps it if shown by calling 0xa974c,
which counts down and calls 0xa970c (close: clears +4 / +5). `RED_TRACE_FN=0xa9728,0xa970c`: open in the step of
frame 5011, first message frame 5012; close in the step of 5191, last message frame 5191. A second E at 5100
tapped the icon and the game opened the message again (timer restarted, closed at 5283): no close-on-tap.

`gamestate::message_up(frame)`: 0xa9728 ran during this presented frame, or 0xa974c ran in the last 3 and
`m + 0xa4` is still set (`m` = r0 of the last call; `gamestate::on_enter` now gets r0). Since gfx.rs `present`
runs at the end of the game's step, reading it there is exact: `Gfx.ui_prompt` marks the prompt's shapes in the
gameplay UI and present drops them while the message is up (input.rs lags, so the first message frames would
otherwise still show it). input.rs passes it to `interact::Fade::frame(.., hidden, ..)`, which drops the prompt
at once and fades it in afresh after the close. Checked every frame (`build/review-2026-12-12/after4/`): 5012 to
5191 no prompt, 5192 none, fade in 5193-5204; E and Xbox A during the message behave as before.

## 2026-12-14: the prompt fades out after E (climb, drop, jump)

Reproduced every frame (`build/review-2026-12-12/after5/`, old exe, ladder): E in the pass of 5106, the prompt stayed
at full strength until 5109, faded 5110-5113 and was gone at 5114 at half strength. Two causes, both from the log:
1. The game keeps offering the same action for ~5 frames after the tap (0xcb910 runs, 0xfd418 still names
   ClimbUp), so the fade-out only began when the id went to 0.
2. The player's update 0x86d14 (`gamestate` GAMEPLAY) stops while Leon climbs / drops / jumps;
   5 frames later (`in_gameplay`) input.rs switched to `menu()`, which reset `INTERACT` (`Fade::new()`) and built
   a UI without the prompt: the cut. Same for the hatch (E 5541, out 5549) and the window (E 6245, out 6251).
Fix (input.rs): E / A on a non-urgent action sets `State.used` (id, frame); while the game still offers that same
id the prompt counts as not offered, so it fades out from the press. Cleared when the offer ends or changes, the
in-level message opens (the locked door: the prompt returns when it closes) or after 30 frames still offered
(nothing happened). Not for the grab (Struggle is pressed again and again). `menu()` no longer resets the fade on
an unknown screen (`gamestate::screen` None: the climb, the drop, the jump, a cutscene): it runs
`Fade::frame(.., None, ..)` so the prompt finishes its 0.2 s fade as it was (label, cell, key), and sets
`Gfx.ui_prompt` for it; on a known screen (phone, radio, story, title...) the fade is reset at once. gfx.rs drops
the prompt's shapes at draw time also when a known screen's function ran this frame and the player's did not
(`gamestate::screen_now`): the phone's first frames no longer show it before the input pass has left gameplay.
The quit dialog and its last frame set `ui_prompt` to empty. The hud mode is unchanged (Mode::None out of gameplay;
the game's own icon stops drawing before then). After: ladder fade 5107-5116, hatch 5542-5551, window 6246-6255,
label fixed, nothing after; the locked door message still cuts it (5012) and it fades in after the close; Tab
cuts it on the phone's first frame. A cutscene started by an action was not reached on these routes: it would
get the same fade (unknown screen), a story page would cut it.

## 2026-12-14: no interact prompt under the controls picture (F1)

The F1 picture dims the running game (INK 60 %) and the game keeps offering its action, so the centred prompt
showed faintly through it. Both are port UI built in the same input pass (`gameplay_ui`), and F1 is toggled in
`gameplay` before it, so no game signal and no draw-time check is needed: `controls::shown()` (asked to show, not
the fade) is passed with the in-level message as `hidden` to `interact::Fade::frame`, which drops the prompt at
once and fades it in afresh when the picture is closed. Leaving gameplay closes the picture (`controls::hide`), so
`menu()` is unaffected. Checked every frame at the ladder (`build/review-2026-12-12/after6/`, glow.py): F1 in the
pass of 5081, 5081 full prompt (glow 49.5), 5082 the picture's first frame and no prompt (9.7, the scene), none
to 5141; F1 again in the pass of 5141, fade in 5142-5152 (10.8 > 13.7 > 18.7 > 26.5 > 37.0 > 49.6) under the
picture fading out. The ladder's fade-out after E rechecked with the final exe. Other port overlays over gameplay:
the scheme notice (top-left, clear of the prompt) and nothing else (`Gfx.badges` is never set; the quit dialog
is title-only and already empties `ui_prompt`).

## 2026-12-14: E / A do nothing under the controls picture (F1)

Reported by the user: with the F1 picture up at the ladder, E climbed; leaving gameplay then closed the picture
(`controls::hide` on the mode change). The interact press went through `pressed("interact")` with no check of the
picture. Fix (input.rs `interact_press`): the press is still tracked every pass (so `State.was` knows it is held)
but counts only when `controls::shown()` is false; under the picture it logs "interact ignored (controls
picture)" and does nothing else (no tap, no `State.used`, no sound). Because the edge tracking keeps running, a
press held through F1's close does not act until it is let go and pressed again. The grab's Struggle (the same
button, urgent action) is ignored too: its prompt is hidden under the picture as well. Nothing else changed under
F1: move, aim (and its dud at an action icon), fire / slash, knife, phone, Esc / B (close the picture), focus loss.
Unit test `interact_ignored_under_the_controls_picture` (keys and pad, held through the close, fresh press).

Checked every frame at the ladder (`build/review-2026-12-12/after7/`, RED_INPUTLOG, glow.py), keyboard and Xbox pad
(RED_DEVICE=xbox, Pad:back / Pad:a): F1 at 5081, E / A at 5101 → "interact ignored", no action id change, Leon
stays, the picture stays to 5141; F1 at 5141 → prompt fades in 5142-5152; fresh E / A at 5201 → interact, prompt
fades out 5202-5212, climb, out of gameplay 5207 / 5209. E held 5121-5180 across the close at 5141: nothing (prompt
up, Leon at the ladder) until the fresh press at 5201. Not checked: a grab under F1 (no grab on this route).

## 2026-12-14: knife, mouse up / down, reload, recording, Take, the Items page, saves

The user's list from playing full screen with keyboard and mouse. New files: `player.rs` (knife, reload, Interact),
`phone.rs` (Items and the pages over it), `ctl.rs` (`--control=FILE`). Evidence: `build/review-2026-12-14/fixes/`.

- **Knife.** 0xe4550(P, 3) raises the knife and sets byte P+0x2ed, "slash once it is up" (firing sets the same byte).
  After the port's knife key it is cleared each step until the player fires.
- **Mouse up / down.** With the knife the pitch was not written at all (only with the gun up); it is now. The pitch also
  moves the picture less than the yaw (80 units: 33 points against 48), hence `PITCH_GAIN` 1.35. The game's auto-aim
  pulled the aim back: the mouse now sets P+0x128 = 3 (the player moved the aim), as the pad does.
- **Reload.** The shake sends event 0x8037 → 0xe363c(P). The port calls 0xe363c while walking or with the gun up.
- **Recording.** RE4's fix: full screen is a borderless window one pixel taller than the display, at startup and with
  Alt+Enter.
- **Take.** 0xc4df8 offers the object in reach each step (in its volume, about 650 units for an item, and within
  `MaxInteractAngle` 512 = 45 degrees of its centre, 0xc4f68). The port tapped the action icon's place, which is the aim
  button's: once the offer had ended (a step further, turned, or standing on the item) the tap raised the gun, while the
  prompt lingered 3 frames and then faded as used. Now 0xe53c4 is called for the object itself, for an item up to
  0.25 s after its offer, and within 450 units any facing offers it; the prompt fades as used only when it was done.
- **Items.** Handlers: Items 0xd8c28, actions 0xd8384, Examine 0xdad20, Yes / No 0xce9b8 (fields in `phone.rs`). Touches
  on an action row over one of the Items rows were lost (Cancel, Examine: 0 of 12), so rows are chosen by the game's own
  calls. A touch on the upper or lower slot selects it without scrolling: the box follows (panel scroll: panel+0x96).
- **Saves were lost at every launch.** The game writes the one of savedata1 / savedata2.i3d that doesn't exist, then
  `remove`s the other (0x8bbe8); it reads savedata1 first (0x8bcec). `remove` was a missing OS function, so savedata1
  stayed the empty first save, was read at every launch and then written over savedata2. `remove` added (fs.rs). A folder
  left with both files by an older build: the older savedata1 is renamed `savedata1.i3d.old` before the game starts
  (`put_old_save_aside`), so the latest save is read.

**The take screen's hand** (setup 0xcb0bc, slot 1, shown when the item's virtual +0x4c says so): "use it now". Only
health items have it: 0xa22b0 is true when the health is below its current maximum, or the item raises the maximum (+0x4c
of the item, above 0) and that isn't yet `MaxPossibleHealth` (default 100). It calls the item's +0x44 (0xa21ec).

**Achievements.** Manager *(0x238d64); unlock 0xf7d28(manager, name hash) → queue → 0xbcad4 adds the id to the save
manager's list (+0x32c) and saves. Nothing is drawn. The list screen 0xd41a4 is built by the front end (0x87834) but no
state of its dispatcher (0x871e8, 35 states) shows it. Texts: the string table at 0x237d94 (hashes +8, index +0xc).

| Id | Points | Name | Condition |
|---|---|---|---|
| 1 | 10 | Chapter 1 Mastered | Complete Chapter 1 without dying |
| 2 | 10 | Chapter 2 Mastered | Complete Chapter 2 without dying |
| 3 | 10 | Chapter 3 Mastered | Complete Chapter 3 without dying |
| 4 | 10 | Chapter 4 Mastered | Complete Chapter 4 without dying |
| 5 | 10 | Chapter 5 Mastered | Complete Chapter 5 without dying |
| 6 | 10 | Chapter 6 Mastered | Complete Chapter 6 without dying |
| 7 | 10 | Chapter 7 Mastered | Complete Chapter 7 without dying |
| 8 | 10 | Chapter 8 Mastered | Complete Chapter 8 without dying |
| 9 | 10 | Chapter 9 Mastered | Complete Chapter 9 without dying |
| 10 | 10 | Chapter 10 Mastered | Complete Chapter 10 without dying |
| 11 | 10 | Chapter 11 Mastered | Complete Chapter 11 without dying |
| 12 | 30 | Never felt better! | Max out Leon's health bar |
| 13 | 100 | Leon $. Kennedy | Collect more than $10,000 |
| 14 | 20 | Samurai's Edge | Max out the Handgun |
| 15 | 30 | Sights Set On You | Max out the Rifle |
| 16 | 50 | Make My Day, Punk | Max out the Magnum |
| 17 | 20 | This Is Gonna Hurt | Max out the TMP |
| 18 | 30 | Riot Act | Max out the Riot Gun |
| 19 | 10 | Close Encounters | Max out the Shotgun |
| 20 | 10 | Vigilante | Max out the Punisher |
| 21 | 30 | Economy Class | Survive the Easy difficulty |
| 22 | 50 | Business Class | Survive the Normal difficulty |
| 23 | 70 | First Class | Survive the Professional difficulty |
| 24 | 100 | Godspeed, Leon | Complete the game in under 45 minutes |
| 25 | 100 | The Executioner | Kill 100+ enemies |
| 26 | 30 | Owned 1st Tyrant | Defeat the first tyrant without dying |
| 27 | 40 | Owned 2nd Tyrant | Defeat the second tyrant without dying |
| 28 | 50 | Owned 3rd Tyrant | Defeat the third tyrant without dying |
| 29 | 10 | Aim for the head! | Perform 20 headshots |
| 30 | 30 | Expert Marksman | Perform 50 headshots |
| 31 | 10 | Killer Combo | Attain a 9 kill combo |
| 32 | 10 | 3 Stars Baggage | Gain a 3 Star ranking in Baggage Mercenary Mode |
| 33 | 10 | 3 Stars Duty Free | Gain a 3 Star ranking in Duty Free Mercenary Mode |
| 34 | 10 | 5 Stars Baggage | Gain a 5 Star ranking in Baggage Mercenary Mode |
| 35 | 10 | 5 Stars Duty Free | Gain a 5 Star ranking in Duty Free Mercenary Mode |
| 36 | 30 | Leon, Kleptomaniac | Collect all treasure items |

## 2026-12-14 / 15: take screen, radio, pointer, mouse turn after Continue, saves by content, a missed jump

The user's approved mocks (`build/review-2026-12-14/mocks`) and the tester's findings. Evidence:
`build/review-2026-12-14/screens/`.

- **Every other click was lost.** The game acts on a touch's press; when that closed a screen, gameplay was back by the
  mouse-up, input.rs dropped the release as "in gameplay", and finger 0 stayed down for the game: the next press was no
  new touch. Seen as "the first X click on the take screen never works". A mouse-up now always reaches `touch::mouse`.
- **Take screen** (`take.rs`). "ConfirmPickupFrame" T, handler 0xcb258(T, msg): kind 1 opens (set-up 0xcb0bc), 2 closes, 3
  every step. T+0xc4 = 1: "You got ..." (OK only). T+0xdc: the slots (0 OK, 1 use, 2 take, 3 leave, 4 none). 0xcb560(T,
  choice, msg) does a choice; the port calls it. In-game frames 0xded7c: 0 HUD, 1 action, 2 pickup, 3 message, 4 tutorial,
  5 rankings, 6 game over, 7 demo over, 8 chapter end, 9 / 10 fades, 11 case full, 12 memo, 13 subtitle. Case full ("You
  do not have enough room", tick at (435, 275)) comes after Take and goes back to play.
- **Mouse left / right did nothing after Continue.** `*(0x239c94)` is Leon's object after New Game only (address
  0x40862754 both times; after Continue the global led to 0x40862924). Both angles now come from the player:
  yaw `*(P+0x48)+0x14`, pitch `*(P+0x20)+0x554`. Re-measured on the picture: 40 / 80 / 120 units of yaw move it
  24 / 50 / 73 points, 54 / 108 / 162 of pitch 21 / 44 / 67, so `PITCH_GAIN` is 1.5.
- **The camera "inside Leon's head"** is the game's own: with his back to a wall the camera is pushed in, also with no aim
  at all. Aiming 2,400 frames with the mouse, the stick or nothing: it doesn't move.
- **Saves: which of two files.** Format (0x8b8a8): byte 1, 22 records of 825 bytes + the level name's length (11 + 10 + the
  current one; first byte = used, name at +13), settings, scores, unlocks, then an Adler-32 of all before it and a 0.
  `put_old_save_aside` keeps the whole one, then the one with a used record, then the newer (times under 10 s apart
  settle nothing: savedata2). The other is renamed `.old`, `.old2`, ..., never over an existing one.
- **Settings.** Opened from the phone, its rows are 40 high from y 68. In both, the game takes Invert Y-Axis and Mirror
  Controls only on the value (x from about 270): Enter / A did nothing there; now they, and a click on the name, press it.
- **Restore to Default on the title stopped the game** (halt 2 at 0x8745e; also Delete High Scores and Delete Save Data).
  The analyzer had cut the title's screen dispatcher (Thumb, 0x871e8) at 0x873d0, halfwords that look like an ARM push.
  Fixed in `red-analyze` (main.rs, `bogus`): once the passes find nothing new, a prologue-only start that Thumb code right before it
  jumps into is dropped. Two functions changed (0x871e8, 0xf2600), no other. Run `functions` and `recompile` again after
  updating. These questions have a table now (`screens::CONFIRM`, 0xa85a8), starting on No.
- **Hidden runs open no controller** unless `--controller=N` is given (the user's pad played the tester's runs).
- `reload` is logged only when the gun reloads (what 0xe363c checks: 0x78488, 0x7842a).
- **Controls picture, lines** (2026-12-15): Reload's line ended at Interact's glyph on every pad, as if both were one button.
  Reload now has its own line from the left face button, Aim and Knife one each, and on the Deck the knife's row is above
  the aim's, Reload's above Interact's. `crossings` skipped lines of one group and glyphs; `touching` checks those.

## 2026-12-15: the Items arrows, the Settings sliders, Use on a real pickup

From the tester's second round (`build/review-2026-12-14/tester2/`). Evidence: `build/review-2026-12-14/screens/`.

- **Items arrows.** The arrows at (66, 63) and (66, 204) are only pictures in the game. The list's rows scrolled out of
  sight still take touches over and under the three slots, so a click on the up arrow selected a hidden row (the fourth
  item in the middle: row 1, two above) without scrolling; the detail changed and the port's box was clamped to the slot
  above. The arrows now move the selection by the same step as Up / Down (0xa6c32 / 0xa6c64 with the scroll flag), again
  while held; no other click in those strips reaches the list. The game's own lower arrow stays drawn on the last item
  (0xd90ea compares with the list's 19 elements, not the rows filled in): not changed.
- **Sliders** (`sliders.rs`). Binding `B`, stepped by 0x10aaec: +8 the number's address (S+0x208 music, +0x20c sound, +0x210
  brightness, S = *(0x238d18)), +0xc / +0x10 its range, +0x18 the game's setter(new number): 0x8e2b0 sound, 0x8e474 music,
  0x8e370 brightness. The port calls the setter; the game moves the knob and saves on leaving, as after a drag.
- **Reaching a real herb in a test.** Poking a pickup to Leon isn't enough in another room (it isn't offered). Writing Leon's
  node position (*(P+0x1c) + 0x38, every frame) near (-682, 1600, -1000) in the first level starts the next room's
  cutscene; after Esc he stands in the room of a real Green Herb at (-682, 1600, -588).

## 2026-12-15: "You Are Dead" (layout B), F1 without the screens' rows

- **The frame.** "GameOverFrame" G, handler 0xb04a4(G, msg): message kind 1 opens, 2 closes, 3 every step; found by the
  functions that ran only there (`cov`) and the literals after it ("gameOver", "retry", "quit"). Its buttons' ids are 4
  "retry" and 5 "quit". Retry: 0x94bc8 (level restart; S+0x78 and S+0x98 are kept). Quit: 0x950a0(game, 0), the title. G+0xad:
  a choice is taken now (set each step, cleared by the first). G+0xac (0xefbf8, the trial version's states): both buttons
  do the same there (soft key text "Continue"); never seen set, not drawn differently.
- It serves every game over: story deaths and Mercenary deaths both run it (tested), "You Have Failed" by the text table
  (0x8015 sets the message; not seen). Demo over, chapter end and rankings are other frames (7, 8, 5).
- The port presses the game's own button by touch, once, when G+0xad is set (`dead.rs`, input.rs `dead_screen`).
  Held 10 frames: the game samples the touches every 3 to 4 frames, and a press of 3 was lost between two samples in some
  runs (seen as an effect 31 frames late, through the port's own retry). The other menus' `queue_press` still holds 3.
- **Dying quickly in a test:** from the herb's room (above) set health (S+0xa8) to 1 and wait: the zombie there hits after
  about 800 frames. Health 0 alone doesn't kill. Mercenary: byte S+0x319 = 1 on the title opens it under Extras.
- **F1**: `footer` is gone from gen_red.py; the regenerated table differs from the old one only by the removed lines.

## 2026-12-15: F1 drawings centred

- `MOVE` / `centred` in gen_red.py: one translate group per picture, after `panel` (the title stays). Margins count the labels,
  so if a label or button changes, work the amounts out again (middle of x 40-440, y 55-311). Keep `scale(1.0000)`: the table
  writer reads translate and scale together. The regenerated table differs only by those amounts; glyphs and icons are identical.

## 2026-12-15: Load Game, Mercenary and High Scores mapped (nothing built)

Pictures: `build/review-2026-12-14/menus2/`. Points are the game's 480 x 320.

- **The halt.** A press on either Load Game row calls 0xd8300 (vtable slot +0xc), never translated. The new analyzer rule: a
  word between two pointers to known starts (both Thumb, or one Thumb and one ARM) is a vtable slot, so a function (text
  excluded: Lua's name tables). Applied 2026-12-15 (`menus2/analyzer-fix-applied.patch`; the first version took only Thumb
  neighbours and missed 0xdafc8, the examine-inventory dialogue's slot). It adds 0x90258, 0xb9c9c, 0xc349c, 0xc3648, 0xc39b8,
  0xd8300, 0xdafc8 and shortens 0x90254, 0xb9c38, 0xc3310, 0xc3534, 0xc398c, 0xd81cc, 0xdad20, the functions they were inside;
  the C of every function that existed before is the same.
- **Frontend screens** are objects O whose handler gets (O, msg): message kind 1 open, 2 close, 3 step, 4 input. vtable +0xc select
  (O, index, element, msg), +0x10 back. O+0xc row elements, O+0x10 count, O+0x1c selected row (-1). Element: byte +0x96
  enabled, word +0xc & 0x0808 shown, +0x24 / +0x26 x centre / y top, +0x38 / +0x3a size, +0x3c parent (0xf20f0 gives the rect).
- **States** (0x871e8): 0 title, 1 Load Game type 0xd81cc, 2 chapters / 3 auto-saves 0xd4558, 4 Extras, 6 stage 0xce8b0, 7 weapon
  set 0xd486c, 9 High Scores 0xbcfb8, 0x13 Mercenary scores 0xd5f78, 0x14 Story scores 0xcaf34, 0x15 a Story score 0xd4a38.
- **Save lists**: 11 elements, unused ones hidden and disabled. The rows' parent +0x96 is the scroll, 0 to 40 x (rows - 5). The two
  lists share the handler: class vtable 0x12a400 chapters, 0x12c594 auto-saves. A pick loads at once, nothing asked. Letting go of
  a drag on a row picks it. A row partly scrolled out takes presses outside the list.
- **Loading** an auto-save or a chapter left the records in memory as they were (checked to just after gameplay started).
- **Weapon set in Spanish** uses a container with rows 66 high (tops 106, 172, 238) instead of 40: read the rects, no fixed table.
- **Results** = in-game frame 5, handler 0xb0b50(R, msg), not a frontend screen. Buttons as on "You Are Dead": 4 retry, 5 quit. They
  come after `MercFinishKeyDelayMS` (default 2000 ms; 121 frames measured), when the step calls 0xdc502; a press before is lost.
- **Delete Save Data** goes straight to its Yes / No and empties both lists (0xda9d8); no per-save list was reachable.
- **3-frame presses**: 0 of 36 missed on High Scores <-> Mercenary scores, the same as 10 frames (0 of 36).
- Test: poke S+0x319 = 1 on the title BEFORE opening Extras (the setup only greys). A made-up save record needs the level name (+4),
  +8 and +0x24 of a real one, or loading hangs.

## 2026-12-15: Load Game, Mercenary and High Scores menus built

Pictures: `build/review-2026-12-14/menus2/mock_vs_game.png`, `after/`.

- **`menus.rs`** hooks the eight handlers and reads each step which rows are enabled (+0x96) and shown (+0xc & 0x0808) and where they
  are; `screens.rs` only names the screens. A pick is done as the game's touch code does it (0xa674c, virtual +0xc, 0xfb9ac).
- **A row's rect does not contain its parent's scroll**: on a save list subtract the s16 at panel +0x96 (the box sat 40 points a row
  too low without it).
- **Scrolling:** 0xa1684(panel, &{s16 x, s16 y}) moves rows and scroll bar. Writing +0x96 alone leaves the bar.
- **Save lists take no touches**: presses in the list are the port's (`input.rs` `list_mouse`): over 6 points is a drag and scrolls,
  less is a click. Beside the list only the round X's place reaches the game.
- **At draw time** (`menus::box_now`) the box is dropped when the open menu isn't the one `input.rs` built the frame for, and a save
  list's box follows the row. Every frame of each opening was measured: no wrong box.
- **`results.rs`**: ready when 0xdca78(0) gives 0. The game's buttons stand in the dead screen's places, so `dead::press` picks them.
  F1 only opens in play; it closes by itself when Results appears.
- **Scripted input** `Drag:x,y0,y1` (down at F1, moved, up at F2) is new, beside `Click` and `Hover`.
- Test: English weapon rows are at 163, 205, 245 (Spanish 139, 205, 271).

## 2026-12-16: the mouse-only screens mapped (nothing built)

Screen by screen in `docs/design/mouse-only-screens-2026-12-16.md`. For the engine:

- **Game state manager** `*(0x238d4c)`: states are objects at `*(+8)[n]`; 0xaf8d0(manager, n) switches: 3 loading, 5 play, 7 radio,
  8 merchant, 9 security keypad. The port takes 8 and 9 for the radio screen (0x9a76c runs there), so Esc and Enter press its
  two buttons.
- **Inventory** I = `*(0x238cf4)`: lists at +8 (player) and +0x18 (merchant), 74 pairs {item, state}. Item +4 name hash, +0x14 type
  (4 weapon, 8 grenade, 0x10 ammo, 0x20 healing, 0x40 memo, 0x400 map, 0x800 case); state +0 amount, +4 owned, +5.. upgrade
  levels. Money S+0xd4, case size S+0xd8.
- **In-game frames** are opened by events (vtable, +4 type, +0x10 value) sent with 0xe71ec: 0x8016 demo over, 0x8028 chapter end,
  0x8033 memo.
- **Any level in a test**: 0x9e3a0(object) opens the chapter end; object +0x10 chapter, +0x14 level name, +0x34 hash (djb2, lower
  case) of the spawn name. The tick then loads it ("infirmary" / "leonspawn"). A wrong spawn name stops the game (0xc5658).
- **Frontend**: to change its screen from outside, write the pending state (root +0x28) on the game thread during a step.

## 2026-12-16: the mouse-only screens built

Pictures and mock comparison: `build/review-2026-12-14/mouse-only/after/index.md`.

- **`round.rs`** draws and answers for every screen with the game's round buttons: each module gives a `View` (buttons, rail, box,
  rows), read from the game at draw time, so the first frame is right. The input pass only asks (`round::ask`); the game thread does
  it at the page's next step, and only for the opening it was asked on.
- **`shop.rs`**: seven page handlers (menu 0xd1644, Buy 0xceb10, Sell 0xd17ec, Tune-up 0xd60e4, weapon 0xda00c, question 0xda72a,
  message 0xda79c). $ / hand = 0xd8e74, upgrade = 0xda27c, a question's choice = virtual +0xc(page, row, choice, msg), its back =
  +0x10. The lists hold rows that don't exist past the filled count (list +0x34): the game's lower arrow selects them, ours never.
- **A list's scroll** is the s16 at panel +0x96 on item lists only; on the weapon page that field is something else.
- **`keypad.rs`**: 0xd2180(K, character) types and checks, 0xd2518 clears, leave = state 5. K+0x40 = complete: everything is ignored
  until the screen closes by itself (about 100 frames).
- **Memo text** is centred on y 160 (four lines: 115 to 205). Memo 35 is unused: "NOT USED" in English, empty in the others.
- **`notes.rs`**: memo (pages: 0xbfd10 / 0xbfd28) and chapter end (ready: byte R+0xc0 = 1 and `*(*(R+0x94)+0x9c)` = 0; a press
  before is lost).
- **Credits and the notices** are pages of `menus.rs`; the bar's entry presses the game's (hidden) X.
- **Select stage** keeps the stage at owner (page+4) +0xa30; the box starts there when Back comes from the weapon sets.
- **Held buttons**: what is down when one of these pages opens or closes counts only after it is let go; a right click that leaves
  the merchant doesn't raise the gun.
- **Merchant and keypad ran as "radio"** because the radio's function 0x9a76c runs on them too: `gamestate.rs` asks `round::screen` first.
- Test without a merchant nearby: state object = `*(*(*(0x238d4c)+8) + 4n)` (8 merchant, 9 keypad) written to app `*(0x234b34)` +0x24.
- Test: hidden runs go at about half pace here, so a scripted click of 8 frames can pass the 0.22 s repeat delay: use 3.

## 2026-12-16: phone Log, Key Items, notes, Map; message window's OK

Facts per page: `docs/design/phone-log-2026-12-16.md`; pictures: `build/review-2026-12-14/phone-log/after/index.md`.

- **Every phone page has a handler that runs each step** (0xa8a50 picks it by the page number), so the 2026-12-05 line "no function runs every
  step of one page only" was wrong. `phone.rs` `PAGES` hooks them; message kind 1 opens, 2 closes, 3 is a step. A page that closes loses
  against the one that opens in the same frame.
- **The box of the three lists** is placed as the frame is presented (`phone::box_now`), from the list's scroll (panel +0x96) and selected
  row, so it stays on the row while it slides or is dragged, cut at the list's window (y 69 to 189). The row's fill is y 114 to 154 in the
  middle slot; the Items box was 5 points too high.
- **Log and Key Items open with no row selected**: the port selects the first at the first step.
- **More than 19 Log entries stopped the game** (0xd3b38 fills 19 row elements without checking; the Log can have 38). `phone::fill`
  runs in its place: entries outside a window of 19 get count 0 only while the game's own fill runs. `slide` moves the window, with
  scroll and selection, when the selection reaches an end. Nothing is written to what the save keeps. The scroll bar shows the 19 at hand.
- **A hook can replace a function**: `rc_trace` returning 1 skips it (r0 = result); calling it inside with `guest_call` needs a flag.
- **`pda.rs`**: the Map's pan 0xe0b20(map, &(dx, dy)) by time (220 points / s), floors 0xe0658 / 0xe066a then 0xcef5c(page); a note's
  pages 0xbfd10 / 0xbfd28. The game's + / - are left out by `hud.rs` (a triangle's centre is up to 10 points off the button's).
- **Held input**: `State::all_stale` covers keys, buttons and both triggers; the left stick when the phone or its Map opens or closes.
- **Message window** (`notes.rs`): in-game frame 3, handler 0xa95dc shared with other frames (message +0x10 = the frame's number). The tick
  = 0xa97bc(F, event with +0x10 = 4, msg), which sends Event_MessageComplete to the level's script. Opened by Lua `DisplayAction`; the first
  level uses it at the crank door. The full case after Take is another frame (11) and had keys already.
- **Reading a level's script constants in a dump**: Lua strings are interned; pointers to the name's string (header 16 bytes before the
  text) lead to the function's constant table, its neighbours are the texts and triggers.
- Entities by name: `4CEnt` objects hold the djb2 hash of their name at +4 and their node at +0x1c (position +0x38). Tests put the player
  beside one by writing the player's node.
- **`main.dz` can be read**: "DTRZ", 48 files, each one LZMA chunk (flag 0x200, 13-byte `alone` header with the size, no end mark). The levels'
  scripts are Lua 5.1 bytecode in `*_story.group.bin`: search them to see whether a feature is used at all. `DisplayTutorial` is in none;
  `DisplayAction` (the message window) is in seven levels.
- **"Touch the screen to resume the game"** needs `applicationWillResignActive:` or an audio interruption; the port sends neither.
- **Two-line Log titles** are cut by the game in their row: one of 38 in English (item 53), one in Italian, none in the others.
- The menu font's "-" is a short hyphen; `actions::keycap` draws the minus.

## 2026-12-16: one press does one thing (E on Equip also turned the page)

- E on Equip, Use, Discard's Yes or Cancel led back to Items and, in the same frame, turned to the Log. Presses are remembered by what they do
  (`pressed(s, "confirm")`, `"page on"`): "page on" had never been seen down on the action list, so the E still held looked new on Items.
- `State::presses_done` (`input.rs`), at every change of a menu's screen: keys and buttons already down before this pass do nothing until let
  go, whatever they mean on the new screen (E, Q, Enter, Space, Esc, Tab, A, B, LB, RB, Y, Start; title and save lists too). Directions go
  on repeating. What goes down in the very pass the screen changes counts for the new one.
- Tab / Y over an action list still closes the whole phone: that is `s.closing`, not the held key.

## 2026-12-17: quick turn, frame times, GL state kept in the layer

- **Quick turn** (`quickturn.rs`, `input.rs`, `player.rs`): the game's own gesture (slide the pad down 35 of 45 points and lift) sends
  0xbfe08(0, 12); walking turns with 0xe5ddc. The port asks for it itself on S / Down / D-pad down twice within 300 ms (press to
  press) or a left-stick flick back (out to 0.639 within 25 degrees of straight back, back in the dead zone within 200 ms); walking
  only, not aiming or knife out. The pad's finger now lifts at its centre: lifting it where it was turned Leon by accident (stick
  spring-back after walking back, W straight to S). Details: `docs/design/playtest-2026-12-16.md` section B.
- **`frametime.rs`**: end-of-run frame times (average, 1% / 0.1% lows, frames over 25 ms, the 10 worst with textures / KB read /
  present time); `RED_FRAMETIMES=FILE` writes every frame.
- **glGet stalls**: on NVIDIA each glGet waits for the driver thread (0.2-0.5 ms). The GLES1-on-GL2 layer asked for bindings, active
  units and fog around every draw: 9-12 ms a frame. `gles/gles1_on_gl2.rs` now keeps them as they are set. `RED_GLCHECK=1` checks every
  kept value against the driver (and prints a count at the end); `RED_GLNOCACHE=1` asks the driver as before. Direct `gl21::Get*`
  calls left in `gfx.rs` / `textures.rs` run once a frame or at loads only. Keep it so: never add a glGet in a per-draw path.
- `uikit.rs`: the Info.plist orientation is read once (it was unzipped and parsed on every call, many a frame).
- Tried and dropped: sleeping the game thread through its 16 ms frame wait (0x89d2a): no CPU or frame-time gain.

## 2026-12-17: timed circles get keys (mock B)

- `qte.rs`: the cutscene manager's circle (M = *(0x238d48), K = M+0x60, direction K+0x10) gets a plate with its key on the circle's ring,
  towards the middle: W A S D / arrows, the D-pad, the left stick (clear direction only). One press per circle, sent at the manager's
  step 0xa7934 as 0x8af88(*(0x235abc), code); a wrong one too. Held from before the circle: counts after being let go.
- Drawn at present from the state read at the previous present: the game draws the circle the frame after its step sets K.
- A scene with circles (a CKeyInteract, class table 0x1217a8, in M+0x24's event list, while M+0x74 is set) has no Next / Skip rail,
  and Enter / Esc / right click do nothing (`input.rs` `qte_scene`).
- The same K object comes back when a scene replays: per-circle state resets when a circle appears.
- Details and checks: `docs/design/playtest-2026-12-16.md` section A; pictures `build/review-2026-12-14/qte/after/`.

## 2026-12-17: turn around and quick steps, RE4's way (mock "dodge", approved)

- Keys (`input.rs` `dodge_key` / `dodge`, `player.rs` `quick_step`): walking, Shift + S or the D-pad's down turns around with one
  press (action 12, as the quick turn); with the weapon up, Shift + W / S / A / D or the D-pad's up / down / left / right steps
  (the game's own slide while aiming, `0xbfe08(0, 11..14)` from the step hook, handler 0xe46dc). One step per press: Shift going
  down with a direction held, or a direction going down with Shift held; keys held from another screen don't count. With Shift
  held W A S D don't move or turn the aim (the arrows still do), as in RE4. S S and the stick's flick still turn; the D-pad's
  double tap is gone (each press turns now). Only in gameplay: menus, phone, map, keypad and circles never see it.
- Checked hidden against Leon's facing (yaw at `*(P+0x48)+0x14`, forward (-sin, cos)) and on screen: 11 forward (~700 units),
  12 back (~580), 13 left (~385), 14 right (~235: the game's right step is shorter, both in a direct call and by key).
- The game's own limits, found and left alone: during a step the weapon-up byte (+0x124) reads 0 for ~40 frames, so a second
  press in that time does nothing (no queue); with the knife out the step is sent but the game doesn't move (no slash either);
  an empty clip steps normally.
- Two presses: each sends one action (D-pad down left the old double-tap rule; Shift + S skips it), checked with 6 / 10 / 15
  frames between: 2 sends, never 3. The game takes the second turn mid-turn and ends about one half turn round.
- F1: `tools/controls-art/gen_red.py` with the mock's diff and `move.json` (pictures re-centred; its SVGs are byte-identical to
  the mock's), `controls_art.rs` regenerated. Rows "Turn around", "Aiming - Dodge", "Aiming - Step fwd / back"; the old
  "Quick turn" row is gone. Sheet: `build/review-2026-12-14/qte/after-dodge/`.

## 2026-12-18: E instead of Enter, the phone icon gone, the title credit (mock `mocks-e-key`, approved)

- **E / Enter**: `actions::Confirm` says which key a screen shows, and `input.rs` `confirm_keys` takes the keys from the same value,
  so what is shown is what works. Enter where Q / E turn pages: the phone's paged screens, the save lists (the merchant's
  lists too until 2026-12-21, see below); E everywhere else. New: E also answers "Quit game?", the chapter end, the unlock
  notices, the keypad, the merchant's menu, questions and upgrades. One press, one screen: held presses go stale when a screen
  changes (`presses_done`, `round::serial`); checked by holding E through every one of these.
- **Phone icon**: `hud.rs` `phone_icon` hides cell (7,3) near the top left in every mode (the HUD is also drawn a frame or two
  outside what counts as gameplay). The phone's page arrows in that corner are (1,3) / (4,3) and stay. The touch at (30, 30) is
  as before. The "?" gives way to the scheme notice's icon (`notice::icon_shown`), and gfx.rs drops the "?" and its key at present
  when a screen the port knows ran that frame: the input pass lags the draw, and the "?" showed over the phone's arrow for 4 frames.
- **Title credit** (`credit.rs`): the game writes its two lines in one draw with its small font (256x32, `b40274ca1995eda3`), in units
  of one picture width / height round the middle, texture 4096 = 1, clipped by glScissor to their own box. The port draws its line
  right before that draw with the same matrices, blending and the draw's first vertex colour, scissor off, from the loaded texture;
  the "4", which the sheet lacks, is a little picture of the port's enlarged the same way. Recognised by place (top 297, bottom 319).
- Pictures and checks: `build/review-2026-12-14/e-key/after/`.

## 2026-12-18: first release, 0.1.0

- Crates 0.3.2 (RE:VS's) -> 0.1.0. README, `tools/release/notes/`, the bug form and the launcher file follow RE4's.
- **First start of the zip stopped for minutes:** `esrgan::later` started one Real-ESRGAN per image, about 30 at once
  at 1 GB of graphics memory each. Now one worker takes them in turn, below normal priority. Two hidden starts of a
  fresh zip: 58 fps on average while it works; 15 images done after 45 s, 7 more in the second start.
- Not seen before because developer builds have no `realesrgan/` next to the exe.
- Release: push a tag `v<version>`; `.github/workflows/release.yml` builds the Windows zip and publishes it with the notes.

## 2026-12-18: macOS (Apple Silicon) and Linux / Steam Deck

Both build from the same tree with `tools/build-unix.sh`. SDL stays 2.26 (touchHLE's fork). What was missing, most of it
found before in RE4 (its DEVELOPMENT.md, 2026-12-12 to 12-16):

- **Guest threads (`threads.rs`)** only existed on Windows (its fibers), so the game's own thread never started. Elsewhere a
  fiber is now a few lines of assembly: the registers a called function must keep (x86-64 System V, arm64) and a 64 MiB stack
  from `mmap` with a guard page of the system's page size (16 KiB on Apple Silicon). Test: `fibers_take_turns`.
- **Labels (`systext.rs`)**: Liberation Sans Bold, built into the program (`vendor/LiberationSans`, SIL OFL 1.1: its LICENSE must
  ship), drawn with `ttf-parser` + `ab_glyph_rasterizer`. It has Arial's widths, so every label keeps its place; whole-pixel
  advances and no kerning as GDI; the edges raised (`INK`) to GDI's weight. Windows still uses GDI and Arial.
- **macOS**: the swap binds framebuffer 0 (`Gfx::swap`; else the window stays black while read-backs are fine); full screen is the
  system's own (`toggle_fullscreen`; SDL 3 also notices the green button); `modal.rs` keeps
  the game going while AppKit runs a loop of its own (the green button's menu, a resize), and a quit in that time ends the program
  there (it waited until the menu closed). The default render scale counts real
  pixels (Retina: 6 on a 2880 x 1800 screen).
- **Linux**: SDL's full screen (KDE draws its panel over a borderless window).
- **Steam Deck**: `on_deck` (Steam's virtual controller 28de:11ff shows as a Deck there); `steam_kbm.rs` drops the keys and clicks
  Steam's desktop layout makes from the same press; `trackpad.rs`: the right trackpad aims while L2 is held or the knife is out, 60
  degrees for the whole pad. (Until 2026-12-19 the port used SteamOS's own SDL on a Deck, as
  the built-in SDL 2 had no driver for its controls; SDL 3 has one.)
- The log's first lines name the SDL in use ("SDL 3.4.22 (wayland)"). `RED_KBM_TRACE=1`: keys, clicks, touches with their source.
  `--key=F1-F2:Swipe:dx,dy`: a finger on the right trackpad, every frame, in parts of the pad.

**Checked** (hidden, muted, new saves; 22 pictures, at 960 x 640 and at full screen size, Xbox and Deck controls, Windows beside the
other two): title, quit question, options, settings, difficulty, story, play, F1 (keys, Xbox, Deck), aim, phone pages, mouse
clicks. Same layout and look; about 60 frames a second on both. On the Deck its own controller opens with two trackpads.

**Left out**: trackpad swipes as fine scrolling (only whole notches are used), a crash report and code samples for `--watchdog` (Windows only; it still stops a stuck run).

On the Mac also once in a visible window: never black, in the window and in full screen (2880 x 1800); the green button both ways;
frames go on under its menu. Option+Return and a quit during a held event pump: hidden window only. SDL 2 on macOS reads Option from
its own flags-changed event, so a test must send that too, not only Return with the Option flag.

**Not checked:** going into full screen with Option+Return and out with the green button, or the reverse (each alone works in a visible window), the Deck's controls and trackpad by hand,
Gaming Mode. The Deck's F1 picture names the right trackpad since 2026-12-18 (mock `build/review-2026-12-14/mocks-deck-trackpad`).

## 2026-12-18: the intro movie

`intro.mp4` (480 x 270, 30 pictures a second, 17 s) is the game's only movie. It plays when a new game starts, after the
difficulty is picked and before the story pages.

- **Decoder (`mpeg4.rs`)**: the video is MPEG-4 Part 2 (not H.264), and uses only its simple tools, so the port has
  its own small decoder and MP4 reader: no codec of the system, the same on Windows, macOS and Linux. Checked
  against FFmpeg (`-idct simple`) over all 510 pictures: the worst plane is 55.3 dB, no value more than 3 off; about
  1.4 ms a picture on the PC. The test is `like_ffmpeg` (ignored: it needs the game's file and FFmpeg's output).
- **Sound**: AAC, by symphonia (features `aac`, `isomp4`); within 1 of FFmpeg's samples.
- **Playing (`movie.rs`, `uikit.rs`)**: the run loop shows each picture when it is due, over the whole window with the
  movie's own shape. The game's frames are neither shown nor counted meanwhile. The end or a skip posts
  `MPMoviePlayerPlaybackDidFinishNotification`.
- **Skipping**: E, Enter, Space, Esc, Backspace, any controller button or a left click. The press doesn't reach the
  game, but releases do.
- **The file's name** comes through `-[NSURL initFileURLWithPath:]`, which the port didn't have (nothing read it while
  movies were skipped).
- The movie's pictures count as presented frames: `--no-movies` keeps scripted frame numbers as they were.

## 2026-12-19: SDL 3, and wired Xbox controllers on macOS

Xbox One / Series controllers speak GIP over USB, not HID. macOS has no driver for that, so neither GameController nor
SDL 2 sees them with a cable (Bluetooth ones work). SDL 3 has its own driver, which needs libusb. Taken from the RE4 port.

- **SDL 3.4.22** (`sdl3` crate, built from source, linked in) replaces SDL 2 on every system. `window.rs` keeps its own
  `Button` (by printed letter), `Axis` and `AudioOut`, so the rest of the port doesn't see SDL's types.
- **macOS**: `tools/build-libusb-mac.sh` builds libusb 1.0.30 from its official source (checked by SHA-256) into
  `build/libusb-mac`; `libusb-1.0.dylib` goes beside `red-run` (rpath `@executable_path`, `build.rs`).
  `tools/sdl3-src-mac.sh` patches a copy of SDL's source (`tools/sdl3-patches`: ask the controller for its identity
  first, else the sticks of some PowerA ones freeze). `build-unix.sh` and `package-unix.sh` do all of it, put
  `Cargo.lock` back, and rebuild SDL if it was configured before libusb was there.
- **Linux**: the system's libusb is used when installed. **Windows**: not needed, not included.
- **Steam Deck**: SDL 3 reads its controls and both trackpads itself; SteamOS's SDL is no longer used.
- **Tests without a controller**: `RED_PLUG_PAD=xbox` / `ps5` / `switch` / `deck` plugs a virtual one into SDL two seconds
  after the start; `--key=F1-F2:VPad:N` / `VAxis:N=v` (or the control file) press its buttons (0 south, 1 east, 2 west, 3 north, ...).
  `RED_PAD_TRACE=1` prints what a real one sends (2: raw joystick events too).

**Checked** (hidden, muted): the full scripted run on Windows, an M1 MacBook Air and the Deck (22 pictures each, alike);
the movie; every button of the virtual controllers (four kinds on Windows; Xbox and PS5 on the Mac; Xbox and Deck on the
Deck); the Deck's own controller opens with two trackpads; on the Mac libusb loads from beside the game; a package was made
on the Mac and on the Deck. **Not checked:** a real controller with a cable on the Mac, sound by ear, the green button in a visible window
with SDL 3.

## 2026-12-19: achievements for RecompLauncher

The game's own 36 (table under "Achievements" above) go to RecompLauncher's "Recomp Achievements".

- **`achievements.rs`**: hooks the manager's step (0xbcb8c) and compares the game's list (S+0x32c ids, S+0x330 count) with the
  last look. What is there at the first look is sent as `earlier`, later ones as new. The list is one for the whole game,
  not per slot. 0x8b7f6(S, n), a slot loaded by Continue or Load Game, sends `save_loaded`.
- **All 36 have code that unlocks them.** Names are hashed (djb2, lower case): `Ch%d_Complete`, `Health_Maxed`, `Money`, ...; the
  tyrants are `Boss_Battle1`..`3`, from the level scripts (`SetAchieved` in infirmary, planecargo and warehouse `_story`).
- **`launcher.rs`**: RE4's own client of the launcher's channel (`RL_SESSION`: a named pipe or a socket, one JSON object
  per line), on a thread of its own. Without `RL_SESSION` it does nothing. `--key`, `--tap`, `--hold` and `--control` runs say `casual`.
- **The list** for the website's List Builder is `tools/release/achievements-list.json` (460 points on the launcher's scale of 5, 10,
  25, 50; a test keeps it equal to the code). The event names are for good. `rust-recomp-red` is our guess at the
  game's id there: check it (`GAME` in `launcher.rs` and the list) once the game is listed.
- **Tests**: `RL_ACH_TEST=<list file>` without the launcher prints every message; `unlock N` in a control file makes the
  game unlock one by its own call.

**Checked** on Windows, macOS and the Deck with a stand-in for the launcher written from its public description: new unlocks sent once,
kept over a lost connection, sent as `earlier` on the next start; Continue; no launcher at all. **Not checked:** the real
launcher, and earning them by playing (the tests call the game's unlock without its condition).

**2026-12-21: two notices at once** (the user, playing 1.2.2 in the real launcher: the game's popup showed too). The launcher says
`quiet` after `hello` whenever it shows the notices itself, and its rules want the game's own hidden (SPEC.md, "launcher to recomp"). `launcher.rs`
dropped that line, written before the popup existed. Now `launcher::quiet()` is true while the connection it came on lasts, and
`achievements_ui.rs` neither shows nor keeps a popup then; after a lost connection the popup shows again until the next `quiet`. The
same as RE4's. The page in Extras and the events sent are as before.
**Checked** in hidden runs with a stand-in launcher: `quiet` = no popup, the event sent once; connection cut = the popup shows; `quiet` again =
none; no launcher = the popup as before. Not checked: the real launcher.

## 2026-12-19: achievements in the game

Popup, a row in Extras and the page of 36 (mock approved: `build/review-2026-12-14/mocks-achievements`).
`achievements_ui.rs`; its letters `gamefont.rs`.

- **Extras** is the game's handler 0xa08c8(O, msg): O+0xc its rows, +0x10 how many (3). The message's kind is what its
  method +0x18 returns: 1 open, 2 close, 3 step. A row's y is the half word at +0x26 (81, 121, 161; 40 high), its parent
  +0x3c (children +0x60, count +0x64: the heading and the rows). It is drawn, band and line too, while the bits 0x0808 of
  +0xc are set. "About" goes 40 down for the port's row; under the page all four are hidden. The frame that opens Extras
  is drawn before its first step, so the rows are also set at the hooks that run after the open message.
- **Menu font**: texture `ec472009965e3383` (128 x 256, lines of 24, a texel is a point). Not copied: drawn from the
  game's own texture while it is uploaded.
- **Popup**: 4 s, one after another, four or more waiting in one. Its place is also the interact prompt's and near the
  in-level message's: it gives way to them, F1, the phone and any other screen, and shows again in full if it was up for
  less than 2.5 s. Also on the chapter's results.
- **The game's wait**: after an unlock the game gives a server that isn't there 5 s (timer set by 0x95b50) and sleeps
  10 ms in every step of them (0xbcb54): 38 fps instead of 60 after each achievement. The sleep is skipped
  (`achievements::WAITING`), the 5 s stay, so the popup comes about 5 s after the deed.

**Checked** on Windows, hidden: keys, mouse, wheel, scroll bar, pad buttons; Italian; the popup with a message, the ladder's
prompt, F1, the phone and the chapter's end; 60 fps before, during and after it. On the Mac (M1) the same
keys, mouse and pad buttons, the popup with F1 and the phone, the stand-in launcher, and no slowdown. On the Deck
the build, the unit tests and the stand-in launcher. The popup and
the page on the Deck too. **Not checked:** earning one by playing a whole chapter.

## 2026-12-19: Mercenary mode played

- **The run** R = `*(0x238d80)`: +0x58 score, +0x5c kills, +0x7c best combo, +0x68 the clock in ms (120000 at the start; a poke ends a
  run at once), +0x50 / +0x54 the tables of what each star needs (list at +0x10, count +0x14).
- **Rank** 0xf76fc(R): stars 1 to 5 need a score of 0, 1000, 3000, 8000, 15000 **and** a best combo of 0, 2, 4, 5, 10, the same in both
  stages. 0xb8a08 ends the run and unlocks `Baggage_3_Star` / `DutyFree_3_Star` at exactly 3 stars, `..._5_Star` at 5: a
  5 star run doesn't give the 3 star one (the game's own rule).
- **Results took a press too early**: `results.rs` kept one made in the 2 s before its buttons come, so Space, E or A still pressed
  from the fight started a new run before the results could be read. Lost now, as in the game.

## 2026-12-19: the mouse's Invert and speed, a row in Settings

Layout A of the mock (`build/review-2026-12-14/mocks-mouse-aim`). `mouse_speed.rs`; the aim itself in `aim.rs`.

- **Page**: 0xd1b28(O, msg) for the title (vtable 0x1270c0) and the phone (0x12e10c). O+0x34 is the first slider's binding,
  +4 of it its row, whose parent (+0x3c) has the six rows. An element's y is the half word +0x26, its height +0x3a. Rows
  were 37 high at the title and 40 in the phone; now 32 and 34, with the port's between Brightness and Invert Y-Axis.
- **Invert Y-Axis** is the byte S+0x214 (Mirror Controls +0x215), S = `*(0x238d18)`. The game turns keys and stick itself; the
  port turns the mouse and the Deck's trackpad.
- **Mouse Speed**: 0 to 10, a fifth faster each, 5 = as before (0.40 to 2.49 times). Kept in `port-settings.txt` in the home
  folder, not in the game's save. **Restore to Default** (0x8e85c with r0 = 1, from both pages) puts it at 5.
- The knobs are the game's textures `ddaa440a70724b20` (title) and `27481eccfbb75fb5` (phone), drawn from its own upload.

**Checked** hidden, scripted, on Windows, the Mac and the Deck: both pages by keys, pad buttons and clicks; the aim's angles at
0, 5 and 8 and with Invert, which way the stick goes too; Restore; a restart. On Windows also a drag and the five
languages (the new row stays in English, as Achievements does). **Not checked:** the Deck's trackpad by hand (it shares the mouse's code).

## 2026-12-19: every chapter, cutscene and Tyrant fight checked

- **Load any level** (tests only, a build whose control file can `call`): M = 0x104cf0(0x100), zeroed; +0x10 = 1, +0x14 the
  level's name, +0x34 the spawn's name hash (djb2, lower case). 0x9e3a0(M) opens the chapter end and its Continue loads the level. Set the mission
  (S+0x74) and step (S+0x75) bytes before Continue, S = `*(0x238d18)`. A spawn name the level doesn't have stops the game.
- **Cutscenes**: manager MG = `*(0x238d48)`; 0xa77cc(MG, hash, 0) plays one, 0xa7934(MG) steps it; +0x74 the playing scene's hash (0 once
  ended), +0x60 the timed circle on screen (its +0x10: 5 up, 6 down, 7 left, 8 right), +0x78 failed, +0x7c wrong.
- **Bug fixed: scenes with Leon alone weren't known as scenes.** The "story" signal was 0xf72ec, the test of one character
  against another, so it never ran with a single character. There was no Next / Skip bar, and the timed circles' keys did nothing, so Leon died:
  chapter 2 (the engine), 5 (the explosion) and 10 (the lift). Now the manager's step, and only in a level
  (`take::in_level`), because the logos before the title have a scene behind them.
- **Characters and items by name**: the name table holds pairs (hash, object), and the object's +4 is the same hash. Position = `*(object+0x1c)` + 0x38,
  health = `*(object+0x58)` + 0x14 (Tyrants: 132, 297, 264). Leon's direction = `*(P+0x48)` + 0x14 (4096 a turn, 0 is +z, 1024 is -x).
- **Actions the prompt draws without a name**: `ID_Ingame_Enter`, `ID_Ingame_Exit` (the planes' doors),
  `ID_Ingame_Check` (switches, 0x2b70907f) and `ID_Ingame_Talk` (named since, next section). Doors whose data says `ID_Ingame_Use` offer Open.
- **The countdown** (chapters 8 and 9: vipplane, planecargo, planeexit) is drawn at the same place as the port's action prompt, which covers its middle (moved since, next section).
- Aiming on top of an item is refused: the game's Take comes first.

**Checked** hidden, scripted. On Windows, the Mac and the Deck 49 checkpoints of the 11 chapters load and play, up to the
ending and the credits. On Windows also all the story's cutscenes by name, and the three Tyrants shot
down to their last scene and achievement (their health lowered near the end), then the last switch and chapter 11's results. The
first Tyrant also on the Mac and the Deck, the second on the Mac, the third on the Deck. On the Deck the second fight's countdown ran out
(no bullets left): "You Are Dead", as it should. 60 fps in the levels and the fights.
**Not checked:** playing from one end to the other by hand; `Talk` with the merchant on screen.

## 2026-12-19: the countdown under the health bar, four more action names

Layout A of the mock (`build/review-2026-12-14/mocks-timer-names`). `countdown.rs`; names in `interact.rs`.

- **The count**: R = `*(0x238d80)`, of class 0x123c28 in the story; +0x40 the time left in ms (0x4b5bc starts it, 0x495a4 stops
  it, 0x99cc8 counts and copies it to S+0xa0). `*(0x238d80)`+0x40 can be poked in any level to see it.
- **Its drawing**: always six draws. The plate: three quads without texture, x 165-175, 175-305 and 305-315, y 236-272 (landscape points);
  then minutes, seconds and hundredths in the big font inside it. Known by that place while the count runs, so the
  rooms' names ("Cargo Hold"), written at the same spot, stay.
- **Moved** to centre (441, 58) at 0.66 of its size with another projection matrix for those draws (`hud::Filter::Moved`). The game
  clips every text and plate to its own box (`glScissor`): the clip is off meanwhile, or nothing shows.
- Mercenary's clock is another one, at the top left: not touched.
- **Names**: Enter and Exit (door, cell (0, 2)), Check (hand, (0, 0)), Talk (speech bubble, (5, 2), the cell the game draws).

**Checked** hidden, scripted, on Windows, the Mac and the Deck: the count in the cargo hold (from its first frame, under F1 and back
from the phone) and the V.I.P. plane, its red blinking and its last seconds, next to a prompt; the four names. The burning
plane's 13 s count on the Mac only, started by hand (a poke).

## 2026-12-20: Next / Skip only with the game's skip arrow; sounds for Skip and the timed circles

- **What decides the arrow**: the cutscene manager M = `*(0x238d48)`. Byte M+0x79 = the scene can be skipped: set by its
  `CKeySkippable` event (fire 0x947ec, class table 0x1233b0), cleared as any scene starts (0xa7758). The skip key (event 0x8000,
  code 0xf, handler 0xa76e0) does something only while it is set, and then sets M+0x7a (skip asked). The game shows its arrow (soft key
  `ID_SoftKeyLabel_Skip` / `skipCutscene`, 0x86d9c) while M+0x79 is set and M+0x7a is not. Many scenes have no such event, or fire it
  part way: `cutscene2b` (first level) gets it after ~240 frames; the scene after it (0x3fd9fdc9, Leon before the first radio call) never.
- **Port**: `qte::skip_arrow` (M+0x74 playing, M+0x79 set, M+0x7a clear). E / Enter / A and Esc / Backspace / B / right click press the
  arrow only then; a left click on the arrow too. Each plays `ui_select`. Without the arrow: no row, the keys do nothing.
- **The row is drawn at present** (`gamestate::story_row`, gfx.rs), no longer by input.rs: it follows the state read at the previous
  present (the flag set mid-scene shows on the next frame), except for a scene that starts in this step with its arrow (the New Game
  card: drawn at once). The difficulty page's step still counts as recent then: title and difficulty are ignored in that test. The
  old rail of the page before (Back) is blanked under the row. Checked frame by frame: New Game card and `cutscene2b` arrow and row on
  the same frame; gone with the arrow after Esc.
- **Timed circles**: `qte::judge` at the manager's step: a circle that goes with no fail byte newly set = hit (`ui_select`); M+0x7c (wrong
  key) or M+0x78 (time out, 0xa78a8) newly set = missed (`ui_dud`). One per circle. The game's sound list (`JukeboxSounds` in
  `console.bin` of main.dz) has no QTE sound: ui_highlight, ui_select, ui_back, ui_dud, then world sounds only.

**Checked** hidden, scripted, Windows: New Game cards (Esc: skip + `sound ui_select`), `cutscene2b` with Esc / E before the arrow (nothing
logged) and after (skip + sound), the scene after it (no row), `cutscene2`, `cutscene0`; `cutscene5b` (infirmary): right key (`qte: hit`,
`sound ui_select`), wrong key and no key (`qte: missed`, `sound ui_dud`, once each). Pictures: `build/review-2026-12-20/after3/`.
**Not checked:** a click on the arrow (code path only), the controller, the Mac and the Deck; hearing the sounds (runs are muted: the log line
is written as the game's play call is made).
- **The row holds one entry, Skip** (Esc / B; mock 3 Variant 1, user's pick 2026-12-20). E / A still press the arrow, unshown. `Act::Next`
  had no other use and is gone. The user checked all of it on Windows by hand the same day.

## 2026-12-20: sound without gaps, the radio's sounds, memo pages on Q / E, cutscene row under the subtitles

- **Stutter**: the game keeps only 3 AudioQueue buffers of 32 ms per queue (16 kHz mono, 1024 bytes). `audioqueue::mix` used to mix a
  whole pass before giving any played buffer back, so the game had nothing to refill and the output ran out. Now each buffer goes back to
  the game (its callback) as soon as it is mixed. Counters print at exit: `audio gaps: N frames of silence ... output ran dry M times`.
  Deck before: 636,864 frames of silence over 523 passes; after: 0 on Windows, the Deck (route, opening, radio). "Ran dry" remains
  only during level loads. The Mac's hidden runs play no sound, so its counts mean nothing.
- **Radio**: Next plays `ui_select`, Skip `ui_back` (keys, controller, mouse).
- **Memos**: Q / E (LB / RB, PageUp / PageDown) turn the pages, the arrows and D-pad too; the keys are drawn as Q / E. A page key is read
  once per press (`pressed` records state: calling it twice swallowed the press).
- **Cutscene row** (mock A2): one slim row, its top at 299 pt, 6 pt under the lowest two-line subtitle (`ds_merchIntro`), instead of the
  rail that covered the subtitles. `actions::row`, test `row_under_the_subtitle`.
- **The first cutscene's bar** came a picture after its arrow: the bar waited for the port's own screens to settle. Now a scene counts
  as soon as the level is in or no port screen was up in the last 30 frames (`gamestate::scene_counts`).

## 2026-12-20: the game's icon on the window, the taskbar and shortcuts (Windows)

- As RE4: the exe keeps no game art. `icon.rs` reads `iTunesArtwork` (512 x 512 JPEG at the .ipa's top; `ipa::read_root_file`,
  `jpeg-decoder` 0.3 like RE4's) and window.rs sets it as the window's icon as the window opens (taskbar too, on every system).
- First normal start on Windows: `<home>/red.ico` (one 256 x 256 PNG), then a Desktop and Start menu > Programs shortcut "Resident Evil
  Degeneration (Rust.Recomp.RED)" through PowerShell's WScript.Shell (values passed in the environment), marker `<home>/shortcut.txt`.
  Not for `--frames` / `--screenshot` / scripted / hidden runs, `--no-shortcut`, or RECOMPLAUNCHER=1. The user checked both by hand.

## 2026-12-20: the control pad's geometry (issue #2: D drifted, slow diagonals, slow turn)

Measured in hidden runs from a copy of `build/play-home` (Continue): yaw `*(*(P+0x48)+0x14)` (4096 a turn, unwrapped every few
frames), position = Leon's matrix `*(0x237d0c)` +0xac/+0xb0/+0xb4, the pad's output (two int16 at `CAnalogueTouchPad` 0x406b6988
+0x64; rect (10, 182, 128, 128) at +0x40). Holds of 60 frames unless noted; yaw varies about 5% between runs.

| | before (centre 247, radius 45, diagonals 0.71) | after |
|---|---|---|
| D | +790 and a slide back of ~410 units, pad (2047, 47) | +940, no slide, pad (2048, 0) |
| A | -840, no slide | -1000 |
| S (40 frames) | turned -40 on the way, pad (-47, 2047) | 0, pad (0, 2048) |
| W / W+D / W+A speed | 16.3 / 7.8 / 7.7 units a frame (diagonals walked) | 16.0 / 16.5 / 16.6 (run) |
| controller stick right / half right | +775 with a slide / +521 with a slide | +941 / +636, no slide |
| controller diagonal speed | 7.7 | 16.3 |
| aiming D (keys / LT + stick / knife) | 243 / 231 / 228 | 226 / 240 / 220 (unchanged on purpose) |
| controller slow aim (LT, stick 0.6 / 0.5) | 60 / 0 | 60 / 0 |

- **Centre 246**: the game's own (pad +0x68). 247 put D's finger 1 point "back".
- **Whole points** (`touch::finger_at`): even at 246, S and the right-hand diagonals read 1 point sideways. Landscape point -> window
  -> portrait leaves float noise (73 -> 72.99998) and the game cuts touches to whole numbers. Port touches are now rounded to whole
  portrait points; all eight key directions then read exact (±2048 / ±1448), in the 960 x 640 window and at full-screen size
  (`RED_HIDDEN_FULL=1`).
- **Diagonals at 1.0 per axis**: the game's round clamp brings them to 45 per axis; at 0.71 x 45 = 32 they walked.
- **Radius 63 walking, 45 aiming**: the output word is full from 32 points (64 per point), but the game's turn speed keeps growing
  with the distance. Sweep (yaw per 60 frames): walking 553 / 600 / 700 / 776 / 848 / 958 at 20 / 30 / 38 / 45 / 50 / 63 points;
  aiming 0 / 60 / 120 / 181 / 233 / 358 / 474 at 20 / 25 / 34 / 42 / 45 / 55 / 63; aim pitch 28 / 72 / 136 per 8 frames at 38 / 45 /
  63. So the aim speed follows the distance, not a weak / strong switch: 63 would double the full aim speed and make the slow aim
  (AIM_WEAK_MAX, 38 points) 70% of it instead of half. Aiming and the knife keep 45.
- Walking straight forward runs from about 30 points (25: walk, 6.7 a frame); radius 45 or 63 gives the same 16 a frame.
- Unchanged, checked: S twice and Shift+S still turn round (yaw 2048), S held does not; Shift+W/A/S/D while aiming step (yaw 0,
  200-650 units); the timed circles don't use the pad.
- Not taken: the issue's 4th change (adding yaw while a diagonal is held), the user's choice.
- **Aim speed doubled (user's request after playing, 2026-12-20):** aiming and the knife now push the pad to 63 points as well
  (turn 233 -> 474, pitch 72 -> 136 per 8 frames), and the controller's slow aim tops out at 45 of the 63 points
  (`AIM_WEAK_MAX` = 45/63), the old full speed, so it doubled too. The mouse sets the aim angles itself and is unchanged.
  The user played it: "Aim speed feels good now."

## 2026-12-20: why Continue took ~9 s (and 5 s of it was a port bug)

Continue on the title, timed hidden from the key press to "into gameplay" (copy of `build/home`): **8.9 s before, 4.9 s after**.
At exit the port printed two hitches: 5175 ms and 1818 ms. Profiled with a temporary 1 ms sampler (main thread stack walk with
`RtlVirtualUnwind`, named with the linker map; removed again) and per-frame OS call counts.

- **The 5.2 s frame: a sound wait that never ended.** Continue (title item 0, `0xaf0da`) hashes "zombiemoan" and calls `0xef894`
  -> `0xef7cc`: play the sound, then spin `while (voice playing && elapsed < maxPlaySoundWaitTime)` with `s3eDeviceYield(0)`
  (thunk `0x132c58`, called from `0xef834`, lr `0xef839`) and `s3eTimerGetMs` (gettimeofday) in the loop; the setting's
  default is "5000" (strings at `0xef868` / `0xef880`). The game's mixer (`CAudioMixer::GenerateAudio`, run by the RemoteIO
  callback) runs on iOS on its own audio thread; in the port only the main run loop's `audio::pump` runs it, and the game thread
  spinning in a fibre never gives the main loop a turn. So the moan never advanced and every Continue waited the full 5000 ms:
  10.1 M gettimeofday calls and 51 M indirect calls in that one frame, music and effects silent meanwhile.
  Fix (`airplay.rs`): hook the thunk `0x132c58`; when called from `0xef839`, `threads::yield_now` first, so the run loop mixes
  the sound. The wait now ends when the moan ends (frame 5175 -> 1177 ms, about 1 s of it the moan itself, as on the iPhone).
  `0xef7cc` has two more callers (`0xfb97a`, `0xfb9de`), covered by the same hook; which screens they serve was not checked.
- **The 1.8 s frame: real loading, LZMA in recompiled code.** 11.5 MB read; 97% of the samples under `LzmaDec_DecodeReal`
  (`0x220fe4`, called from `LzmaDec_DecodeToDic` / `DecodeToBuf` `0x222ba0` / `0x222ca4`) and its helpers around `0x220000`;
  only 110 k OS calls (51 k `__udivsi3` from `s3eFileRead`, 44 k memcpy, 11.6 k read). Not a port bug. A native LZMA decoder
  in place of the recompiled one would likely cut it to a few hundred ms (done the same day: see the next section). The audio output still runs dry in it.
- The rest of the 5 s wait's cost was the port's own OS-call path (`call_host` clones the name and updates a HashMap per call,
  `wall_clock` calls `SystemTime::now`) and `rc_call`'s binary search for indirect calls: ~40% and ~40% of the samples. Only
  matters in loops that make millions of calls.

## 2026-12-20: level loads: native LZMA decoder (`lzma.rs`)

The game's files are LZMA streams read through the Airplay loader's `s3eCompressionLzmaRead` (`0xa980`): 1 KB of input at a
time (`0x9d54`), `LzmaDec_DecodeToBuf` (`0x222be8`) -> `LzmaDec_DecodeToDic` (`0x2223e8`) -> `LzmaDec_DecodeReal` (`0x220fe4`, two
`bl` call sites, no tail jumps) and, for the last < 20 bytes of each chunk, `LzmaDec_TryDummy` (`0x221d78`) plus a one-symbol
`DecodeReal` from `tempBuf`. Names from the binary's symbol table. The reads are small: ~236 k `DecodeReal` and as many `TryDummy`
calls for the Continue load (~120 bytes each on average), 28 MB out of ~11.5 MB read.

- The SDK's `CLzmaDec`, 32-bit, matches the generated C: lc/lp/pb/dicSize 0x0-0xc, probs 0x10, dic 0x14, buf 0x18, range 0x1c,
  code 0x20, dicPos 0x24, dicBufSize 0x28, processedPos 0x2c, checkDicSize 0x30, state 0x34, reps 0x38-0x44, remainLen 0x48,
  tempBuf 0x5c; UInt16 probabilities at the SDK's offsets (IsRep 0x180 ... Literal 0xe6c bytes).
- `lzma.rs` hooks the two leaf functions (`DecodeReal` writes state / probabilities / window, `TryDummy` writes nothing) and does
  them natively on guest memory, the SDK's algorithm; the stream reader and `DecodeToDic` stay the game's. Standalone it decodes
  as fast as liblzma (18 MB in 208 ms vs ~225 ms, Python's lzma on the same file). Unit test: `lzma_test.lzma` (made with Python's
  lzma from generated text, not game data).
- `RED_LZMA=check` runs the game's function (through `guest_call`, the hook stepping aside) and ours on every call and compares
  everything they write (state up to tempBuf, all probabilities, the window from dicPos to limit) and r0; the end of the run says
  `lzma check: ...`. Continue + 4 chapter loads (planeentrance, infirmary, security, dutyfreeeast, the `goto` of the route
  scripts): 570,129 `DecodeReal` calls / 68.2 MB and 568,305 `TryDummy` calls, **0 differed**. Gameplay pictures after each load
  match the game decoder's (differences only from animation timing). `RED_LZMA=game` runs the game's own decoder (timings).
- Timed hidden, interleaved runs, quiet PC, build without the moan fix: Continue load frame **1.85-1.95 s -> 0.97-0.99 s**
  (inside it `s3eCompressionLzmaRead` 1737 ms -> 715 ms, of which our `DecodeReal` 611 ms); the security / dutyfreeeast loads
  1.5-1.6 s -> 0.8 s; small loads 0.43-0.5 s -> 0.3 s. Continue key-to-gameplay 9.0 s -> 7.9 s (with the moan fix, measured 4.9 s
  before this, expect about 1 s less: not re-timed yet). Native `TryDummy` alone is ~50 ms of that.
- What is left of the load frame: ~600 ms is LZMA itself at liblzma speed (data that compresses only 2.4:1), ~100 ms the game's
  reader around it, ~270 ms the rest of the level setup. Further gains would need decoding ahead of the game (not tried).

## 2026-12-20: the game stopped on taking the shotgun (a player's report)

**Not the whole cause: 1.2.1 still stopped, at the door after the shotgun. See 2026-12-21, the last section.**

A player's log (v1.1.0, Windows, DualSense): `call to 0: lr=0xd3979 sp=0xf10ffe48 r0=0x1 r1=0x404a0f90 ... r4=0x404a0f90`, then
`thread 2 stopped: halt 2 at 0x0`, right after he took the shotgun (planeexit, chapter 2, after the dying soldier's scene).

- **Where:** `0xd395e` is `CIwSoundManagerComponent`'s update (vtable slot 13 of `CIwSoundManagerComponent`, `...Audio`,
  `...Sound`; found by the pointer in the vtables at `0x12cea4` / `0x12e3b4` / `0x12e3fc`). It walks the component's list of
  playing sounds (sentinel `comp+0xc`, next `+8`, the sound spec `+0xc`) and calls each spec's slot 19 (`+0x4c`, per-sound
  step) with the entry; then it takes the finished ones off (`0xd3778`: to the free list, sentinel `comp+0x18`, active count
  `comp+0x24`, free count `+0x28`, at most `+0x2c` = 8 voices). The one component of the story lives at `0x404a0f78` in every run,
  as in the player's: his `r4` = `comp+0x18` (the free list's head) and `r0` = `*(comp+0x24)` = 1 (active count) mean the
  entry being walked was moved to the free list during its own slot-19 call, so the walk went on into the free list.
- **Cause, in the port:** `sound.rs` played its queued menu sounds (`ui_select` when Take is chosen, `ui_back`, ...) at the
  entry of `0xa5428`, taken for the sound manager's per-step update. It is `CIwSoundSpecMod`'s slot 19, called from inside that
  walk (traced: lr `0xd3979`, every step). Starting a sound there (`0xa5160` -> `0xa4ed8`) can change the list being walked:
  it takes a voice over when 8 play (`0xd3860` -> `0xd3778`), drops a start that failed (`0xa4ed8` -> `0xd3778`, lr `0xa4f1b`),
  or stops and waits (`0xd37ae`, which runs the update again). How often it hits the walked entry depends on what is playing,
  hence one player and no hidden run: three hidden runs of v1.1.1 (one plain, two with the debug hook) took the shotgun without stopping.
  A temporary hook (stack scan for `0xd3979` at `0xd3860` / `0xd3778`, removed) showed 16 of 23 sound starts inside the walk were
  the port's menu sounds; the rest (chain `0xb6099` -> `0xd3979`) are the game's own. Every list change was on the game thread
  (thread 2): the AudioQueue callbacks (main thread) never touch it.
- **Fix:** play them at `0xa509a`, `CIwSoundManager`'s per-step update (manager `*(0x238d40)`; called once a step from `0x77158`,
  and from `0x9956e` / `0x99578` in menu code), which calls each component's update (vtable `+0x34`) afterwards: no walk is under
  way, as when the game plays its own menu sounds. Same run after the fix: 0 of 29 menu sounds inside the walk, the 6 left are the
  game's. Before, a menu sound also waited for a `CIwSoundSpecMod` entry (music) to be playing; now it plays at the next step.
- Also: `AudioServicesPlaySystemSound` (the loader's `s3eVibraVibrate` at `0x21e264` with 4095, the phone buzzing; 3 calls in
  the player's log) is a native no-op (no rumble in the port), and `-[NSString getCString:maxLength:encoding:]` (the loader's
  UIDevice strings, `0x31c1c`) copies the string.
- **Checked** hidden, new game, `planeexit FromPlaneCrashedSpawn 2 3`, scene, Take on the shotgun: by keyboard (E) and by a
  virtual Xbox pad (A; phone Y, pages RB). No stop; the phone's Items page lists SHOTGUN under HANDGUN; `ui_select` still played;
  audio gaps 0. `cargo test -p red-run`: 108 passed. **Not checked:** the player's own save and timing (the stop itself was never
  reproduced here), sound by ear, the Mac and the Deck.

## 2026-12-20: Esc opens the phone in gameplay

The user's decision ("Yes, ESC opens it"): in gameplay Esc opens the phone, the game's pause, as Tab / Y / Start do.
- `input.rs` `gameplay`: Esc taps the phone (30, 30) on its press (`pressed(s, "phone esc")`, once per press). When the
  controls picture (F1) is up, that press closes the picture and opens nothing. B still only closes the picture; controllers
  are unchanged. Gameplay here is `in_game` (no cutscene, radio, take screen, "You Are Dead", Results, merchant, keypad,
  memo or message: they keep their own Esc). Held Esc does not close the phone it opened: the phone's screen makes the held
  key stale (`presses_done`), as with Tab. Esc already closed the phone.
- F1 keyboard picture: Esc is drawn again (RE4's Esc / Tab join) with Tab's line to "Phone" (`tools/controls-art/gen_red.py`,
  no crossings; `controls_art.rs` regenerated: 6 shapes added). Docs: DESIGN-CONTROLS (table, and rule 6 no longer says RE:D
  has no step / dodge), STATUS, README.
- **Checked** hidden (`RED_HIDDEN_FULL=1`, new game, input log): a cutscene without the skip arrow ignores Esc and one with it
  skips (0 phone lines before gameplay); Esc in play opens the Map page, Esc closes it; F1 then Esc closes only the picture;
  Esc held 120 frames opens the phone once and nothing more; Tab opens and closes as before. Shots:
  `build/review-2026-12-20/esc/`. `cargo test`: 110 passed. **Not checked:** Mercenary mode (same tap as Tab), the Mac and
  the Deck (no code there differs).

## 2026-12-21: Recomp settings

The port's page in Options, as RE4's (decisions: DESIGN-CONTROLS). `settings.rs` keeps the values, `settings_ui.rs` is the entry
and the page's drawing, `input.rs` `recomp_page` its input, `laser.rs` the laser's colour.

- **Values:** a start option wins (the last one given), then `settings.json` in the save folder (`--home`, beside `Documents`), then
  the default. Only values that aren't the default are written, 1 s after the last change, on closing the page and at the end,
  through `settings.json.tmp` and a rename. Broken files and unknown values count as defaults; keys of another version stay.
  Test runs (`--frames`, scripted, hidden) neither read nor write it unless `RED_SETTINGS=1`.
- **Start options:** `--fullscreen`, `--windowed`, `--textures=upscaled|original`, `--scale=auto|1..8`, `--laser=`, `--volume=`.
  `launcher.sh` puts `--options-txt` and `--options-txt-end` around what it read from options.txt, so the row can say where it
  was set; `RECOMPLAUNCHER=1` means the launcher. New Mac / Linux installs get no options.txt; an existing one still counts.
- **RecompLauncher** keeps a choice by its index: entries in `recomplauncher.json` are only ever appended, never inserted or moved.
- **Full screen:** `window.rs` `fullscreen()` is the state however it was asked for (row, Alt+Enter, the Mac's green button), and
  `note_full_screen` keeps it for the next start. In Gaming Mode the row is dimmed and a saved window is ignored.
- **Graphics: Original** leaves out the files in `textures/load`, the built-in enlargement and Real-ESRGAN. It and Sharpness count
  from the next start ("after a restart").
- **The game's Options** are `0xa8838` (title) and `0xd7888` (phone), `(O, msg)`; message kind 1 opens, 2 closes, 3 is a step. Eight
  rows in the list `O+8`, on while the bits `0x0808` of a row's `+0xc` are set. The title's list re-centres when a row is off, so for
  "Get more" only the row's children (`+0x60`, count `+0x64`) are turned off.
- **Laser:** a weapon's step is `0xe5ca8`. The beam (`W+0x290`) is drawn white with its own 16 x 2 texture, `18c010f0cd9990f7`, the same
  one for all six weapons with a laser: its texels are recoloured. The dot (`W+0x28c`) has no texture, its colour (255, 80, 80) is in the
  model's data and is written over. Only the red part of a colour moves.
- **Volume** is applied at the mix, so the movie is included, on top of the game's own sliders.
- **The fade** (0.2 s) draws the last picture before the change over the new one (`gfx.rs` `CrossFade`).
- **Sounds:** the game's sliders make none on a step; the page plays `ui_highlight` for arrows and slider.
- A pad press hides the right stick's pointer before the page's code runs, so A on an arrow did nothing: `Page::pointed` keeps
  that the pointer was up when A went down.
- **Checked** in hidden runs on Windows: every row and its saving, precedence, broken files, a file that can't be written, Reset, the
  fades, keyboard, mouse and a virtual Xbox pad, the labels of the other pads, Gaming Mode's dimmed row, 1280 x 800 and 480 x 320,
  the four laser colours while aiming, volume 0 = peak 0 with the movie. `cargo test`: 125 passed. The user tried it by hand on Windows
  ("Everything works on Windows"). Mac (M1) and Deck, hidden runs: the page, saving, precedence (options.txt too), the phone, the
  beam's colour, no `halt`; Continue 4.4 -> 3.5 s and 5.9 -> 4.4 s with the native LZMA decoder, 0 differences. **Not checked:**
  RecompLauncher itself, the dot's colour on the Mac and the Deck (none showed on the wall aimed at, as on Windows), the full screen switch on
  both, the Deck's real Gaming Mode and touch.

## 2026-12-21: the game stopped at the doors that end chapters 2 and 5

Players of 1.0.0 to 1.1.1 (RecompLauncher's reports) wrote that the game crashed on going through the door after the shotgun. The
2026-12-20 test had ended at Take. With E or A pressed on that door (planeexit, `EndOfChapter2`, at (29200, 0, -1200)), hidden runs
stopped every time: 1.1.1 7 of 7, 1.2.1 8 of 8, with the shotgun or without it. Chapter 5's end door (security,
`SecurityToDutyfree`) did the same on both. Always `call to 0: lr=0xd3979`, `halt 2 at 0x0`, the registers of the player's log.

- **Cause, in the port:** `0xa5428` is called for each playing sound, inside the game's walk of them (`0xd395e`; 2026-12-20). That fix
  moved only `sound.rs`; `player.rs`, `action.rs` and `phone.rs` still ran there, and `player.rs` does the E / A action
  (`0xe53c4`). These two doors end the chapter straight from the action, which stops the music: the entry being walked
  (`0xd3778`, lr `0xd39a7`) goes to the free list and the walk follows it. The other chapters end after a scene, a message or a
  radio call, not in the action itself (read in the level scripts).
- **Fix:** all of them use `sound::UPDATE`, `0xa509a`. Never call game code from a hook inside a walk: look at the hooked
  function's caller first. `0xa509a` ran exactly once a frame on every screen (play and every phone page; its menu callers
  `0x9956e` / `0x99578` never fired). `0xa5428` had too, with one or two sounds playing, so the step counts (`player.rs` `STEP`,
  `phone.rs` `STILL`) are unchanged.
- **Checked** in hidden runs (scripts and logs in `temp/shotgun-door/`). Chapter 2's door, from the save before the soldier, through
  the results into the infirmary: Windows 4 of 4 (plain, scene not skipped, virtual Xbox pad, E mashed), the Mac 3 of 3 and the Deck
  3 of 3 (keyboard, E mashed, a virtual Xbox / Deck pad). Chapter 5's end door on Windows (into Duty Free). Against 1.2.1 on Windows,
  the same: reload, knife, quick turn and steps (step 11 pressed during the step before is dropped on both, 6 of 12), the action
  prompt and Take, the phone's Items, Log (39 entries), Key Items and a note by key, wheel, click and drag, Use / Equip / Examine /
  Discard (Yes and No), the last first aid spray, an ordinary door and a ladder. Mac and Deck: the same controls by keyboard or pad.
  No `call to 0` and no new warnings; menu sounds played; no audio gaps. `cargo test`: 126 / 126 / 127 passed (Windows / Mac / Deck).
  **Not checked:** a grab shaken off, real controllers, sound by ear, chapter 5's door on the Mac and the Deck.
- **Found on the way, not changed:** with Leon standing on an item and facing away, Take goes while a zombie is in a door's area
  (chapter 2: `M2_PlaneExit_Zombie1` in `DoorPrefab`'s, 10 m away): `player.rs` `IN_VOLUME` sets `OTHER` for any actor
  (`event+4`), not only Leon. The same on 1.2.1. Checking the actor kept Take 24 of 24 in a trial copy. Fixed 2026-12-22 (below).
  A weapon written into the inventory (never picked up, no model) stops the game when the phone closes after Equip
  (`call to 0: lr=0xfbb85`), 1.2.1 too: a test artifact only.

## 2026-12-21: E on the merchant's lists, no "Page"

The user: "For the tune up, since there is no paging, Design it E for Select", and on Buy: "there isnt really a page here"; then "E on all three".
Buy, Sell and Tune-up's weapons are single scrolling lists; Q / E only jumped three rows. Now E buys, sells and selects (`shop.rs` no longer
sets `Confirm::Enter`), the rail has Move alone, and `input.rs` `page_keys` gives Q / E as page keys only to memos (`Nav::Turn`). Page Up /
Page Down and LB / RB still jump three rows, not shown. **Checked** on Windows in a hidden run: each list by E, Q does nothing, one purchase and one
sale through the question's Yes, Enter, A, the jumps; the same on the Mac and the Deck. A 6-page memo still turns by Q / E, arrows and Page keys.

## 2026-12-21: "You do not have enough room to carry this item." (look A)

Spec `docs/design/full-inventory-2026-12-21.md`, mocks `build/review-2026-12-21/full-inventory/`, built pictures in its `built/`. The user: "it
needs a design update", then "Build look A". New: `casefull.rs` (its header has the game's addresses); `Kind::CaseFull`, `UiFor::CaseFull`,
`case_full_screen` / `case_keys` in `input.rs`; `take::CASE` (a button with the case drawn as shapes, no game art); `Ui::GameAt` (the
menu font at another size).

- **In-game frame 11** opens in the same step as the take screen closes. The item is the take screen's own 3D viewer, given its item again
  (0xbd590), with that screen shown but for its text and buttons. Frame 11's own dimming goes off, or it lies over the item.
- **The sentence** is moved by its widget's y (+0x26). The game writes that again while it opens the screen, after its handler's entry: set at
  the handler's last set-up call (0xdc698, lr 0xcbca9) and on every step. Set at the entry only, it stood 21 points too high.
- **The hint** is F+0x90 (F the frames' owner), hidden with its own flag. The HUD isn't stepped in this frame, so its time stands still.
- **Numbers**: used, size and the item's size as the game's check after Take compares them; none if the item isn't in the game's list or if they
  don't explain the refusal (`Room::sane`).
- **Items**: phone state 6 asked from the frame's own step, no play in between. The first page is changed in two calls of the phone's set-up:
  the row (0xa674c, lr 0xa8c8d, also the title) and the page (0xa1fbc, lr 0xa8c97).
- **Test**: chapter 2's shotgun at (26085, 0, -819), size 8, with the case's size (S+0xd8) lowered in the run.
- **Checked** on Windows in hidden runs: every key, click and virtual pad button of the table (once each, also held from Take, held through the close,
  mashed, focus lost); Items with Discard No (this screen comes again) and Yes (then Take works, 17/17); numbers equal to the Items page's, also exactly
  full; five languages (two lines each); keyboard, mouse, Xbox, PS5, Switch, Deck; 1080p, 1280 x 800, 480 x 320; opening, closing and the phone frame by
  frame. The hint comes back one frame after play does. The keys, Items and Discard also on the Mac and the Deck. An achievement notice waits until
  the screen is closed; the countdown isn't drawn and stands still, as in 1.2.2. **Not checked:** real controllers, sound by ear, Mercenary, three-line text (none of the five has it), an item the list doesn't have.

## 2026-12-22: the game stopped when a shot knocked an enemy back (the shotgun on the first Tyrant)

The user, 2026-12-21: "I was fighting a boss and equipped the shotgun, i think i was about to reload it." Log: `thread 2 stopped: halt 2 at 0x7ffb4
(lr 0xfc471)`. In every release up to 1.2.2.

- **Cause.** 0x7fefc is the game's hit on an enemy (damage record at event+0x10: [0] kind, [8] damage). `red-analyze` had cut it at 0x7ffb4 and
  0x7ffbc: code words at 0x488e0 and 0x37b68 look like pointers to them. 0x7ffbc is the second half of a `bl`, so neither piece could be
  translated. Kind 3 ("knockAway") on an enemy that survives runs that part. The lr printed is only that of the last call made before.
- **When.** Shotgun, by distance: kind 4 up to about 1.6 m, 3 around 1.8 m, 0 from about 2 m.
- **Fix** (`red-analyze` main.rs, `in_bl`): the second half of a `bl` / `blx` is never a function's start. Three false starts go (0x7ffbc, 0x100004,
  0x104604), three functions translate (0x7ffb4, 0x100000, 0x1045fa); the C of the other 19,876 is the same.
- **`red-prepare` BUILD** is 1.2.3 now, or players would keep the old game: their setup runs once more after the update.
- **`recomp/failed.json`** lists what could not be translated: look there first for a `halt 2` at an address of the game. (It has only
  what was found and failed; a function never found isn't in it. `red-reach` below looks for both.)
- **Checked.** Before: the first Tyrant stopped the game on Windows (1.2.2: 2 of 2 fights from 1.75 - 1.9 m), the Mac (2 of 2) and the Deck (1 of 1).
  With the fix, no stop, in brackets the hits that ran the repaired code: Windows 103 shotgun hits (42) on the three Tyrants and zombies, Mac 24 (16)
  and Deck 31 (13) on the first Tyrant. A zombie is thrown to the ground and gets up; the Tyrant doesn't flinch, after other hits neither. An
  installed 1.2.2 runs its setup once more and has the repaired code. **Not checked:** other weapons, the original's look on a phone.

## 2026-12-22: Take went while a zombie stood in a door's area

- **Cause.** The game asks every object about every character (0xc4df8, event +0 0 = inside, +4 who). `player.rs` `IN_VOLUME` counted anybody inside a
  door's or ladder's volume as "another action in reach" (`OTHER`), and near an item that switches the port's any-facing rule off. A zombie at a
  door 10 m away was enough, so Take came and went with Leon standing on the item and facing away. Chapter 2, `M2_PlaneExit_Zombie1` in `DoorPrefab`'s.
- **Fix.** Only the player counts (`by_player`).
- **Checked** on Windows in hidden runs, before / after on the same save. Zombie held in the area, Leon on the item in 8 directions, three times: Take in
  4 of 8 each time / 8 of 8; zombie 6 m further: 8 of 8 both. 24 arrivals facing away: kept 6 (16 in an earlier run) / 24. As before with Leon himself in
  a door's area beside an item (Open, no flicker), and the prompt's fade and its 0.25 s of grace. E opens the first
  chapter's door, the staff area's exit and the door that ends chapter 2 on both; the merchant's pages pass their old checks. **Not checked:** the
  merchant's Talk prompt (a test could not get to him); in the code the rule only ever turns the direction to an item.

## 2026-12-22: the language was forgotten at the next start (`keep.rs`)

- **Cause.** The language is a byte of the game's save (S+0x216) and is read at start, but the Language page never saves. The Settings page does, when it
  closes (0xd1b28). On the phone the save at the end of the main loop (0x776cc, the Home button) kept the rest; the port's process ends without
  leaving that loop. For the same reason volumes, Brightness, Invert Y-Axis and Mirror Controls were lost if the window was closed with Settings open.
- **Fix.** `keep.rs` watches S+0x208 to +0x217 once a step and makes the game's own save (0x8b6c4(S, 0)): a new language at once, the rest after standing
  still for 0.25 s. Nothing is written at start or while playing.
- **What is written.** The game's whole save file, its records as they were at the last checkpoint: the running health and time (S+0x78, +0xa8) are not
  in it. Against the file before, only the setting's own byte and the checksum (Adler-32 of the first 19995 bytes, at 0x4e1b) differ. The game writes
  `savedata1` and `savedata2` in turn and removes the other, as always: those two are not the player's save slots.
- **Checked** on Windows in hidden runs. Before: seven languages picked, left by Quit, window close and kill, all seven gone at the next start.
  After: all kept, English after a first start without a choice. Settings at the title and in the phone, page closed, then Quit: kept before and after;
  page open, window closed: lost before, kept after. A language set in the middle of a level (by a test call, the phone has no Language row): language
  and checksum aside the file is the same, Continue starts at the checkpoint with its health, items, money and time. First start: Continue and
  Load Game stay grey after a pick. The new files load in the unfixed build. Mouse Speed has its own file and was always kept.

## 2026-12-22: the tutorial texts name the keys (`tutorial.rs`)

Spec and wording `docs/design/tutorial-texts-2026-12-22.md`, approved by the user the same day. The first chapter's 14 hints, the radio's line about the quick
turn and the line under the first timed circles spoke of touching the screen. Now they say what to press on the device in use, in the game's five languages.

- **How.** The game finds a text by id (0x530bc) in the table at 0x237d94: +0 count, +8 ids, +0xc numbers, +0x14 where the texts start, +0x18 each one's
  distance from there. The port keeps its own texts in the game's heap and writes their distances into that list. No game file changes, no new setup.
- **Again after a language change:** the entries are looked at on every step. The language is the loaded file's name (`*(0x238d84)` +4,
  `IPHONE_ENGLISH`), not the saved byte, which can be 5, "the device's".
- **When the words change.** A hint is looked up on every step it stands: it follows the device at once. The radio's and the circles' line are read
  once, when they come up: a device change shows the next time.
- **The aim hint stayed with the mouse.** It ends on the game's pad event 0x8038 (0xdaaa8); the mouse and the Deck's trackpad write the angles
  themselves. `tutorial::aimed` sets its "happened" byte after 60 units (about 5 degrees), so a shaken mouse doesn't end it.
- **Test**: a hint's text is its record's id: `*(hint + 0x1c) + 0x1c`, the hints in the list at `*(0x238d74)` +0x10. Written there, the
  panel on screen shows any text.
- **Checked** on Windows in hidden runs. The 14 hints on five devices, the radio's and the circles' line on keyboard and Xbox, in five languages: at most
  4, 8 and 2 lines, nothing cut (`build/review-2026-12-22/tutorial-texts/`). The other 1137 texts of each language are unchanged. Every key named does
  what the text says on all five devices. Met in play on keyboard: move, ladder, door, item, enter aim, exit knife, aim, fire and reload come and go, door,
  item and reload with an Xbox pad too. The aim hint, unfixed, still stood after 640 units of mouse; now it goes with the mouse, the trackpad and the stick.
- **"\n" breaks a line.** The English, Italian and Spanish line under the circles is broken in two on controllers: on one line it reached under the
  D-pad drawn on the circle.
- **Turn on the spot** (`tutorialMove2`) came up in play on the Deck, straight after the move hint, and went with the stick. The Windows and
  Mac runs never met it, on the unfixed build either (Windows); why is not known.
- **No voice** says the old words: the radio pages start only `phonebuzz` and `ui_select`, the scene only effects.
- **The Mac and the Deck**, all three changes of this day, hidden runs: Take 8 of 8 directions and 24 of 24 arrivals; the language kept after every way
  out, a volume after closing with Settings open; old saves continue at the same place; the hints in English and German whole, those met in play come
  and go. In one of two Mac runs the door hint still stood 400 frames after E (about 200 in the other, 180 on Windows): see 2026-12-24,
  last section.
- **Not checked:** talk and both window hints met in play, real controllers, Gaming Mode, wording by native speakers.

## 2026-12-23: the treasure counter on the Map (`treasures.rs`)

Spec `docs/design/treasure-counter-2026-12-23.md`, look A1, approved by the user the same day: "TREASURES 5/17" in the light bar of the phone's Map page,
from the start of the story. A player had looked for all treasures three times; the game counts them and never says so.

- **The numbers are the game's.** The count is the byte S+0xdc (S = `*(0x238d18)`, the running record). The total is the game variable
  `AchTreasureCount` (17), found as the game does at 0x9b0a0: virtual +0x5c of `*(0x238cf8)` (this, name, 1), the value at +0x10. It is asked for when
  the Map opens (phone.rs, message kind 1). No variable, a total out of 1 to 255 or a count above it: nothing is written.
- **Only in the story.** Virtual +0x34 of the mode object `*(0x238d80)`: 1 story, 2 Mercenary, 3 the title. Mercenary's phone has a Map too.
- **Drawn** with the page's other port pieces (pda.rs `frame`), so in the same frames as the page. `Ui::GameSet`: the game's menu font with
  accents (`gamefont.rs` `set`; the É and the Ä are in the font's second sheet, `ed2826946005905e`) and its numbers' closer spacing. The mipmap bias
  makes the smaller letters as sharp as the money beside them.
- **Brightness:** the game puts it over its whole picture at the end (0x92ba8 -> 0x9bdb4: scale at `*(0x238d1c)` + 0x198, 2048 = as drawn, 0x733 the
  normal setting), before the port draws. `ink` applies the same to the line's colour, so it stays the money's; its two factors are measured at all 16
  settings. The rest of the port's drawing on the phone (action bar, floor labels) does not follow Brightness.
- **Money** stops at $99999: `MaximumMoneyCap`, at 0x7874c, which every gain goes through. Even "$444444" (from x 332) is clear of the text (to x 321).
- **The treasures' rules, all the game's own** (hidden runs of the same day): there are exactly 17 in a playthrough, none to spare, and the count starts
  at 0 with New Game. A box counts as emptied when it **breaks**: leave the level with the treasure on the floor and it is gone for good. The two
  gold watches in Security: the second isn't made while the first still lies there. Count and emptied boxes are kept in one record: death, Continue and
  Load Game bring both back together. "Leon, Kleptomaniac" comes 5 s after the 17th.
- **Treasure Map:** gold stars on the map, for the level Leon is in; legend and bar stay as they are. A lying treasure's star goes when it is
  taken; a box's star was still there after the box broke (one box, same visit).
- **Test:** `*(node)` 0x11f894 is the big node (previous place at +0x6c); a lying treasure has a smaller one that ends before that: writing there
  breaks the heap and stops the game at the next Retry.
- **Checked** on Windows, hidden runs: 0/17 in a new game; a treasure really taken, 0 to 1, and 16 (set by hand) to 17 with the achievement 5 s later;
  death and Retry, the next level, Continue after a restart, Load Game (auto-save and chapter). Five languages chosen at the title; Xbox, PS5,
  Switch and Deck labels; 1920x1080, 1280x720, 1280x800, 800x1000, 480x320; Original and upscaled graphics; the scheme notice; $99999. Nothing on the
  other pages, an open note, the title, the merchant or Mercenary's phone (both stages). Six page turns frame by frame, keys and pad: always in the same frame as the
  page. Before / after: 0 pixels differ outside the text. (Moved with a held key the map can stand 1 point elsewhere, on 1.2.3 too: `travel` goes by
  the clock.) No loss of speed seen. The Mac and the Deck pass the same checks. **Not checked:** 17 treasures taken in one
  playthrough with the counter up, real controllers, Gaming Mode.

## 2026-12-24: `red-reach`, a check for functions the translation is missing

The shotgun stop above was a function that translated code still called and that wasn't there. `tools/red-reach` looks for such gaps in the
generated C, before a player finds them. It only reads; it is no part of players' setup, and the setup's BUILD stamp doesn't depend on it.

    cargo run --release -p red-reach -- build        (or any folder with recomp/ in it, a red-prepare output too)

- **Release check:** run it after every recompile and before each release, on a **fresh** output. An old `build/lib` gives false findings in
  libgcc (18 on 2026-12-24): run `functions` on the libraries again, then `recompile`.
- **Exit code:** 0 nothing new, 1 new findings, 2 it couldn't check.
- **What it follows:** calls, tail jumps, code that runs past its function's end, switch tables, addresses the code loads, and code pointers in
  data. Each finding has its callers, a way to it from the game's start if there is one, and a grade: `sure` (code that runs from the start goes
  there), `likely` (a vtable or a loaded address), `doubtful` (only from code nothing calls, or a word that may be a number). `--all` also lists the
  words that only look like addresses.
- **`tools/red-reach/known.txt`:** findings that were looked at and don't matter, with the reason and what it rests on: `dead` (proven), `run` (never
  reached in runs), `read` (judged only by reading the code). The `read` ones are printed every time as "not proven", though they don't change the
  exit code. One that a player can reach never goes in. A finding with a stronger grade than its line has counts as new again; lines nothing matches
  any more are reported. **An entry can hide behind an earlier stop** (0x356d4 below did): after fixing a stop, look at those after it again.
- **`--ran=FILE`** (a run's `--coverage` file) checks the check: functions that ran though it saw no way to them. In the chapter 2 door run 6,326
  ran, all of them on its map.
- **What it can't see:** jumps worked out while running, pointers read from files or level scripts, instructions translated wrongly, what a missing
  function itself would call, system functions the runner lacks, and bugs of the port's own hooks. The stop at the doors of chapters 2 and 5 was such
  a hook: with 1.2.1's recompiler nothing is reported for it.
- **Proof:** with the recompiler before the Tyrant fix, and with 1.2.1's, it reports 0x7ffb4 (the Tyrant stop), 0x100000 and 0x1045fa. Today's: none.

**Today's code (2026-12-24): two gaps a player can reach, both in Phone > Options > Quit game > Yes.** Closed in the runner, `gaps.rs`; the
translation itself still has them.

- `halt 2 at 0x103d0c`: the end of Airplay's `eglTerminate` (0x103ce8), cut off because an ARM `bne` there has the bytes of a Thumb `push`: `bne 0x1314b0;
  moveq r0, #1; bx lr`, nothing on the stack. The game's thread stopped there, and the program ended by itself about 0.5 s after Yes, with exit code 0: a
  player saw the game close, as asked.
- 0x356d4, right behind it: the game's own `exit` after its main loop (`bl 0x360f2`). Data after that call was read as code, so the piece wasn't translated.
- **Now** `rc_miss` hands both to `gaps.rs`, which does what they do. No stop: the game's thread goes on to its own `exit` and ends there (`longjmp from
  0x220e64` in the log). What it now does on top is free memory and run 133 small end-of-program functions; it writes no file.
- **Checked** in hidden runs, before and after: save, game settings, `settings.json`, an achievement earned in the same run, the launcher's connection and exit
  code 0 the same; Continue works afterwards.
- **red-reach still finds both**: it reads the translation. In `known.txt` they are `runner` ("players get there, and gaps.rs does it"); a test compares that
  list with `gaps.rs`. Any other kind of line for something a player can reach stays wrong.
- The cause is in `red-analyze` (Thumb `push` patterns inside ARM code; code after a call that doesn't return); mending it there makes every player's
  setup run again. If that is done one day, both `known.txt` lines are reported as "no longer found" and `gaps.rs` can go.

## 2026-12-24: long menu labels, and hints that never ended

**Labels wider than the selection box.** The box is the port's (the original has none): 220 points wide on the title's menus. The French label of New Game is
about 229, at every window size and on every system. All rows of the title, Options, Language, the questions, difficulty, Load Game, Extras, the stages and High
Scores in the five languages were looked at; these are too long as well, some by far: Options' Delete High Scores in Italian (283) and Delete Save
Data in Spanish (262), and Language's last row in French (340), Spanish (291), Italian (228) and German (221).

- `screens.rs` `WIDER` gives those seven a wider box, 6 to 10 points each side; the text stays the game's. The other rows and languages keep theirs (test).
- The words are the game's own, so the list is fixed; the language is the one of the texts loaded (`tutorial::language`).

**The door hint that stayed** (2026-12-22, one Mac run) comes from the port, on every system, since E / A does the action itself (2026-12-14).

- **A hint:** +0xc what shows it, +0x10 what ends it, +0x14 on, +0x15 shown (worked out on every step), +0x18 the time left in ms, +0x1c its record (+0x24: how
  long it stays after its end, 3000 for the door, 0 for ladder, edge, item, talk and windows; +0x28: the longest it stands). The step is 0x9f428.
- The hints for doors, ladders, edges, items, windows and talking show while that action is offered (0xda929) and end on event 0x8000, button 0
  (0xda99a). A touch on the icon sends that event to all; `player.rs` calls the player's action alone, so they were never told. They only hid when
  the offer went, stayed switched on, and were free to stand again wherever that action was offered.
- **Reproduced on Windows:** with W held, E at a door doesn't open it. The offer stands, and so did the hint, 900 frames and more. That is the game's
  own rule: a touch on its icon with W held doesn't open the door either, but the hint's 3 s start. The Mac run's script wasn't kept, so that its E came
  with W still held is likely, not proven.
- **Fixed:** `tutorial::acted` sends the same event to the hints' manager (0xe71ec) once an action was done. Measured from the press: the door hint off after
  185 frames (3 s), the ladder's at once; on the old build both were still on at the end of the run.
- **Checked** on Windows only. Not met in these runs: edge, item, talk and window hints (the same event and the same code).

## 2026-12-24: the game stopped at the start once its folder was moved (issue #4)

"closed with code 101 after 0 s" on Windows. `recomp/images.json` held the full path of `game.ipa` and of the two libraries, in every release up to 1.3.3.

- **Cause** (`red-prepare` `relative_images`): it makes the paths relative by taking the build folder off the front, but compared `\\?\D:\...` (from
  `canonicalize`) with `D:\...` (`out` has been through `plain`), which never matches on Windows. macOS and Linux have no such form.
- **`images.rs` in red-run** finds the files, so a setup already made starts after a move without a new one. A setup's list (all files in one folder, as
  `game.ipa` and `dylibs/<name>`): the build folder's own copies first, then the paths written down, so a copied install doesn't lean on the old folder. A
  developer's list (the .ipa anywhere): the paths written down first.
- **A missing or damaged file** ends the program with a message that names it and exit code 1, no longer a panic (101).
- **New setups** write relative paths (`plain` on both sides; test `images_json_holds_no_absolute_path`). `BUILD` stays: the game made is the same, and no
  player's setup runs again (a finished 1.3.3 setup: "Already built", no file changed).
- **Checked** with the player's form (`dll`), hidden runs of a finished 1.3.3 setup: in place, moved to a folder with spaces and Cyrillic, Japanese and
  Korean letters, copied with the old folder still there (also with the old one's .ipa made unusable: the new folder's is read), `game.ipa` / a library /
  `images.json` missing, `game.ipa` damaged. A fresh setup, moved, plays.
- **What still holds a full path after a move:** the Desktop and Start menu shortcuts (`icon.rs`) and `home/shortcut.txt`, which keeps them from being made
  again: delete that file for new ones. `image.json` (three of them) and `prepare.log` too, but the game doesn't read those.

## 2026-12-24: Struggle did nothing with the knife out (issue #3)

- **Cause** (`input.rs`): E / A counted only with the aim let go and the knife away. In a grab the game puts the weapon away itself (state bytes `P+0x114` and
  `P+0x124` both 0), but `gamestate::aiming` says "not aiming" only while Leon walks, so the port's `knife_up` stayed on for the whole grab, and so did an aim
  held down. The prompt showed all the same.
- **Fix:** `interact_counts`: an urgent action (the grab, `Look.urgent`) counts whatever is up. It always touches the icon; an item just gone out of reach
  no longer takes that press. Doors, items and kicks as before; under the controls picture still nothing.
- **How the game counts:** each touch adds to `P+0x22c`; at 4096 Leon is free (0xe4e78). Five presses here. The zombie bites after about 180 frames.
- **Measured** in real grabs (chapter 2, `build/test-scripts/issues-3-4/grab1.py`; frames from the grab, presses every 8 frames):

  | Before the grab | 1.3.3's code | Now |
  |---|---|---|
  | nothing up, pressed at once | free at 42 | - |
  | knife out, pressed at once | 22 presses, 0 count, bitten at 180 | free at 46 |
  | nothing up, pressed after 45 | free at 84 | free at 84 |
  | knife out, pressed after 45 | 17 presses, 0 count, bitten at 182 | free at 84 |
  | aim held, or knife and aim, keyboard | aim held, at once: 22 presses, 0 count, bitten at 180 | free at 84 (at once: 46) |
  | knife out / aim held, controller | - | free at 84 |

- **After it** Leon has the weapon down, as before: F takes the knife out, slashes, puts it away, and aiming works. An aim held through the grab doesn't
  raise the gun again until it is let go and pressed again (that code is as it was).
- **Kick** (read in the code, not met in a run): offered only while a door opens, and with the weapon up the game doesn't offer the door at all.

## 2026-12-25: Select did nothing on some menus that aren't in English (1.3.4 only)

- **Seen** while testing the change below: in Italian, Enter / E / A on Options > Language did nothing. A mouse click worked.
- **Cause:** the wider boxes of 2026-12-24 (b5f5cd9). `menu` in `input.rs` keeps the rows the game has now in `live`, and a press on such a list goes to the
  phone's code (`phone::choose`). `screens::fitted` filled the same value, so on a screen with one wider label **every** row's press went to the phone.
- **Where:** French: the title and Language. Italian and Spanish: Options and Language. German: Language. Keyboard and controller; never in English.
- **Fix:** `game_rows`, taken before `fitted`, decides where a press goes.
- **Checked** on Windows in hidden runs, with Enter and with A: every row of the title and Options in the four languages (not Continue and Delete Save Data,
  grey without a save), each language chosen on the Language page and Restore to Default from each. The old build, with Enter: nothing on the French title,
  the Italian and Spanish Options (the port's own Recomp settings row worked) and the German Language page; the title and Options fine elsewhere.
- **Why it got out:** that change was checked by pictures of every row, with the screens opened by clicks. A change to a menu's list needs Select pressed on
  its rows as well.

## 2026-12-25: the Language page starts on the current language

- The box started on English whatever the language was. Now on the row of the texts loaded (`tutorial::language`, `screens::language_row`: the rows have the
  same order), the one the game draws in red.

## 2026-12-26: blue marks round touch buttons that aren't there

The user, at the first zombie: four blue marks pulsed where the touch pad was, and a ring at the knife. They came with the hints at the top.

- **Cause:** a hint also lights touch controls. Its record (+0x1c of the hint) has a mask at +0x20: bit 0 the button at the action icon's place (action,
  aim, fire), 4 the knife, 6 and 7 the pad's up and down marks, 8 and 9 left and right, 10 to 13 the four between them. The hints' panel (0xcbd5c) reads it
  on every step with 0xfa12c and gives it to the HUD (0xdc60c -> 0xc1104), which shows or hides one pulsing picture a bit.
- **What `hud.rs` missed:** the four marks between are a picture of their own, `cce14428d23199b1` (`PAD_ARC` is the straight ones), and the knife's ring is
  the action glow, hidden only at (435, 194), not at the knife's (435, 113). Which hints lit what:

  | Hint | Mask | Seen before |
  |---|---|---|
  | aim | 0x3fc0, all eight pad marks | the four between |
  | put the knife away | 0x10 | the ring |
  | move / turn | 0xc0 / 0x300 | nothing, hidden by `hud.rs` |
  | door, ladder, edge, item, talk, windows, enter aim, fire, reload | 1 | nothing, hidden by `hud.rs` |
  | a second "move", not met in play | 0x3c00 | the four between (switched on by the test) |
  | "take the knife out", not met in play | 0x10 | never came up, the test's switch didn't show it either |

- **Fix** (`tutorial.rs` `highlights`): the port answers 0 for 0xfa12c, what it gives while no hint is up. Not one frame is lit, on every device and in every
  language. That function has one caller, so nothing else changes: the take screen gives the HUD its own mask, and the action icon's glow, the circles and
  the pad come from other code. No picture is judged by its place, and no setup runs again.
- **Test:** a hint is switched on by its byte +0x14, as the level's script does; the first zombie's scene starts at `firstencountercutscene01`
  (5834, 1600, 400) in a new game.
- **Checked** on Windows in hidden runs, the old and the new build with the same script, each hint in several phases of the pulse: English on keyboard and
  Spanish with a controller. Old: the four marks and the knife's ring. New: none, and `RED_HUDLOG` has no draw of a lit pad mark or of the ring at the
  knife. The hints' texts, the prompts (door, ladder, item, Struggle), the take screen with and without a hint, the radio and the phone look the same.
- **Not met in a run:** the edge, talk and window hints (the same code) and the timed circles. The Mac and the Deck show no marks either (2026-12-27; the knife's ring: seen gone on the Deck only).

## 2026-12-26: the port's own labels in the game's language

The user, playing 1.3.5 in Spanish: the actions still showed in English. They approved the mocks of every screen in the five languages ("Build as shown");
achievement names stay English, what to do for them is translated. Spec, words and rooms: `design/translated-labels-2026-12-26.md`.

- **`labels.rs`** has every word. `Word` is a label on the game's screens, `say(english)` a text of the port's own pages and of the controls picture,
  `achievement(n)` what to do for one. English comes back unchanged and with its old size.
- **Names in the code stay English.** Rows, buttons and actions are found by their English names (`NAME`, `Act`); only what draws, measures or takes a click asks
  `labels`. 1.3.4 broke where shown text and list were one value, so every row has to be pressed after a change here, in every language.
- **The language** is the one of the texts the game has loaded (`tutorial::loaded`), looked at on every step and as a frame is drawn: rail and rows change
  together, back to English too. The log says it: `labels: German, 52 of 52 texts from the game`. A language without words gets English.
- **Between two languages the game says English** for some four frames, with the old texts still loaded (from English to another it doesn't show). `settled` waits until the
  texts themselves have changed, so German goes straight to Spanish.
- **The game's own words** (Yes, No, Buy, Sell, Open, ...) and the achievements' descriptions are read from the player's copy by id, never written here. The third and
  fourth column of `WORDS`: the id and the languages that use it. The game writes some in capitals: `written` leaves one. An id that isn't there: our word (a description: English).
- **Too long:** the plate widens where it can, then the words of that bar or pair get smaller together (16, 14, 13, 12; `size`), then a shorter word (radio Skip, a note's
  Previous). Never cut. Click areas are the drawn plates.
- **The menu font's accents** (`gamefont.rs`): the letters are in the game's second sheet, four of them under the first; `ACCENTS` and `FIRST_TOO` say where.
- **Tests:** every label against its room in every language with both fonts (Arial Bold as Windows draws it, Liberation Sans Bold of the Mac and Linux builds, for which
  `ttf-parser` is a test-only dependency on Windows too), the sizes of the mocks, every letter in its font, every text there once, the rails' English widths.
  Arial draws "Bewegen" 40.1 wide in a room of 40: `SLACK`.
- **Nothing makes players' setup run again**: only `red-run` changed.

**Checked** on Windows in hidden runs, every screen of the mocks in the five languages, with keyboard and with a controller's keys, next to the mocks (`build/review-2026-12-26/labels-built/`, not in git):

- Pressed, not only looked at: each row of the title, Options, Extras, the phone's Options and the Recomp settings page, by keyboard and controller; every setting changed and put back (controller: in Spanish only); the Language page
  in every direction. Nothing without an answer.
- English against the build before: the port's writing is the same on every compared screen.
- F1 with keyboard, Xbox, PS5, Switch and Deck pictures. The German plates at their new edges by mouse (take, dead, results).
- Frame time: `labels` takes about 0.01 ms a frame (0.03 at most), 60 fps with both builds. The processor time of a whole run swings between 3 and 17 ms a frame with the display wait, in the old build too:
  time the code itself, not the process.

**The Mac and the Deck** (2026-12-27, hidden runs, simulated presses): the five languages fit in their font, the rows answer, the language changes without a restart, the frame rate holds. **Not checked:** real controllers, Gaming Mode. The action prompts (Struggle, Talk, Climb over, ...) were switched on by the test, not met in play.

## 2026-12-27: reload and doors while walking, and no freeze after a kicked door

The user, playing 1.3.6 with the keyboard, reported four things. Two are fixed, two could not be reproduced; the doors were found on the way.

- **Reload with the weapon down did nothing while walking forward.** `0xe363c` passed its checks (the log said "reload") but with the weapon down it only sets an
  animation parameter (`0x9a7ec`), and the animation of walking forward passes it by. Standing, turning (A), backing (S) and aiming it worked. Now `player.rs` `reload_now` asks
  each step until the reload has started (30 steps at most) and the control pad rests meanwhile. "reload" is logged when it starts. Full clip or no ammunition: nothing, and
  Leon keeps walking.
- **Leon stood still after kicking a door, sometimes.** The kick is the game's: 34 steps (0.55 s) with `P+0x1e8` = 0, unchanged. A direction already held as it ended was
  lost: he stood until the key was pressed again. The same after a door opened without a kick. The game wants a new push, some steps after its own move: 3 steps were too few,
  6 enough. Now the pad rests while the game's own move runs (`P+0x114` and `P+0x124` both 0) and 8 steps longer (`REST_STEPS`). He walks 10 steps after the kick. Not after aiming or the
  knife (they never lost it). Cost: backing up through a reload goes on 9 steps later than before.
- **Not reproduced: no Take prompt unless standing still.** The offer was logged on every step: it never dropped within reach while walking, turning, backing, passing 300 units to
  the side or pushing into a wall behind the item. A zombie's money the same.
- **Not reproduced: moving closes the take screen.** W A S D, arrows, Shift, stick and D-pad, held or pressed anew at 0 to 40 frames after E, real Windows key messages with auto-repeat: it stays. Only a
  second E closes it, also 0.2 s after the first. The game's own way to accept there is event 0x8001 with code 4 (`0xcb508`); it never came.
- **E / A did nothing at a door with a direction held** (W, W+A, W+D, S, the pad's stick): "interact done", but the door stayed shut. `0xe53c4` asks for the opening through the same
  `0x9a7ec` (a flag in Leon's animation table) and the walking animation drops it. Now, once the game took the action, `player.rs` `opening` repeats that flag only, never the action, with the pad at rest, until
  the opening starts (4 or 5 frames; 30 steps at most), and gives up if Leon can't act or is at another object. He walks on about 12 frames after the opening ends. A kick still takes its own press.
- **Which actions ask that way:** the object gives the id of an animation (its virtual +0x68), `0xa7284` finds its entry in `[P+0x6c]`. In chapter 2's table only `DoorNormal` and `DoorKick` are requests; the windows, climbs and drops
  are scripted moves (entry +8, `0xa7758`), which start whatever Leon does. Items, talk, Enter and a locked door's message give no id: nothing changes for them, no pause.
- **A document's page:** A / D and the left stick turned its pages (not in its hints), so a page went by when one was picked up on the move. Now only Q / E, the arrows, LB / RB and the D-pad
  do (`input.rs` `turn_dir`). A note read in the phone keeps A / D: nobody walks there. Moving never closed a document, on the last page neither.
- **Test pitfalls:** an item moved by writing its place is not offered anywhere (its volume stays). A scene that starts during a walk looks like a missing prompt: check for "out of gameplay".
- **The "can't" sound (`ui_dud`) is for play only** (the user, 2026-12-27: W A S D at the logos played it): the port played it on every screen when a press could not move the box, turn a page or
  change a value. Now no menu does; an aim held back at an action icon and a missed timed circle still do. The phone's item list isn't asked to move past its ends (the game would play it).
- **W held through a climb or a jump down was lost** (found by the Mac and Deck testers, also in 1.3.6; fixed 2026-12-28): these moves leave gameplay for a moment, and `input.rs` made every held key wait for a new press on the way
  back; the stick only after the phone. Now the walking keys follow the stick's rule (`State::into_play`), so Leon also walks on after the take screen and a document. E, R, Shift, the triggers and the pad's buttons still wait.
  Windows, chapter 1 (`t/ledge.py`): after the jump 0 units before, about 1550 now, W pressed before E, in the air or after landing; the stick as before.

## 2026-12-28: the player's own buttons (`bindings.rs`, `customize.rs`)

Spec: `design/customize-controls-2026-12-28.md`. From RE4's port, with RE:D's actions, words and looks. Only `red-run` changed: nobody's setup runs again.

- **One place knows the buttons:** `bindings.rs` (20 actions, two places each, for the controller and for keyboard and mouse). `input.rs` asks it what is held, `glyphs.rs` how a button is drawn
  and named. No key of these actions is written anywhere else. X and Y are places on the controller, as before; a Switch prints them the other way round.
- **Equal to the build before when nothing is changed.** The same script on 6 runs of the old and 5 of the new build: the same input lines and number of moving steps. End positions differ
  from run to run in both (up to 103 units old against old, 170 old against new, 202 new against new; the largest from one 28 ms frame that fell on a key press), because turning and walking follow the length of each frame. Leon moves 1 or 2 game steps after a scripted key, in both builds: the main loop
  looks for input every 2 ms, and how that falls against the game's frames is set by the start and shifted by any hiccup. Shuffled on purpose (100 presses a run, `st.py`), quick presses were
  87 of 500 before and 78 of 500 now (p = 0.50). From reading a key to the touch: 18 us before, 20 us now. **Don't judge a delay from a few starts.** F1 pictures compared in five languages on each device.
- **Never stuck:** `Table::check` refuses what menus need; Esc and Start keep the phone; a page action without a button this controller has gets a stand-in (`stands_in`), which the prompts show.
- **The file:** `controls` in `settings.json`, only what isn't the default, by SDL's names. A bad value costs only its own action; unknown names are written back. 1.3.6 ignores the part and keeps it.
- **Aim: Toggle** (`toggle.rs`) watches the game's own `aiming`, because the game also lowers the gun by itself. Off 0.5 s after a press the game didn't follow. The game keeps the gun up through the phone
  and a lost focus, so `input.rs` lowers it when play goes on. Aim with the knife out brings the gun (with Hold the knife stays, as in 1.3.6).
- **The page** (`customize.rs`) has two looks, the title's and the phone's. While it waits, `controls_page` gives the presses to it alone. **Buttons pressed together are one press** (`quiet_page`): otherwise X in the same
  instant as a new button also cleared it. A trigger or stick held before doesn't count until it is let go.
- **Hints** (`tutorial.rs`): with the default buttons the old sentence, letter for letter; else a second form with the name in brackets and no article, which is right in all five languages.
- **F1** (`controls_rows.rs`): with nothing changed the old picture. Else the labels go to the buttons they are on, or for the keyboard a list.
- **Small differences from 1.3.6:** both taps of the double tap must be the same key (W then Up no longer counts); on a keyboard with other letters the pictures show those.
- **Mac and Deck** (hidden runs, simulated input): the page, changed buttons in play, Toggle, never stuck, and walking on after a climb or a jump (6f5b874) pass. Speed as before: 62.5 and 58 fps.
  On the Mac the bars and the page now say "return" and "delete" for Enter and Backspace.
- **Tests on this PC** share one lock with the other ports' sessions (`build/test-scripts/customize-controls/lock.py`).
