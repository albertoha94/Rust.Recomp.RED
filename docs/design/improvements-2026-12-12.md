# RE:D on PC: play and feel review, 2026-12-12

Written by game-designer from `docs/STATUS.md`, `docs/DEVELOPMENT.md`, `docs/HANDOFF-FROM-REVS.md`, the shared UI
handoff (`~/.claude/ui/UI-HANDOFF.md`), RE4's `docs/DESIGN-CONTROLS.md` (the decisions the user made for every port
on 2026-12-10/11) and the port code as it is today (`tools/red-run/src/input.rs`, `screens.rs`, `gamestate.rs`,
`actions.rs`, `controls.rs`, `window.rs`). Nothing here has been played by hand; each item says what to check.

Standing user decision for this port: the touch controls (pad ring, HUD buttons) will be hidden, so **the game's
state is never read from HUD pictures** (hooked game code or memory only). Hiding them by texture is fine; reading
state from them is not.

Who does what: **dev** = dev-recomp (code), **ui** = designer-ui-ux (mocks / assets). Anything visual needs a ui mock
the user approves before dev builds it. Size: S = under a day, M = one to three days, L = more, or research first.

## Where it stands (short)

Works well already: state from game code (gameplay, aiming, screens), captured mouse in gameplay, keys / mouse /
controller drive the game's own HUD buttons, the selection box on the known screens, the actions bar, the scheme
notice, the F1 / View controls picture, Alt+Enter full screen, stale keys ignored across mode changes, everything
released on focus loss.

What breaks the user's rules today (numbers are the design rules in RE4's `DESIGN-CONTROLS.md`):

| Rule | Today in RE:D | Where |
|---|---|---|
| 1 Pointer | Focus loss releases it, but the next pass `gameplay()` calls `set_relative(active)` again with no focus check, so it can be re-captured while another window is in front. Alt+Tab leaves the game running (enemies keep attacking). | `input.rs` `gameplay`, `Input::Focus` |
| 2 Mouse aim | The mouse's **speed** tilts the virtual pad, clamped at `MOUSE_FULL_SPEED` 120 points/s; the game only has a slow and a fast turn, so aim is not proportional to how far the mouse moves (a flick saturates, slow moves step). The game's own aim speed / invert options (if Settings has them) are not known: Settings has no table yet. | `input.rs` `direction` |
| 4 Back / Quit | B / Esc on the title **quits at once**, no confirm dialog. Right click does nothing in menus (should go back). | `input.rs` `menu` |
| 5 Actions bar | Order is Select, Back/Quit, Page; no Move. Should be Move, Change (Page), Select, Back/Quit. | `input.rs` `menu` |
| 7 Controller menus | Repeat 0.4 s / 0.15 s (rule: 0.22 s / 0.055 s). The port's pointer is always drawn, also when the controller is in use; no right-stick pointer. | `input.rs` `NAV_*`, `menu` |
| Controller layout (2026-12-10) | Knife on **B**, and B / F pressed again **slash**. The user's layout for every port: knife on LB (L1 / L), pressed again puts it away, never slashes; RT / left click / Space slash; B does nothing in gameplay. | `input.rs` `gameplay` |
| 10 Per-device prompts | Xbox glyphs only; no PS5 / Switch detection, no Switch Y/X swap for the phone. | `actions.rs`, `controls.rs` |
| 11 No touch buttons left | All iOS buttons still drawn (known, planned). | HUD |
| Handoff 3 Backtrack | The game's round back icon is still drawn (the bar starts at x 52 to stay clear of it). | `actions.rs` `LEFT` |

## Round 1 (recommended): six items

### R1-1. Pointer and focus: never trapped, Alt+Tab pauses (P1, S, dev)

Rules 1, 4. Screens: gameplay, phone.

- Capture only when **in gameplay and the window has focus** (track focus in `State`; `set_relative(active &&
  focused)`). On focus loss release at once (already), and do not take it again until focus returns *and* play is
  running.
