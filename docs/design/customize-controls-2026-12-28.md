# Customize controls (RE:D)

2026-12-28. **Approved by the user on 2026-12-28**, with both sets of mocks (`build/review-2026-12-28/customize-controls/mocks/`,
`overview-1.png` and `overview-2.png`). Built the same day. Decided: "Controls" stands beside "Reset to defaults" (mock 1); all three
questions of part 10 are a yes. Where the mocks differ from this text (sizes, places, short names), **the mocks win**.

**Goal.** The player can change the buttons of the controller and the keys of the keyboard and mouse, and choose Aim
Hold or Toggle. Every prompt, hint and controls picture shows the player's own buttons at once. With nothing changed, the
game plays and looks as version 1.3.6.

**Source.** RE4's feature, `Recomp.RE4\docs\HANDOFF-CUSTOMIZE-CONTROLS.md` and `docs\DESIGN-REMAPPING.md`
(its section 14, "as built", wins). The user's six decisions there hold here and are not asked again:

1. "The toggles" are both: every prompt follows, and Aim is Hold or Toggle.
2. Keyboard and mouse can be changed too.
3. One set for all controllers, one for keyboard and mouse.
4. A used button swaps without asking; a line says what moved.
5. The keyboard's picture becomes a centred list once a key used in play was changed.
6. The Steam Deck's L4, L5, R4 and R5 can be chosen; the picture shows them only when they have an action.

None of the six is impossible in RE:D. What is different is in part 8.

---

## 1. The actions

Every action has two places, a main one and a second one. **C** = can be changed. **F** = fixed.
On a controller, X means the left face button and Y the top one, by place: on a Switch controller they are printed Y and X.
A and B go by their printed letter. This is how RE:D already works, in play and in menus.

### In play

| Action (file name) | Keyboard and mouse | Xbox | PS5 | Switch | Deck | |
|---|---|---|---|---|---|---|
| Move forward (`move_forward`) | W, Up | stick | stick | stick | stick | C keys; see "Move with" |
| Move back (`move_back`) | S, Down | stick | stick | stick | stick | C keys |
| Turn left (`move_left`) | A, Left | stick | stick | stick | stick | C keys |
| Turn right (`move_right`) | D, Right | stick | stick | stick | stick | C keys |
| Move with (`move`) | none | left stick | left stick | left stick | left stick | C: left or right stick |
| Aim (`aim`) | right mouse | LT | L2 | ZL | L2 | C |
| Aim mode (`aim_mode`) | Hold | Hold | Hold | Hold | Hold | C: Hold / Toggle |
| Fire / slash (`fire`) | left mouse, Space | RT | R2 | ZR | R2 | C |
| Interact, kick, Struggle (`interact`) | E | A | Cross | A | A | C |
| Use knife (`knife`) | F | LB | L1 | L | L1 | C |
| Reload (`reload`) | R | X | Square | Y | X | C |
| Phone (`phone`) | Tab | Y | Triangle | X | Y | C, first place |
| Phone, second place | Esc | Start | Options | Plus | Menu | **F**: always opens the phone |
| Step / dodge, hold (`step_hold`) | L Shift, R Shift | none | none | none | none | C, keyboard only |
| Turn around / step back (`turn_around`) | none (Shift + S) | D-pad down | same | same | same | C |
| Step forward (`step_forward`) | none (Shift + W) | D-pad up | same | same | same | C |
| Dodge left (`dodge_left`) | none (Shift + A) | D-pad left | same | same | same | C |
| Dodge right (`dodge_right`) | none (Shift + D) | D-pad right | same | same | same | C |
| Controls picture (`controls_picture`) | F1 | View | Create | Minus | View | C |

Details:

- **Shift.** Held together with the *main* key of a move, it steps, dodges or turns, as today. The second key (the
  arrows) keeps walking with Shift held, as today. If a move has only one key, that key counts as the main one.
- **Own keys for steps.** The four step actions have no key of their own on the keyboard, but can be given one (as RE4).
- **Double tap** (Down or S twice within 0.3 s) and the **stick flick** back always turn Leon around. They have no row: they
  follow Move back and the stick that moves Leon. Both taps must be the same key.
- **Move with.** The other stick then has four directions that can be chosen for actions in play. By default none is.
- **Mouse movement aims.** Fixed. It works while the aim was started from the keyboard or mouse, or with the knife out.
- **Deck's right trackpad aims** while the player's Aim is on, or with the knife out. Fixed. Its click and the left
  trackpad's press can't be chosen on the Deck.
- **Free today**, so ready to be chosen: Q, the middle and side mouse buttons, the wheel, B, RB, L3, R3, the PS5 touchpad's click, the
  other stick, paddles. B then does its action in play and stays Back in menus.

### In menus

