# Controls design notes (RE:D)

Decisions the user made about how the port plays on PC, started from RE4's `docs/DESIGN-CONTROLS.md` (the rules every
port follows, 2026-12-07 to 12-11) with RE:D's own decisions added (2026-12-05, 2026-12-12). The user's newest words
win; add each new decision here with its date. Anything visual needs a designer-ui-ux mock the user approves before
it is built (RE:D's approved mocks: `build/review-2026-12-12/mocks`, round 2, game-derived so not in the repo; the
review that led to them: `docs/design/improvements-2026-12-12.md`).

## RE:D's own rules

- **Game state comes from the game's code or memory, never from HUD pictures** (2026-12-05): the touch HUD is
  hidden. Hiding textures for drawing only is fine; reading state from them is not (`gamestate.rs`, `hud.rs`).
- **The touch HUD is hidden for drawing** (2026-12-12, mock 5): pad ring, walk / aim / fire / knife buttons. The game's
  phone icon too (the user, 2026-12-18: "Remove the phone icon al together and leave only the help on the top left"), with
  no [Tab] / (Y) prompt: the game's own "?" (HUD icon sheet cell 128,192) is in that corner, 13, 2, 38 x 38, with [F1] /
  (View) at 32, 50. While the scheme notice's icon is up the "?" is hidden, its key stays. Health, ammo, the message banner and the laser sight stay. Touches still go
  to the hidden buttons' places.
- **The round X (back / close)** in the bottom-left corner is hidden on the title menus and the phone pages; Back is
  on the rail. **The radio keeps its skip icon** (>>) (2026-12-12).
- **Actions rail in the left gutter** (2026-12-12, mock 1) instead of RE4's bottom-left bar: RE:D's content fills the
  bottom strip, its 3:2 screens keep x 0-48 free. x 4, 42 wide (or wider for a long prompt), 5 + 35 n high, bottom
  316 (radio 266), prompt over label, label 16. Order Move, Page, (Adjust), Select, Back / Quit; story, cutscene and
  radio show Next (E / A) and Skip (Esc / B).