- **Alt+Tab / focus loss in gameplay opens the phone** (tap `PHONE_BUTTON`, the game's own pause): the player comes
  back to a paused game with the pointer free, B / Esc resumes. Only in gameplay; not during a story / radio screen
  (already waiting for input). If the phone is already open, do nothing.
- When focus comes back in gameplay (e.g. the phone could not open): capture again on the first pass with focus.
- Controls picture (F1 / View) up in gameplay: the game keeps running, so the pointer stays captured (it is a
  read-only panel with no clicks). Flag for the user: rule 1 says "any popup" releases it; I read the picture as
  part of play. **User to confirm.**
- Test: windowed and full screen; Alt+Tab while walking, aiming, with the knife out, mid-fire (nothing stays
  held, phone open on return, pointer visible on the desktop meanwhile); click another window and back; Win key;
  a focus loss during the phone (pointer free, no extra tap).

### R1-2. Menu rules pass (P1, M, dev + ui for the dialog)

Rules 4, 5, 7, 9. Screens: title, difficulty, options, extras, phone pages, story, radio.

- **Quit confirm on the title:** B / Esc / Backspace on the title opens "Quit game?" (No / Yes, focus on No),
  over a dimmed title; A / Enter / left click choose, B / Esc / right click = No. Yes closes the game. Reuse RE:M3D's
  approved dialog (mock `6_quit`) recoloured with RE:D's palette: **ui** makes the RE:D version for approval first.
  The dialog fades in / out (0.2 s). Sounds: the game's own select / cancel sounds (dev finds them in the sound
  bank; the menu taps already play them). Right click never opens Quit (RE:M3D, 2026-12-09).