| Action (file name) | Keyboard | Controller | |
|---|---|---|---|
| Previous page (`previous_page`) | Q, PageUp | LB | C |
| Next page (`next_page`) | E, PageDown | RB | C |
| Map: floor up (`floor_up`) | the key printed + | RT | C |
| Map: floor down (`floor_down`) | the key printed - | LT | C |
| Directions | arrows, W A S D | D-pad, left stick | **F** |
| Select / OK / next | E, Enter, Space, left click | A | **F** |
| Back / close / skip | Esc, Backspace, right click | B | **F** |
| Pointer | mouse, wheel | right stick, A; Deck right trackpad | **F** |
| Close the phone | the player's Phone key, Esc on a phone page | the player's Phone button, B, Start | follows Phone |

Fixed because the page itself is reached with them (part 3). The two floor defaults go by the printed sign and also count
the numpad, as today; a key the player chooses goes by its place.

### Screens over the level

| Screen | What works |
|---|---|
| Take | Take: the fixed Select, **and** the player's Interact. Use now: the player's **Reload**. Leave: the fixed Back |
| Case full | OK: fixed. Items: the player's **Phone** |
| Memo | pages: the player's page keys, and Left / Right. Close: fixed Back. A / D and the stick never turn a page (user, 2026-12-27) |
| Note in the phone | pages: the player's page keys, and all the fixed directions. A / D and the stick do turn pages here in 1.3.6, because the game is paused; this stays as it is |
| Merchant | choose, back: fixed. Three rows at once: PageUp / PageDown (fixed, not shown), and the player's page buttons on a controller |
| Keypad | digits, Select, Clear (Backspace / X), Leave: all **F**, all on its own bar |
| Radio, story, message, results, dead | **F**: Select, Back |
| Movie | any key or button, as today |
| Save lists, achievements | five rows: the player's page keys |
| Recomp settings, quit question | **F** |
| Full screen | Alt + Enter, Option + Return: **F** |

One button can't do two things on such a screen. The order is: fixed menu control, then the screen's own action (Use, Items), then
Interact. If all of Reload's buttons are fixed in menus, R / X does Use. If Phone's first place is, Tab / Y does Items. If the
result is already taken by Use, Interact doesn't take: E / A does. The prompt always shows what really works.

**Timed circles.** They are part of play, so they follow the move keys: the circle shows the player's main key for that
direction and both places work. An arrow key works too unless the player gave it another direction. W A S D don't work by
themselves once they were changed (with E S D F, S would mean both left and down). Controllers: D-pad and the stick that moves Leon, fixed. Clicking the
circle still works. (Question 1.)

**Select and paging.** Unchanged rule: on a screen with page keys, E never confirms; Enter does and is shown. This
stays so when the player moves Next page off E. One rule, nothing to relearn.

---

## 2. Where the code names a key or button