- **E is the key shown for select, next, continue, OK and retry** (the user, 2026-12-18: "For general continue action and there
  is no paging element where we use "Q" and "E", make use of "E" instead of "Enter""). Enter is shown where Q / E turn pages: the
  phone's Items, Log and Options and the save lists; E never confirms there. Enter and Space confirm everywhere.
- **The merchant's Buy, Sell and Tune-up lists show E, and no "Page"** (the user, 2026-12-21: "E on all three"; mocks approved):
  they are single lists without pages. Page Up / Page Down and LB / RB still jump three rows, not shown.
- **Title credit** (the user, 2026-12-18): "Recomp by albertoha94" over the game's two lines, in their font and colour, there
  and fading with them (`credit.rs`).
- **Countdown under the health bar** (mock approved by the user, 2026-12-19): the game's own timer at centre (441, 58), 0.66 of
  its size, whether or not the interact prompt is up, so the two never overlap (`countdown.rs`).
- **Scheme notice always top left** (2026-12-12): icon plate 4, 4, 44 x 30, message at 52, 4, on every screen, even
  where it covers a game icon for its 2.5 s. Never moved per screen (it would confuse).
- **Controls picture (F1 / View): the game keeps running behind it** (2026-12-12), like the other ports; the mouse
  stays captured. A full overlay: the game is dimmed (INK 60 %), RE4's approved drawings recoloured, the controller
  kind in use (keyboard and mouse, Xbox, PS5, Switch 2 Pro, Steam Deck). Labels "Use knife", "While aiming -
  Fire/Slash". **Gameplay keys only** (the user, 2026-12-15): keys a screen already shows in its own action bar or under
  its buttons (phone, taking an item, "You Are Dead", menus) do not go on it. The rows "In the phone" and "Taking an
  item" and the line over them are gone. **Centred** (mock approved by the user, 2026-12-15): each drawing moves with its
  labels and lines as one group to the middle of the panel under the title's line; sizes and wording unchanged.
- **Knife: F / LB takes it out, pressing again puts it away, never slashes** (2026-12-12). No hold-to-put-away.
- **Radio: each button has its key and label right under it** (the user, 2026-12-14: "add the actions on the bottom of each
  of the buttons displayed. Move the buttons up to make space"); the Next / Skip rail goes away there. Mock approved
  and built 2026-12-14: buttons at (23, 250) and (457, 250), key and label on a plate under each.
- **Items: Enter / A opens the selected item's actions, and the hand icon is not drawn** (the user, 2026-12-14). The port's
  box is always on the game's own selected row.
- **Items with the mouse** (the user, 2026-12-14): the first click on a row selects it, a click on the selected row opens
  its actions.
- **Take screen** (the user, 2026-12-14: option A of the mock, "2.A"): the buttons are centred low with label and key under
  each, the first glows; the game's right-edge buttons are not drawn. Take E, Use now R, Leave Esc (OK E when the item
  is already taken). Built 2026-12-14.
- **"You Are Dead"** (the user, 2026-12-15: option B, "under the text"): the buttons are centred low as on the take screen,
  Retry at (188, 258) with E (Enter until 2026-12-18), Quit at (292, 258) with Esc; the game's own on the right are not drawn and take no click.
  Built 2026-12-15 (`dead.rs`). Nothing held while dying acts.
- **Load Game, Mercenary, High Scores** (the user, 2026-12-15: "Yes, with Scores", option A): box and bar as the other title
  menus. Picking a save loads it at once; a mouse drag on a save list only scrolls, a plain click loads. "Results": Retry
  (E / A) and the X called Scores (Esc / B), smaller, with a key under each. Built 2026-12-15 (`menus.rs`, `results.rs`).
- **Phone Log, Key Items, notes, Map; message window** (the user, 2026-12-16: "For Note Page keys, Map floor keys and Page counters use
  recommend setting"; "Add the OK button"): keys under a note's round arrows, its page count bottom right (only with more than one page);
  the Map's + and - with "Floor up" / "Floor down" under them, each only where that floor exists, button and plate one thing for the mouse;
  the Map has no box for keys. The message window: a 45 wide tick with a key and "OK". A key, trigger or stick held while the phone opens or
  closes, or that opened a message, does nothing until it is let go. F1 unchanged (gameplay keys only).
- **Merchant, keypad, memo, chapter end, Credits, unlock notices** (the user, 2026-12-16: "Yes, build it"): on the merchant the
  round X and $ / hand stay, with their key under each (layout A); Credits and the notices have the bar only (layout B). Questions
  start on No; $ is hidden where it does nothing; an arrow click moves one row. On the keypad Backspace clears, Esc leaves.
  The memo's Previous, Next and Close are one row at the bottom ("Use the bottom row"): labels under the game's arrow places crossed the
  first line of four-line pages; no page in any language has more than four.
  Built 2026-12-16 (`round.rs`, `shop.rs`, `keypad.rs`, `notes.rs`, `menus.rs`).
- **Recomp settings** (the user, 2026-12-20: "Create a screen like that for this project as well with the same settings, if any
  is missing add it"; mocks approved 2026-12-21 with four decisions):
  - the entry is called **"Recomp settings"**, as in RE4, in Options at the title and in the phone;
  - **layout A**: at the title it takes the place of "Get more" (the App Store's link), which is not drawn and takes no click.
    In the phone it is the second row, and the six rows are 34 high;
  - a **Laser color** row was added for RE:D: red (the game's), blue, green, yellow;
  - the rail says **"Adjust"** for left / right on every row.

  The page looks like the game's own Settings where it opens. Rows: Full screen, Graphics, Sharpness, Laser color, Overall
  volume, Reset to defaults. No Frame rate row (the game already draws 60 a second). Mouse Speed stays in the game's Settings,
  and Reset doesn't touch it. What is set outside the game (command line, RecompLauncher, options.txt) wins: its row is dimmed,
  says where it was set, and the box skips it. F1 unchanged (gameplay keys only). Built 2026-12-21 (`settings_ui.rs`).
- **Customize controls** (the user, 2026-12-28: "Approve the design"; spec `design/customize-controls-2026-12-28.md`):
  - "Controls" stands beside "Reset to defaults" on Recomp settings and opens the page, in the look of where it is opened. One tab for all controllers, one for keyboard and mouse.
  - Two places for each action. A button in use swaps without asking; a line says what moved. Default and Clear work on the box; the last row resets the tab, with a question.
  - In play and in menus are two groups: a button may be in both. Fixed: Esc and Start for the phone, the menus' arrows, Select and Back.
  - Aim is Hold or Toggle, for each tab. Toggle ends with the second press and whenever the game lowers the gun, and never comes back by itself.
  - Timed circles use and show the player's move keys. The double tap and the stick's flick back always work and have no row.
  - Letters are those printed on the player's keyboard (Z Q S D on a French one), on every prompt and picture.
  - While a new button is waited for, the presses go to the page only. Buttons pressed together are one press.
  - With no button for a page, LB / RB (Q / E) or the next free one does it, and the prompts show that one: nobody gets stuck.
- **The controls picture follows every gameplay key** (the user, 2026-12-14: "New keys are being added so remember to update the
  controllers screen ... always consider the controllers screen when adding new keys"): whoever adds, moves or removes a
  key updates it in the same change, for keyboard and mouse and every controller kind (`tools/controls-art/gen_red.py`),
  with the on-screen hints and this page, and checks a screenshot of each for overlaps. The work isn't done without it.
  Every labelled button has its own line from that button on the drawing to its own label; no line touches another label's
  glyph or crosses another button (2026-12-15). The generator prints both checks: `crossings` and `touching` must be empty.

## Rules for every port (from RE4)

1. **Pointer in gameplay:** hidden and captured all through play while the window has the focus. Released at once
   on focus loss / Alt+Tab, menus, the phone; taken again when play resumes with the focus. RE:D: focus loss in
   gameplay opens the phone (the game's pause).
2. **Mouse aiming:** hold the right button; aim moves in proportion to the mouse, the same at any frame rate.
3. **Menus fade** in and out, never pop (the quit dialog fades 0.2 s).
4. **Select / back:** A / E / Enter / Space / left click select (E not where Q / E turn pages); B / Esc / Backspace / right click go back; on the title
   Back becomes Quit through the "Quit game?" dialog (opens on No; B / Esc / Backspace / right click = No; a right
   click never opens it).
5. **Actions rail:** only what works on the current screen, for the device used last (RE:D: the rail above).
6. **Keyboard and mouse:** W A S D move, mouse aims and fires. RE:D: Shift + A / D dodge and Shift + W / S step while
   aiming, Shift + S turns around walking (table below). Esc opens the phone, the game's pause, in gameplay as Tab does
   (the user, 2026-12-20).
7. **Controller menus:** held D-pad / left stick repeats after 0.22 s, then every 0.055 s. The pointer is hidden
   when a screen opens with the controller and shows once the right stick moves it (420 points/s at full tilt, from
   the focused button's right end). The pointer takes the selection box only while it moves.
8. **The selection box starts on the first enabled entry, and greyed entries are never selectable** (the user,
   2026-12-13): keys, D-pad, stick and mouse hover skip them. The state comes from game code, not from pictures:
   RE:D reads the same save-manager fields the game's setup functions test (`screens::Cond`, STATUS.md issue 9),
   so with no save the title starts on NEW GAME and with one on CONTINUE. Right click is Back in every menu.
9. **Menu screens have the port's own pointer** in place of the OS cursor (the user, 2026-12-14: "we need a pointer to
   replace the mouse of the game in the menu screens"; replaces "the OS cursor is the only pointer" of 2026-12-12):
   shown when the mouse moves, hidden by keys / D-pad and with a controller until the right stick moves it, never in
   gameplay. No arrow on menu rows. Approved as option A (18 points) and built 2026-12-14. Also over the black bars
   (a click there does nothing), on the take screen, the radio and any other screen that waits; hidden after 2 s of rest
   on the story pages; a screen opened from gameplay starts without it. Not in gameplay, climbs, under F1, or on movies.
10. **Per-device prompts:** the rail, prompts, scheme icon and controls picture follow the device that sent the last
    input: keyboard and mouse, Xbox, PS5, Switch or Steam Deck (USB ids: Sony 054c, Nintendo 057e, Valve 28de:1205;
    `RED_DEVICE=xbox|ps5|switch|deck` forces one in tests).
11. **No touch buttons left on PC** (see RE:D's HUD rule above).
12. **Hot-plug:** a controller connected at any time works at once; unplugging shows "Control disconnected".
13. **Controller parity:** whatever the keyboard / mouse can do, the controller can too.

## Layout

The defaults. The player may change everything in play, the page buttons and the floors (Customize controls, above).

| Action | Keyboard / mouse | Xbox | PS5 | Switch | Steam Deck |
|---|---|---|---|---|---|
| Move / turn (aim while aiming) | W A S D, arrows | left stick | left stick | left stick | left stick |
| Turn around (walking, one press; S S and the stick flicked back also turn, not drawn on F1) | Shift + S | D-pad down | D-pad down | D-pad down | D-pad down |
| Aiming - Dodge left / right (one step per press) | Shift + A / D | D-pad left / right | the same | the same | the same |
| Aiming - Step forward / back (one step per press) | Shift + W / S | D-pad up / down | the same | the same | the same |
| Aim (hold) | right button | LT | L2 | ZL | L2 |
| Fire / slash (knife out) | left button, Space | RT | R2 | ZR | R2 |
| Knife out / away (never slashes) | F | LB | L1 | L | L1 |
| Reload | R | X | Square | Y (left) | X |
| Interact (door, ladder, edge, window...; when the game shows its action icon, with the key / button beside it) | E | A | Cross | A | A |
| Phone (open and close; the game's pause) | Tab, Esc (Esc closes the controls picture first when it is up) | Y, Menu | Triangle, Options | X (top), Plus | Y, Menu |
| Phone pages | Q / E | LB / RB | L1 / R1 | L / R | L1 / R1 |
| Phone close | Tab, Esc, right click | B, Y, Menu | Circle, Triangle, Options | B, X, Plus | B, Y |
| Phone, Items / Log / Key Items: move | Up, Down, W, S, wheel, the small arrows | D-pad, left stick | the same | the same | the same |
| Phone, Log: read | Enter, Space, click on the selected row | A | Cross | A | A |
| Phone, a note: previous, next page / close | Left, Right, A, D, Q, E, click on the arrows / Esc, right click | D-pad, stick, LB / RB; B | D-pad, stick, L1 / R1; Circle | D-pad, stick, L / R; B | D-pad, stick, L1 / R1; B |
| Phone, Map: move (hold) / floor up, down | arrows, W A S D, mouse drag / + (=), - and the numpad's, click on the buttons | D-pad, left stick / RT, LT | the same / R2, L2 | the same / ZR, ZL | the same / R2, L2 |
| Taking an item: take / use now / leave | E, Enter / R / Esc, right click | A / X / B | Cross / Square / Circle | A / Y / B | A / X / B |
| The case is full: OK / Items (the phone, on Items) | E, Enter, Space, Esc, Backspace, right click / Tab | A, B / Y, Menu | Cross, Circle / Triangle, Options | A, B / X (top), Plus | A, B / Y, Menu |
| "You Are Dead": retry / quit (to the title) | E, Enter, Space / Esc, Backspace, right click | A / B | Cross / Circle | A / B | A / B |
| Save lists (Load Game): five rows up / down | Q / E, Page Up / Page Down; wheel and drag scroll | LB / RB | L1 / R1 | L / R | L1 / R1 |
| "Results" (Mercenary): retry / scores | E, Enter, Space / Esc, Backspace, right click | A / B | Cross / Circle | A / B | A / B |
| Merchant: move / a page / buy, sell, tune up, select / back | arrows, W S, wheel / Page Up, Page Down (lists: three rows, not shown) / E, Enter, Space / Esc, Backspace, right click | D-pad, stick / LB RB / A / B | D-pad, stick / L1 R1 / Cross / Circle | D-pad, stick / L R / A / B | D-pad, stick / LB RB / A / B |
| Security keypad: move / press / clear / leave | arrows; digits (both rows, * and #) type / E, Enter, Space / Backspace / Esc, right click | D-pad, stick / A / X / B | D-pad, stick / Cross / Square / Circle | D-pad, stick / A / Y (left) / B | D-pad, stick / A / X / B |
| Memo (buttons in one row at the bottom): previous, next page / close (what walks, A D and the stick, does nothing: the user, 2026-12-27) | Q, E, Left, Right / Esc, Backspace, right click | LB RB, D-pad / B | L1 R1, D-pad / Circle | L R, D-pad / B | L1 R1, D-pad / B |
| Chapter end, unlock notices: continue | E, Enter, Space | A | Cross | A | A |
| Message window in a level: OK | E, Enter, Space, Esc, right click, click on the button | A, B | Cross, Circle | A, B | A, B |
| Credits: skip | Esc, Backspace, right click | B | Circle | B | B |
| Controls picture | F1 (Esc closes) | View (B closes) | Create | Minus | View |
| Menus: select / back | E (not where it pages), Enter, Space, left click / Esc, Backspace, right click | A / B | Cross / Circle | A / B | A / B |
| Settings: a slider a level down / up | Left / Right, A / D; mouse drag | D-pad, left stick | D-pad, left stick | D-pad, left stick | D-pad, left stick |
| Recomp settings: change / flip the switch, press Reset / back to Options | Left / Right, A / D, click, wheel, slider drag / E, Enter, Space / Esc, Backspace, right click, a click outside the rows (Tab closes the phone) | D-pad, left stick / A / B (Y, Menu close the phone) | the same / Cross / Circle (Triangle, Options) | the same / A / B (X, Plus) | the same / A / B (Y, Menu) |
| Story, cutscene, radio | E, Enter, Space next, Esc skip | A / B | Cross / Circle | A / B | A / B |
| (nothing) | | B in gameplay | Circle | B | B |

The interact prompt (mock 7, approved 2026-12-13): the game's own icon centred low (240, 258) with one line
"label [key]" under it, labels on, "Struggle" for the grab, the faint dark disc kept; the right-edge icon is
hidden for drawing, its touch spot stays. Labels come from the game's action id (STATUS.md, Interact).

Interact owns the game's action icon: it shares the aim / fire touch spot, so while the icon is offered aim and
fire send no touch there (an aim held then takes effect once the icon has gone). An aim press held back
plays the game's error sound (`ui_dud`) once per press. Only E / A act (the user,
2026-12-13).

**Reload** (the user, 2026-12-14: "add a command like in RE4 recomp so that i can reload with a button"): the game
itself expects a shake. R / the left face button, as in RE4. Nothing under the controls picture, in menus, with a full
clip or with the knife out; one press, one reload.

**Take** (the user, 2026-12-14): whenever the prompt shows, E / A take the item, and the prompt fades as used only then.

**Mouse aim is even both ways** (the user, 2026-12-14) and looks up and down with the knife too.

E is Select in menus except where Q / E turn pages (the phone's pages, the save lists).

## Testing a controls change

- A new action goes into `bindings.rs`, the page, the prompts and the picture (`controls_rows.rs`) in one change. No prompt names a key itself: it asks `glyphs.rs`.
- Update the F1 picture with the key (rule above). Every device: keyboard / mouse, and each controller (or `RED_DEVICE=...`); check the rail, prompts, scheme icon
  and the F1 / View picture.
- Focus loss / Alt+Tab in gameplay: the phone opens, the pointer is free; back in play it is captured again.
- Test runs: `--hidden --mute` (the window never shows, the mouse is never captured or moved), `--frames` so the
  run ends by itself, one instance at a time (a hidden run opens no real controller unless `--controller=N` is given), a copy of `build\home` (`--home=`). Scripted input: `--key=F1-F2:NAME`
  (`Unfocus`, `MouseRightClick`, `Hover:x,y`, `Click:x,y`, `Pad:a`, `Axis:rightx=0.8`, ...). `RED_INPUTLOG=1`,
  `RED_HUDLOG=1`.