- **Right click = back** in menus (presses the screen's `back` button, same as Esc). Left click keeps touching
  where it lands.
- **Repeat timings** 0.22 s then 0.055 s (D-pad, arrows, W A S D, left stick).
- **Pointer vs controller:** a screen opened with the controller draws no pointer; it shows when the mouse moves
  or the right stick moves it (420 points/s full tilt, from the focused button's centre; A presses at the box).
  Hover moves the box only while the pointer moves; a D-pad choice stands with the pointer over another button.
- **Actions bar order:** Move (arrows / D-pad, only where there are 2+ buttons), Page (Q / E, LB / RB), Select,
  Back / Quit. Story / radio: Next, Skip.
- Test: each screen with keyboard, mouse, controller; quit dialog by every device incl. right click (must not
  open); the bar switching device mid-screen.

### R1-3. Controller and keyboard layout to the cross-port decisions (P1, S, dev; ui for the picture)

Follows the user's 2026-12-10 layout (knife on the left shoulder everywhere, B idle in gameplay, parity).
Screens: gameplay, phone, controls picture.

| Action | Keyboard / mouse | Xbox | PS5 | Switch |
|---|---|---|---|---|
| Knife out / away (toggle) | F | LB | L1 | L |
| Slash (knife out) | left click, Space | RT | R2 | ZR |
| Aim (hold) / fire | right / left click, Space fires | LT / RT | L2 / R2 | ZL / ZR |
| Phone (open **and close**) | Tab | Y, Start / Menu | Triangle, Options | **X**, Plus |
| Phone pages | Q / E | LB / RB | L1 / R1 | L / R |
| Phone close | Tab, Esc, right click | B, Y, Start | Circle, Triangle, Options | B, X, Plus |
| Controls picture | F1 | View | Create | Minus |
| (nothing) | | B in gameplay | Circle | B |

- Knife: the shoulder / F pressed again puts it away and never slashes (RE4 rule). **User to decide:** keep RE:D's
  current extra "hold F / the shoulder and release puts it away" or drop it (I recommend dropping it: one rule
  across ports).
- In the phone, E stops being Select (Enter / Space / left click / A) so Q / E can page, as RE4. Tab closes the
  phone instead of paging, so Tab is a clean toggle.
- The controls picture and the bar change with it: **ui** updates the F1 / View picture rows (mock), dev the bar.
- Test: knife on each device, slash, put away, switch to aiming with the knife out; phone open / page / close.

### R1-4. Mouse aim proportional to distance (P1, M, dev)

Rule 2. Screens: gameplay (aiming, knife).

- Goal: moving the mouse N counts turns the aim by the same angle every time, at any speed and any frame rate.
- Way 1 (preferred, research first): find the player's aim yaw / pitch in memory (the function that reads the pad
  while aiming; `NOT_AIMING` 0xe4b00 is a neighbour) and add the mouse's motion to it directly, scaled by the
  game's step time. RE:M3D did this (`getAimVector`); lessons there: confirm which code copy runs with a call-count
  probe, never drop motion the game did not read this step.
- Way 2 (fallback, no memory writes): measure the game's slow and fast turn rates (deg / step), keep the mouse's
  motion as a debt, and hold the pad at fast (then slow for the remainder) for exactly the number of game steps
  that pays it off. Angle is then proportional to distance; speed only changes how soon it arrives.
- Sensitivity: one scale constant now, later a launcher setting (P2-5). The game's own aim speed / invert options
  apply if Settings has them (needs its table: R1-5).
- Vertical: RE:D aims up / down with the pad's y; the same debt applies.
- Test: 30 and 60 game steps if both occur; equal total mouse moves at slow and fast speed give the same angle
  (`--key=…:MouseMove`, screenshots); the knife's aim; let go mid-turn (stops, no drift).

### R1-5. Screens without a table, and the phone's item list (P1, M, dev)

Rule 4 (every screen has one select / back), playability. Screens: options' Settings and Language, extras'
Mercenary / High scores / About, title's Load Game, the phone's Options sub-screens and the game's confirm dialogs
(End game, Quit game, Delete Save Data, Delete High Scores), Game Over / Continue, any save prompt.

- Same method as now: one hooked function per screen (`DEVELOPMENT.md`, "Finding a screen's function"), a table in
  `screens.rs`, back button, focus start (on dialogs: the safe answer, e.g. No / Cancel).
- **Phone items with more than two items:** Up / Down past the edge scrolls the list one row (fake drag, as RE4's
  `queue_scroll`), the wheel flicks it, the box stays on the same spot. Today items 3+ cannot be reached without a
  mouse drag: this blocks healing / weapon changes on keyboard and controller.
- Settings: record which options RE:D has (aim speed, invert, sound, ...) for R1-4 and P2-5.
- Test: each screen by every device; a phone list of 5+ items (play until picked up).

### R1-6. Hide the touch HUD: mock now, code next round (P1, ui now, dev M later)

Rule 11 (no touch buttons left on PC). Screens: gameplay.

- **ui** mocks gameplay without the pad ring, the aim / walk / knife buttons and the phone icon; keeps health,
  ammo, the crosshair and anything the game shows that is information, not a button. Places the "?" help with
  F1 / View (today at 30, 74 under the phone icon), and checks the scheme notice plate no longer overlaps the
  phone icon (top left). Optional in the mock: a small Tab / Y phone prompt where the phone icon was.
- dev later: hide those draws by texture hash / sheet area (drawing only; the touch areas stay and are tapped as
  now; state still comes from game code). List the hashes in `tools/textures.txt`-style data.
- Test later: every gameplay situation (aiming, knife, damage, low ammo, phone open) with no button left.

## The rest

### P1

| # | What and why | Size | Who | Screens |
|---|---|---|---|---|
| P1-7 | **Hide the touch HUD (code)** after R1-6's mock is approved. | M | dev | gameplay |
| P1-8 | **Engine cutscenes and in-game messages:** check what keys do during engine-rendered cutscenes and any in-level message / pickup text (not "story" screens): skip and next must work by every device, with a bar. Today `in_gameplay` is false and no screen matches, so nothing may respond. | S-M | dev | cutscenes, messages |

### P2

| # | What and why | Size | Who | Screens |
|---|---|---|---|---|
| P2-1 | **Per-device prompts and hot-plug (rules 10, 12):** PS5 / Switch glyphs and controls pictures by USB vendor (054c / 057e), `RED_DEVICE` to force; Switch printed X = phone. Port RE4's art (`controls_art.rs`). Check "Control disconnected" and hot-plug on the title, menus and gameplay. | M | dev, ui check | all |
| P2-2 | **Right stick aims while aiming** (parity with the mouse, rule 13): same proportional path as R1-4. Left stick keeps working. | S | dev | gameplay |
| P2-3 | **Phone extras:** wheel zooms the map and scrolls lists; map pan by right stick / arrows if the map drags; LT / RT zoom on the controller (parity). | S-M | dev | phone map, items, log |
| P2-4 | **Backtrack (handoff 3):** hide the game's round back / skip icon (keep its button), move the bar to the corner (x 4). | S-M | ui mock, dev | all menus, radio |
| P2-5 | **Port options in RecompLauncher** (as RE4, 2026-12-11), not an in-game menu: mouse sensitivity, invert Y (if the game has none), volume 0-100, render scale, Graphics (AI-upscaled / Original). Runner flags `--mouse-sens=`, `--invert-y`, `--volume=`. | M | dev | launcher |
| P2-6 | **Movies** (known issue 1): the intro and story movies are skipped; a decoder brings story back. Not a controls item but the biggest gap a player will notice. | L | dev | movies |
| P2-7 | **Game font for the port's text:** labels use Arial (GDI); the handoff uses the game's font so the bar and dialogs read as the game. Check single letters in keycaps. | M | dev, ui check | all port UI |
| P2-8 | **Rule 3 check:** walk every transition (title → difficulty → story → radio → gameplay → phone and back) for pops or blank frames, including the port's own bar / box appearing a frame early or late. | S | dev | all |

### P3

| # | What and why | Size | Who | Screens |
|---|---|---|---|---|
| P3-1 | **Rebinding:** a keys file read by the runner, edited from the launcher. Not worth an in-game screen. | L | dev, ui (launcher) | launcher |
| P3-2 | **Black bars on 16:9:** the picture is 3:2 with side bars; a dark frame or blurred edge art instead of flat black, or a widescreen hack if the engine's projection allows. | M-L | ui mock, dev | all |
| P3-3 | **Rumble:** short pulses on firing and on damage (needs a damage signal from game code). | M | dev | gameplay |
| P3-4 | **Shift + W A S D (rule 6):** check whether RE:D lets the player step while aiming; if not, note rule 6 as not applicable here. Also check for a quick turn. | S | dev | gameplay |
| P3-5 | **Weapon keys 1-4** to equip weapons without the phone, if the equip call can be found. | L | dev | gameplay |
| P3-6 | F11 as a second full-screen key; remember window / full screen between runs. | S | dev | window |
| P3-7 | **Done 2026-12-20.** Remove the ReVS / RE4 leftovers (`font.rs`, `--player`, `--gk-peer`, split-screen stubs in `window.rs`). | S | dev | none |

## Gaps to add to STATUS.md's known issues

1. Focus regain can re-capture the mouse with another window in front (`set_relative` not gated on focus).
2. Alt+Tab does not pause: the game keeps running.
3. Title: B / Esc quits with no confirm; right click does nothing in menus.
4. Phone items: items 3+ cannot be reached by keys / controller (listed partly under issue 3).
5. Screens with no table also include Load Game, Game Over / Continue, the game's confirm dialogs, Mercenary mode;
   engine cutscenes and in-level messages not checked for skip / next.
6. Mouse aim is speed-based, not distance-based (rule 2); the game's aim speed / invert options unknown.
7. Controller layout differs from the cross-port decision (knife on B, B / F again slash).
8. Menu repeat timings, pointer drawn with the controller, actions bar order differ from rules 5 and 7.
9. Xbox glyphs only; Switch / PS5 untested.
10. Mercenary mode controls: not checked at all.

## Notes for the user

- Decisions needed: R1-1 (does the F1 / View picture count as a popup that frees the pointer?), R1-3 (drop the
  hold-to-put-away knife?).
- No `docs/DESIGN-CONTROLS.md` exists for RE:D yet; I suggest creating it from RE4's, with this port's decisions
  (touch HUD hidden, no HUD-based state) added as they are made.