All in `tools\red-run\src\`. Line numbers are of commit 6f5b874. "Follows" = must ask the bindings;
"fixed" = stays, but should use one shared list of fixed controls.

**`input.rs`**

| Place | |
|---|---|
| header text | rewrite |
| `walk_key` 629, `direction` 638 | follows; menus use a fixed version |
| `page_keys` 663 | follows, with the stand-ins of part 3 |
| `confirm_keys` 672 | fixed |
| `dodge_action` 680, `dodge_key` 693, `shift_down` 704 | follows |
| `mouse_aiming` 709 | "the aim is on from keyboard and mouse", not "right button held" |
| `down` 715, `pressed` 720, `presses_done` 621 | follows |
| `interact_press` 735, `reload_button` 755, `reload_press` 761, `phone_buttons` 768 | follows |
| `gameplay` 795-1051 (aim 811-912, knife 947, fire 970, Esc 1032, Tab 1038, F1 / View 1043, B 1048) | follows; Esc, Start and closing the picture with Esc / B fixed; Aim mode is new |
| `into_play`, `all_stale` 595-614 | follows: a held move key goes on after a climb (6f5b874) |
| `take_screen` 1111 | Interact and Reload follow |
| `round_screen` 1288-1345 | page keys follow, the rest fixed |
| `typed` 1366, `bar_screen` 1422 | fixed |
| `qte_scene` 1445-1486 | follows |
| `case_keys` 1559 | Items follows Phone |
| `dead_keys` 1572, `menu_dir` 1589, `turn_dir` 1600 | fixed |
| `floor_keys` 1692, `map_way` 1702 | floors follow, directions fixed |
| `menu` 2002, 2043, 2086, 2121, 2143, 2176 | page and phone keys follow |
| `achievements_page` 2258 | page keys follow |
| `recomp_page` 2400-2464, `quit_dialog` 2546 | fixed; the new page is opened here |
| `gameplay_ui` 2636 ("?" and its key), `interact_key` 2685 | follows |
| `pump` 2708-2771, 2885, 3052 | follows; also takes new button and mouse events |
| focus loss 2975, unplug 3005 | ends a toggled aim |
| scripted keys 478 | `K::from_name` stops the program at some names: use RE4's `key_named` |

**Drawing**

| File | |
|---|---|
| `actions.rs`: `Device::pill` 68, `Confirm::key` 146, `Act::prompt` 202, `Pad` 224, `pad_prompt` 461, `keycap`, `key_w`, `key_text`, `rail`, `row` | prompts take a button from the bindings; new glyphs |
| `take.rs` 218-224, 255 (`Low.key` is a fixed text), 418 | Take, Use follow; radio fixed |
| `casefull.rs` 84-91 | Items follows; the plates' widths follow the glyph |
| `dead.rs` 36, `results.rs` 44, 141 | fixed |
| `round.rs` 96-109 | page keys follow |
| `pda.rs` 226-242, 253 | floors and pages follow |
| `qte.rs` `PLACES` 53, `plate` 203 | follows |
| `keypad.rs`, `shop.rs`, `notes.rs`, `gfx.rs` `story_row` | fixed; notes' Previous / Next follow through `round.rs` |
| `tutorial.rs` `name` 71, `say` 104, `made` 122, `ALL` 293-501 | follows (part 6) |
| `controls.rs`, `controls_art.rs` | follows (part 6) |
| `labels.rs` | new words; "Aim (hold)" and "Aim (hold L2)" get Toggle forms |
| `settings_ui.rs` | the way to the page; Alt+Enter text fixed |
| `uikit.rs` 654 | fixed |

**Devices:** `window.rs` 286-329 must also pass the middle and side mouse buttons, and 348 the paddles and the touchpad's click
(the Deck's trackpad presses stay dropped). `steam_kbm.rs` knows left, right, middle and the wheel: check that the clicks Steam makes
from the trackpads are still dropped once side buttons come in. `trackpad.rs` (`by_mouse`) and `quickturn.rs` (`DoubleTap`, `Flick`) follow
the bindings. `notice.rs`: a middle or side click also counts as "keyboard and mouse used last".

**Not code:** `tools\controls-art\gen_red.py` (positions of every button), README "Controls",
`docs\DESIGN-CONTROLS.md`, `docs\STATUS.md`.

**Must not change:** red-analyze, red-prepare's output, `rc_runtime.c`, `rc_cpu.h`, `BUILD`. An update must not make setup run again.

---

## 3. Clashes, swaps, refusals, and never stuck

**Two groups**, in play and in menus. The same button may be in both. Inside one group a button has one action. **No pair
shares** in RE:D: there is no scope zoom, and the map has no second set of actions. This is simpler than RE4.

**Swap.** Setting a button that another action of the group has gives that action the old button of this place. If it can't
take it (wheel for a held action, a menu control) or there was none, its place becomes empty. Setting an action's own other button
changes the two places round. A line names every action that moved or lost its last button.

**Refused** (nothing changes, the page goes on waiting, the line says why; no error sound, as in all menus):

| Input | Where | Line |
|---|---|---|
| Guide / PS / Home / Steam, Share, Alt, Windows / Cmd, Caps Lock, Print Screen, media keys, keys with no name | everywhere | "That one belongs to the system." |
| the fixed menu controls: arrows, W A S D, Enter, Space, Backspace, left / right mouse; A, B, D-pad, other stick | rows in menus | "Menus need that one." |
| the wheel | the four moves, Aim (both modes), Fire, Step / dodge | "The wheel can't be held." |
| the wheel | rows in menus | "Menus need that one." (it scrolls lists) |
| the stick that moves Leon | everywhere | "That stick moves Leon." |
| Deck: left trackpad's press | everywhere | "That one belongs to the system." |
| Deck: R3 | rows in menus | "Menus need that one." (Steam sends the trackpad's click as R3 there) |
| a button of the other tab's device | everywhere | ignored, no line |
| Esc / Start | everywhere | not refused: they cancel |

E may be chosen for rows in menus: it is Next page today, and E doesn't confirm on those screens.

**The way to the page always works.** From inside a level it is: phone, turn to Options, Recomp settings, Controls.

- Esc and Start always open the phone in play. Their place is locked and shown dimmed on the page.
- Previous / Next page with no button that *this* controller has get a stand-in, the first one free in menus: LB, LT, X, L3 / RB, RT,
  View, Y; keyboard Q, PageUp, F2, F4 / E, PageDown, F3, F5. The prompts show the stand-in, and so does the page's line. Y comes last
  because it closes the phone by default. A page button always wins over the player's Phone button inside the phone; B, Esc and Start still close it.
- An example: Next page was put on R4 of the Deck. With an Xbox controller, RB turns the page and is shown.

| One device only, inside a level | Phone | Options | Recomp settings, Controls | Change, leave |
|---|---|---|---|---|
| Keyboard, no mouse | Esc | page keys or stand-in | arrows, E or Enter | Enter; Esc |
| Mouse, no keyboard | none, as today: play needs keys | arrows of the phone's header | click | click, right click |
| Any controller | Start | page buttons or stand-in | D-pad, A | A; B |
| Deck, Steam's Gaming Mode | Menu | same | same | same |

States where Esc or Start doesn't open the phone today (cutscene, radio, take screen, keypad, memo, grab, timed circles, dead) are left
with fixed controls, or end by themselves. A grab or circle with no button can end in death; the dead screen is fixed. So every state leads back to
play or the title. At the title no page keys are needed at all.

An action may be left with no button. Then its prompt shows only the word, with no key; the page shows a dash and one line says so.
Interact with no button is allowed: the page can still be reached.

---

## 4. The page

**Way in.** In Recomp settings (title and phone), the last line holds two buttons: **Controls** on the left, **Reset to defaults** on the right.
Six rows already fill the page, so there is no room for a seventh. The words "Customize controls" don't fit half a line in the
game's font (24 high), so the button says "Controls", a word the port already has in all five languages. Up / Down reach the line,
Left / Right change between the two, a click works. The box starts where it does today. Reset to defaults in Recomp settings
does **not** touch the buttons; its line of help says so.

**Tabs.** "Controller" and "Keyboard and mouse". The page opens on the tab of the device used last. Using the other device doesn't change the tab.
With no controller the first tab still opens and can be read; choosing a row there says "Connect a controller first."

**Rows.** In the order of the tables in part 1: in play, a small heading "In menus", the four menu rows, then "Reset these buttons".
Controller 17 rows, keyboard 21, plus that last one. Each has a name, a main and a second place; "Move with" and "Aim mode" are choices with
arrows. A row not at its default has a small mark before its name.

**Layout** (points, 480 x 320; to be settled by the mock):

| | Title | Phone |
|---|---|---|
| Look | the logo, yellow heading "CONTROLS" at the middle y 76.4, white rows | teal, the phone's header and life bar stay |
| Tabs | y 90-108, x 54-426, two halves | y 62-80 |
| Rows | first middle 124, step 27, 6 in sight | first middle 97, step 27, 7 in sight |
| Row box | x 54-426 | x 50-430 |
| Name | from x 62, room to 242 | from x 57 |
| Places | 246-330 and 334-418 | same |
| Scroll bar | x 422-425, only when needed | same |
| Line of text | y 288, x 62-431, up to two lines of 12 | y 290 |

Names use the port's label font at 14, 12 at the least; the game's font is too tall for this many rows. The heading uses
the game's font. The rail stays in the left gutter, where it always is.

**The rail** (bottom left, only what works on this row, for the device used last):

| Order | Keyboard | Controller | When |
|---|---|---|---|
| Move | arrows | D-pad | always |
| Adjust | Left / Right | D-pad | on a choice |
| Set | Enter | A | on a place |
| Clear | Delete | X (Switch Y) | on a place that has a button |
| Default | R | Y (Switch X) | on a row that was changed |
| Page | Q E | LB RB | always |
| Back | Esc | B | always |

Six at most: 5 + 35 x 6 = 215 high, which fits. These controls are **fixed on this page**, whatever the player has changed. Space, W A S D
and Backspace also work as in other menus. On a MacBook the key "delete" is Backspace: there it clears, never goes back, and Clear shows
"delete". Tab does nothing here. Start closes the phone, as on the other pages. Y doesn't close the phone here (it is Default).

**Mouse.** Hover moves the box; click a place to set it; a small x on the place clears it; a round arrow at the row's end puts it back;
click a tab; the wheel and the scroll bar scroll; right click goes back. A click outside does nothing here (today it leaves
Recomp settings), so that a missed click doesn't end the page.

**Setting a button**

1. The place glows and shows "Press a button" / "Press a key". The page behind gets a dark veil. The rail shows only Back, with Esc
   and Start.
2. Everything held is let go first: buttons up, sticks under 40 %, triggers under 25 %. The press that opened it never counts.
3. The first new press counts: a button, a trigger from half, the other stick from 60 %, a key, a mouse button, a wheel notch. B, A, Enter, right
   click and the like are chosen here, not obeyed.
4. After 5 s without a press, or Esc / Start, it closes and nothing changes. Focus loss, an unplugged controller and screens that open by themselves
   close it too.
5. The line says what happened. The new button must be let go before the page listens again.
6. The change works and is saved at once.

**Messages** (one line, replaced by the next; it stays till the box moves):

- "Reload: [RB]. Use knife moved to [X]."
- "Reload: [RB]. Use knife has no button now."
- "Aim is now on [LB]."
- "While it has none, [LB] does it: the way here must stay."
- "Not on this controller: [LB] does it too."
- "Could not save the settings." (as Recomp settings does today)

**Reset these buttons** asks first, for this tab only, in the port's quit question's look: "Reset the controller's buttons?" / "Reset the keyboard and
mouse?", box on **No**. After Yes the box goes to the first row. Aim mode and Move with are reset too.

**Sounds.** The game's own move, select and back sounds, as in Recomp settings. A button was set: select. Cancelled: back. Refused: silent, the
line is enough. **Fades:** 0.2 s, as between the other pages; never blank. **Pointer:** the port's own, as in every menu.

**Way back.** To Recomp settings, box on "Controls".

---

## 5. Aim: Hold or Toggle

Each set has its own mode. Hold is today's behaviour and changes nothing.

**Toggle:** a press starts the aim, the next press ends it (Leon lowers the gun at once).

| What happens | Toggled aim |
|---|---|
| Aim pressed while the action icon is shown and Leon isn't aiming | the dull sound once, as today. If the button is still held when the icon has gone, the aim starts and stays on. If it was let go, nothing starts later by itself |
| The icon comes up while aiming | stays on; the button of the icon works as in Hold |
| Use knife | ends the aim, knife out |
| Aim pressed with the knife out | knife away, aim on |
| Fire, Reload, steps, dodges | stays on |
| A hit lowers the gun | off |
| A grab, timed circles | off |
| Turn around | needs the gun down, as today |
| Phone, take screen, memo, keypad, merchant, radio, cutscene, climb, drop, door, death, new level | off |
| Focus loss, controller unplugged, the bindings or the mode changed | off |
| The other device's Aim | takes over: that device's mode counts from now |
| 0.5 s after the press the game still isn't aiming | off |

It never comes back by itself. **New code needed:** today the port holds the aim until the button goes up, even after the game lowers the gun;
Toggle has to see the game's own state go from aiming to not aiming (`gamestate::aiming`).

The mouse moves the aim only when the keyboard and mouse started it, or the knife is out; the Deck's right trackpad also with the controller's aim.
The mouse's speed is the same at 30 and 60 fps, as today.

---

## 6. Prompts, hints and pictures

**One place knows the buttons.** Every prompt asks the bindings for "the action's button on this device". Order: main place, second
place, stand-in. It shows one this controller has.

**Glyphs that are new:** L3, R3, stick directions, B and RB in play, L4 L5 R4 R5, P1-P4 for other paddles, touchpad click, middle and side mouse, wheel up / down,
numpad keys, any key.

**Names of keys.** One letter: what is printed on it in the player's keyboard layout. Long names are shortened: PgUp, PgDn, Bksp, Ins, Del;
numpad "Num 4"; "L Shift", "R Shift" (just "Shift" when both places are the default). No two keys may have the same name. A keycap is at most 40 wide
in the rail, 78 on the page; text goes down to 9, then the short form is used. On a Mac: delete, return, option, cmd. Signs the font lacks
are drawn (RE4's `marks.rs`). Key names are not translated, as today.

**Printed letters on French keyboards.** RE:D reads keys by place but always shows W A S D, also where the board prints Z Q S D. Once the page names
keys by print, the pictures and prompts must do the same or they would disagree. Proposal: they all show the printed letter. The drawing
stays, only its letters change. US, UK, German, Italian and Spanish boards look as before. (Question 3.)

**"?" top left in play:** the icon stays in place and shows the player's Controls picture button. With none, the icon isn't drawn.
**Scheme notice:** unchanged, fixed top left.

**Prompts that touch the game.** The action icon's key is 32 x 32 points at most, next to the icon; a long key name must not cover the icon or the life bar. Check it in the build with
"Num Enter", "PgDn" and "R4".

### Tutorial hints

- Nothing changed for the actions in a hint: today's sentence, letter for letter.
- Changed: the same sentence with the name in square brackets and **no article**, so it is right in every language: "To open a door, press
  [Num 4]", "appuyez sur [Num 4]", "premi [Num 4]", "drücke [Num 4]", "pulsa [Num 4]". Hints that name moves as fixed text (W or S, left stick, Shift + S, D-pad down)
  need slots for this second form.
- Mouse: [Left mouse], [Right mouse], [Middle mouse], [Mouse 4], [Mouse 5], [Wheel up], [Wheel down]; translations below.
- PS5 shapes are words here: [Cross], [Square], [Triangle], [Circle].
- Toggle: "hold {aim}" becomes "press {aim}".
- No button: [none]. French says the player's move keys once they were changed; until then the arrows, as today.
- The made texts are kept by text, language and device: add the bindings' version. Never change or free a text that was given to the game; limit
  growth by making a text only when its hint is needed. Under 200 letters, only letters the game's font has; a key whose letter it lacks uses the
  US name of its place.
- A hint on screen changes at once. The aim hint also ends by turning the aim with the mouse, as today, in both modes.

### The controls picture (F1 / View)

- **Nothing changed: the same picture, point for point.**
- **Controller, something changed:** the same drawing; each action's label goes to the button it is on now, with its own line, no crossings, none touching another glyph. Buttons
  with no action have no row. New rows are possible for RB, B, L3, R3, the other stick, touchpad and paddles.
  The three D-pad rows stay grouped only while they are the default.
- When there are too many rows for the panel, the last says "More: Recomp settings". The panel is 400 x 282; how many fit is measured in the mock
  (RE4: 6 to 8 on a side).
- **Deck back buttons:** labels only for those with an action. The drawing shows the front, so they are four small pills at the grips.
- **Toggle:** "Aim" in place of "Aim (hold)". Deck trackpad: "Aim (hold L2)" names the player's button, "Aim" with Toggle.
- **Keyboard and mouse, a key in play changed:** a list, centred in the panel, between y 62 and 306, keys to the left of the middle and names to the right. 12 rows, step 19:
  Move / aim, Aim (hold), While aiming - Aim (mouse), Fire / slash, Interact, Use knife, Reload, Phone, Controls, Turn around, Aiming - Dodge, Aiming - Step.
  The last three show [Shift] + [S] and so on, then their own keys. Both places are shown. A change of a menu key alone, or of Aim mode alone, keeps the picture.
- Menu keys are never on it (the user, 2026-12-15).
- It still closes with Esc / B and the button that opened it. If B has an action in play, B only closes the picture while it is open.

### Words

New words. **(?)** = I'm not sure of it; none has been read by a native speaker. The widest must fit in the rail's 44 points at 12.

| English | French | Italian | German | Spanish |
|---|---|---|---|---|
| CONTROLS (heading) | TOUCHES | COMANDI | STEUERUNG | CONTROLES |
| Move forward | Avancer | Avanti | Vorwärts | Avanzar |
| Move back | Reculer | Indietro | Rückwärts | Retroceder |
| Turn left | Tourner à gauche | Gira a sinistra | Links drehen | Girar a la izquierda |
| Turn right | Tourner à droite | Gira a destra | Rechts drehen | Girar a la derecha |
| Move with | Se déplacer avec | Muovi con | Bewegen mit | Moverse con |
| Left stick / Right stick | Stick gauche / Stick droit | Levetta sinistra / destra | Linker / Rechter Stick | Stick izquierdo / derecho |
| Aim | Viser | Mira | Zielen | Apuntar |
| Aim mode | Mode de visée | Modalità mira | Zielmodus | Modo de apuntar |
| Hold | Maintenir | Tieni | Halten | Mantener |
| Toggle | Basculer (?) | Premi (?) | Umschalten | Alternar |
| Fire / slash | Tirer / couper | Spara / taglia | Feuer / Hieb | Disparar / cortar |
| Step / dodge (hold) | Pas / esquive (maintenir) | Passo / schivata (tieni) | Schritt / Ausweichen (halten) | Paso / esquiva (mantener) |
| Turn around / step back | Demi-tour / reculer | Voltati / passo indietro | Umdrehen / Schritt zurück | Media vuelta / paso atrás |
| Aiming - Step forward | En visée : avancer | In mira: avanti | Beim Zielen: vor | Al apuntar: avanzar |
| Aiming - Dodge left | En visée : esquive gauche | In mira: schiva a sinistra | Beim Zielen: links ausweichen | Al apuntar: esquivar izquierda |
| Aiming - Dodge right | En visée : esquive droite | In mira: schiva a destra | Beim Zielen: rechts ausweichen | Al apuntar: esquivar derecha |
| Controls picture | Image des touches | Schema dei comandi | Steuerungsbild (?) | Imagen de controles |
| In menus | Dans les menus | Nei menu | In Menüs | En los menús |
| Previous page / Next page | Page précédente / suivante | Pagina precedente / successiva | Vorige / Nächste Seite | Página anterior / siguiente |
| Map: floor up / down | Carte : étage + / - | Mappa: piano su / giù | Karte: Etage hoch / runter | Mapa: subir / bajar piso |
| Reset these buttons | Réinitialiser ces touches | Ripristina questi tasti | Diese Tasten zurücksetzen | Restablecer estos botones |
| Set (rail) | Choisir | Imposta | Belegen | Asignar |
| Default (rail) | Défaut | Predef. (?) | Original (?) | Inicial (?) |
| Press a button | Appuyez sur un bouton | Premi un pulsante | Taste drücken | Pulsa un botón |
| Press a key | Appuyez sur une touche | Premi un tasto | Taste drücken | Pulsa una tecla |
| {a} moved to {b}. | {a} : maintenant {b}. | {a}: ora {b}. | {a}: jetzt {b}. | {a}: ahora {b}. |
| {a} has no button now. | {a} : plus de touche. | {a}: nessun tasto. | {a}: keine Taste mehr. | {a}: sin botón. |
| {a} is now on {b}. | {a} : {b}. | {a}: {b}. | {a}: {b}. | {a}: {b}. |
| While it has none, {b} does it: the way here must stay. | Sans touche, {b} la remplace : l'accès à cette page doit rester. | Senza tasto, lo fa {b}: questa pagina deve restare raggiungibile. | Ohne Taste übernimmt {b}: Diese Seite muss erreichbar bleiben. | Sin botón, lo hace {b}: esta página debe seguir accesible. |
| Not on this controller: {b} does it too. | Absent de cette manette : {b} marche aussi. | Non su questo controller: funziona anche {b}. | Nicht an diesem Controller: {b} geht auch. | No está en este mando: {b} también vale. |
| That one belongs to the system. | Réservé au système. | Riservato al sistema. | Vom System belegt. | Reservado al sistema. |
| Menus need that one. | Les menus en ont besoin. | Serve nei menu. | Wird in Menüs gebraucht. | Los menús lo necesitan. |
| The wheel can't be held. | La molette ne peut pas être maintenue. | La rotellina non si può tenere premuta. | Das Mausrad kann man nicht halten. | La rueda no se puede mantener. |
| That stick moves Leon. | Ce stick déplace Leon. | Questa levetta muove Leon. | Dieser Stick bewegt Leon. | Ese stick mueve a Leon. |
| Connect a controller first. | Branchez d'abord une manette. | Collega prima un controller. | Schließe zuerst einen Controller an. | Conecta antes un mando. |
| Reset the controller's buttons? | Réinitialiser la manette ? | Ripristinare il controller? | Controller zurücksetzen? | ¿Restablecer el mando? |
| Reset the keyboard and mouse? | Réinitialiser clavier et souris ? | Ripristinare tastiera e mouse? | Tastatur und Maus zurücksetzen? | ¿Restablecer teclado y ratón? |
| More: Recomp settings | Suite : Options Recomp | Altro: Opzioni Recomp | Mehr: Recomp-Optionen | Más: Ajustes Recomp |
| Buttons are reset on the Controls page. | Les touches se réinitialisent dans Touches. | I comandi si ripristinano in Comandi. | Tasten setzt du unter Steuerung zurück. | Los botones se restablecen en Controles. |
| [none] | [aucune] | [nessuno] | [keine] | [ninguno] |
| [Left / Right / Middle mouse] | [Clic gauche / droit / molette] | [Mouse sinistro / destro / centrale] | [Maus links / rechts / Mitte] | [Ratón izquierdo / derecho / central] |
| [Wheel up / down] | [Molette haut / bas] | [Rotellina su / giù] | [Mausrad hoch / runter] | [Rueda arriba / abajo] |

Interact, Use knife, Reload, Phone, Clear, Page, Back, Yes, No, Controller and Keyboard and mouse are already there and stay. The reset question
is wider than the quit question's panel (220) in some languages: smaller letters down to 14, then a wider panel. The game's font has no `=`, `&` or `|`.

---

## 7. The file

In `settings.json`, beside the others. Only what isn't the default is written; with nothing changed there is no `controls` at all.

```json
"controls": {
  "controller": { "aim_mode": "toggle", "move": "right_stick", "reload": ["right_shoulder", null] },
  "keyboard":   { "interact": ["G", "MouseMiddle"], "next_page": [null, "PageDown"] }
}
```

- An action has one or two places; one given means the second is empty. `null` = no button. Phone's second place is ignored if written.
- Keys: SDL's names of the place, not the printed letter. Mouse: `MouseLeft`, `MouseRight`, `MouseMiddle`, `MouseSide1`, `MouseSide2`, `WheelUp`, `WheelDown`. Controller: SDL's
  names, `left_trigger`, `right_trigger`, `other_stick_up` / `_down` / `_left` / `_right`. X and Y are places. The names are those RE4 uses.
- The floors' defaults (by printed sign) have no name in the file; they are simply not written.
- **A bad value:** that action keeps its default, the rest is read. **A clash in the file:** what the file says wins over a default, then the first in the page's order; the other's place is empty.
  **A value that would be refused on the page** counts as bad. **Unknown names** are kept and written back. `controls` not an object: all defaults, and it is left alone until the player changes something.
- **Older versions:** 1.3.6 and before ignore `controls` and keep it (there is a test for unknown objects). **Files of today** have no `controls`: the defaults.
- **A later version adds an action** whose default button the player has already used: the player's choice wins and the new action starts with none; the page shows a dash.
- Written as the other settings: after 1 s, by a second file and a rename. No start options of RecompLauncher.
- Saves are not touched.

---

## 8. Carried over, new, and the order of work

**From RE4** (`Recomp.RE4\tools\re4-run\src\`, not committed there yet: take them when that session is done, and copy, never edit):

| File | Here |
|---|---|
| `bindings.rs` | nearly as it is: other actions, no `shares`, `printed` for both groups, floors by sign, other stand-ins |
| `glyphs.rs`, `marks.rs` | RE:D's palette, sizes and font |
| `customize.rs` | the logic (`Page`, `Wait`, `Got`, `input`) as it is; drawing new |
| `controls_rows.rs` | needs RE:D's spots, 400 x 282 panel and widths of five languages |

**New in RE:D:** two looks of the page, all words in five languages, hints with key names in the sentence, timed circles, "Controls" beside Reset, map floors by printed
sign, take screen and case-full rules, Toggle seen from the game's own state.

**What in RE4's design doesn't fit:**

- No scope zoom, Ashley, or Use / Combine keys: those rows and both sharing rules go.
- RE4's page is only in English and has a wide bar at the bottom. RE:D's rail is 44 wide, so "Cancel" becomes the existing "Back" and the lines go beside the rail.
- In RE4's menus X and Y go by their print; in RE:D by place, already today.
- RE4's Y is Default on its page; in RE:D's phone Y closes the phone, so it must be switched off on this page.
- RE4's list has a row for the page. RE:D's settings have no room for one.

**Order**

1. Bindings and tests; input and prompts ask them; nothing can be changed yet. **STOP: equal to the old build.** With the old and the new build and the same scripted input: input
   logs the same; pictures of every prompt, every F1 picture on five devices in five languages, and all tutorial texts the same. Don't go on before this.
2. `RED_BIND` and the file. Every prompt follows. Middle, side, wheel, paddles, touchpad.
3. Aim Toggle.
4. Hints, F1 pictures, keyboard list.
5. The page, after its mocks are approved.
6. README, DESIGN-CONTROLS, STATUS.

For tests, as RE4: `RED_BIND="controller.reload=b;keyboard.reload=G"`, `RED_BIND_AT="1500:keyboard.aim_mode=toggle"`, `RED_KEYS` (a keyboard layout), `RED_MAC_KEYS=1`.
They don't write the player's file.

### Tests

**By program (Windows, in the background, hidden, muted, one at a time, on a copy of the saves):**

1. Step 1's comparison, again on the finished build.
2. Each action on each kind of button, in play; each default button then does nothing or its new action.
3. Random changes, 100,000 of them: no button twice in a group, Phone keeps Esc / Start, a page button always works, the file reads back the same.
4. Bad files: every kind in part 7. 1.3.6 opens a new file and keeps it; the new build opens an old one.
5. Never stuck: for each device alone, inside a level, everything cleared: reach the page, reset, play on. Also with page buttons on R4 / L4 and then another controller.
6. Setting: hold A while it opens; held trigger; cancel by Esc, Start, 5 s, focus loss, unplug; each refusal; swap; swap that leaves none.
7. Toggle: each row of part 5's table.
8. Walk with a changed move key held through a climb and a jump (6f5b874), and with Shift; double tap; flick with the right stick.
9. Take screen with Reload on Space, Interact on R and Reload on E, Interact on B. Case full with Phone on Enter. Map with floors changed. Memo: page keys turn, A / D and the stick don't. Note in the phone: both turn, as in 1.3.6.
10. Timed circles with E S D F and with arrows as main keys.
11. All words in five languages, on both looks, longest key names: nothing cut, nothing overlapping, nothing under 12 except the small notes.
12. All hints with changed keys: under 200 letters, all letters in the font, changes at once.
13. 30 and 60 fps. Recording: grabs differ while the picture moves.
14. The error sound isn't heard anywhere on the page.

**Mac:** built and started; delete clears and doesn't go back; Esc goes back; option / cmd refused; names of keys; a key held during Option + Return.
**Deck:** L4, L5, R4, R5 in Gaming Mode; trackpad clicks don't set mouse buttons; R3 rule in menus; the right trackpad aims with Aim on another button and with Toggle; the picture with 0 and 4 back buttons.
**No real picture yet**, so look at them in the build: grab with a changed key, case full, timed circles with long names, chapter results, radio.

**Only a person can check:** how Toggle feels; whether swaps are understood; paddles, touchpad and side buttons on real devices; a real PS5 and Switch controller; the Deck's back buttons as Steam sends them (Steam Input may keep them for itself: then
they must be given in Steam's own settings); a French keyboard; the four translations.

---

## 9. Mocks for designer-ui-ux

From real screenshots of 1.3.6 (`build\review-2026-12-26\labels-built\`, `build\release-shots-1.3.6\plain\`). RE4's approved mocks for the states: `Recomp.RE4\build\mock\remapping\overview.png`.
Result in `build\review-2026-12-28\customize-controls\mocks\`, with one overview.

| # | What | Languages, devices |
|---|---|---|
| 1 | Recomp settings with "Controls" beside Reset: box on each; title and phone | five |
| 1b | the other way: seven closer rows, with "Customize controls" on its own row | English, Spanish |
| 2 | Controller tab, top of the list, title | English: Xbox, PS5, Switch, Deck; the other four: Xbox |
| 3 | Same in the phone | English, German |
| 4 | Keyboard and mouse tab, top and end of the list ("In menus", reset) | five |
| 5 | Waiting for a press, both tabs | English, French |
| 6 | After a swap; no button left; refused; stand-in line | English, German |
| 7 | Row changed, box on it, full rail; box on Aim mode | five (rail's width) |
| 8 | Mouse: hover, x and round arrow, scroll bar | English |
| 9 | Long keys on the page: Num Enter, PgDn, R Shift, side button, other stick, L4 | English |
| 10 | Reset question, box on No, both looks | five |
| 11 | MacBook: "delete" for Clear | English |
| 12 | F1 pictures with changes: a few, and everything moved with "More: Recomp settings" | Xbox, PS5, Switch, Deck with 0, 2 and 4 back buttons; German for the worst case |
| 13 | F1 keyboard list; the drawing with French letters | five; French |
| 14 | In play: "?" and the action icon with a letter, a long key and R4; a timed circle; take screen; case full | English, German for the last two |
| 15 | The new glyphs, all on one sheet, at real size and four times | |

---

## 10. Questions for the user

1. **Timed circles.** Should they follow your own move keys and show them?
   *I recommend yes:* they come up in the middle of play, when your hands are on those keys.
2. **S twice, and flicking the stick back, to turn around.** Should they always stay on, without a row on the page?
   *I recommend yes:* they follow whatever you use to move back, and the page stays shorter. An on / off choice could come later.
3. **French keyboards.** Today the game shows W A S D there although the keys say Z Q S D. Should all prompts and the picture show what is printed on the keys?
   *I recommend yes:* the page has to, and the rest would disagree with it. It is the only thing that looks different with nothing changed, and only on such keyboards.

The place and name of the button ("Controls" beside Reset, or "Customize controls" on its own row) is chosen with mocks 1 and 1b. I recommend 1.

## Rules followed

The user's design rules 1-17. Nothing here breaks one. One to watch: on this page Y is Default and not "close the phone" as on the phone's other pages; the rail says so.
