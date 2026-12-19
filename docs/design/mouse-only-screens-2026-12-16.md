# Screens that still need the mouse: how they work now (2026-12-16)

## Resume here (updated 2026-12-16 10:55): built, waiting for the independent test

**State:** everything is built and in `target\release\red-run.exe` (10:10 build, sha256 559ce7cc5880b514...; the exe before: `build\review-2026-12-14\mouse-only\red-run-before.exe`).

**Files changed** (`tools\red-run\src\`): new `round.rs`, `shop.rs`, `keypad.rs`, `notes.rs`; edited `actions.rs`, `screens.rs`, `menus.rs`,
`gamestate.rs`, `hud.rs`, `gfx.rs`, `input.rs`, `main.rs`. The source before: `build\review-2026-12-14\mouse-only\tools\src_before\`.
Docs: STATUS.md, DEVELOPMENT.md (last section), DESIGN-CONTROLS.md. Sheets: `after\index.md`.

**Test exe:** `build\review-2026-12-14\mouse-only\tools\probe.exe` (a4556849...; this exact source plus the test commands of
`probe_patch\`). `probe_clean.exe` with `RED_CLEAN=1` draws no port labels or round buttons (same source plus
that one line).

**Memo layout, decided** (the user, 2026-12-16: "Use the bottom row"): option B. Previous centre (45, 250), plate 17.4,276,55.2,40; Next centre
(381, 250), plate 360,276,42,40; Close (435, 250) as before. Consts `PREV`, `NEXT`, `CLOSE` in `notes.rs`; clicks follow them.

**Passed** on probe builds of 02:08-02:34 (54 unit tests pass on the present source):
- Merchant: keyboard, pad, mouse; held keys; empty list; No / Esc change nothing; grenade $250 and +1 item; one upgrade $180; right
  click that leaves doesn't aim; old button places dead.
- Memo, keypad: keyboard, pad, mouse; wrong and right code; Esc and clicks after the code do nothing, the screen closes by itself.
- Credits, both notices: only their keys and the bar. Fix (a), the empty Story row.
- Chapter end: pictures and one click on Continue only.
- 09:30-09:46: selling (one at a time, list shrinks, box stays), buying until out of stock, no money, upgrading to the top ($ goes away), messages
  (Esc only); every amount and item checked. Fix (b): the box is on the picked stage from the first frame. Spanish memos.

- Bottom memo row, chapter end keys, radio (alone and after the merchant), selling the weapon in hand; pads and German pictures.

- Regression (`reg4.sh`, 10:08-10:25): Load Game (both kinds), new game, options, extras, Results, take, use, death, aim: as with the build before.

- All languages and pads, case full, chapter end into the next level. On the final exe (`reg5.out`, `q19.out`, `q22.out`): merchant, keypad, radio, fixes (a)
  and (b), Load Game, save lists, Results, Use, death. Memo, chapter end, Credits and the notices can't be forced there: test build only.

**Memo text** (47 pages a language; points; `tools\memo_measures.txt`):

| Language | Most lines | Top - bottom of the longest | Pages with 4 lines |
|---|---|---|---|
| en | 4 | 115.0 - 205.3 | 4 (two in memo 35, titled "NOT USED") |
| de | 4 | 115.0 - 205.0 | 4 |
| fr | 4 | 115.9 - 203.0 | 1 |
| it | 4 | 115.3 - 205.0 | 2 |
| es | 4 | 115.0 - 203.0 | 1 |

Memo 35's 11 pages are empty in de, fr, it and es. No page has five lines. Clean pictures: `after\memo_long\`;
`after\memo_label_touches_text_en.png` shows the labels on the text.

**Scripts:** all in `build\review-2026-12-14\mouse-only\tools\` (copy of the session's scratch folder; pictures in `a\`, homes in `homes\`:
put `play2` and `mh` beside the scripts). They have the scratch path written in them:
a temporary folder of that session; if that folder is gone, copy `tools\` there or replace the path, and
make `o\` and `menus\`. `bash bg.sh q10` runs one script on a hidden, muted game and logs to `o\q10.out`; `chain4.sh` runs all that is left
in order; `pbk2.sh` builds the test exe (it needs the source copy `pb\`, a project copy with Cargo files: make it again if it is gone).
A script that fails leaves its game up: `echo quit >> o/k.ctl`. Languages: 0 en, 1 fr, 2 it, 3 de, 4 es. Use 3-frame clicks.

**Next:** the independent test (Windows, then Mac and Deck), started by the main session.

Facts for a mock. Nothing here is built, and nothing here is a proposal. Found with `target\release\red-run.exe` of
2026-12-15 22:16 plus a test-only copy of it outside the project that can call a game function. Pictures:
`build\review-2026-12-14\mouse-only\before\` (list: `..\index.md`).

Positions are points of the game's 480 x 320 picture (x 4 at 1920 x 1080, less the black bars: the picture is 1620 x 1080
from x = 150, so 3.375 pixels a point).

## Status

| Screen | Mapped | Languages |
|---|---|---|
| Credits | yes | not taken (names) |
| Unlock notices (2) | yes | all 5 |
| Merchant: menu, Buy, Sell, Tune-up, weapon page, questions, messages | yes | all 5 |
| Chapter end | yes | all 5 |
| Demo over | yes: cannot come up in this version | all 5 |
| Memo (new, not in the list asked for) | yes | all 5 |
| Security keypad (new) | yes | all 5 |

## Credits

- **Is**: frontend state 0x1f, handler 0xa8710. Rolls by itself; ends by itself after about 3590 frames (60 s).
- **Touch**: the round X at (24, 295) = the game's "Skip". Nothing else.
- **Port keys now**: F1, Tab, Space, Esc, Enter, right click: nothing. Up / Down / Left / Right: only the "can't" sound.
  It cannot be left with the keyboard.
- **Reached**: the last level's script calls GameComplete (0x999f0). It saves, notes the unlocks and sets byte +0x20 of the
  game state manager, `*(0x238d4c)`; the title then opens on the Credits.
  No menu entry leads to it. Forced by writing state 0x1f.
- **Leaves to**: "Mercenary mode unlocked" on a first completion (byte +0x58 of the same object), else "carried over".

## Unlock notices

- **Are**: states 0x20 (handler 0xd1418, Mercenary mode) and 0x21 (0xd1390, items carried over).
- **Touch**: only the round X at (24, 295), which here means **Continue**. Counts from at most 12 frames after opening.
- **Port keys now**: none works (F1, Tab, Space, Esc, Enter, pad A, pad B, right click).
- **Order**: Credits, (Mercenary), carried over, the score page of the finished game (a screen the port already has).
  Nothing is saved or chosen on them.

## Merchant

State 8 of the game state manager, opened by the merchant in a level (action 0xa0428). Its pages are states of one object;
each has its own handler, so the page can be told from the game's own state:

| State | Page | Handler |
|---|---|---|
| 0 | Menu | 0xd1644 |
| 1 / 2 / 3 | Buy / Sell / Tune-up (weapon list) | 0xceb10 / 0xd17ec / 0xd60e4 |
| 4 | Tune-up, one weapon | 0xda00c |
| 5 / 6 / 7 | Question: buy / sell / upgrade | 0xda72a |
| 8 - 0xc | Message: no room / no money / no money to upgrade / out of stock / equipped | 0xda79c |

### Touch

| Where | What |
|---|---|
| Menu rows, x 49 - 431, y 128 / 168 / 208, 40 high | open Buy / Sell / Tune-up at once |
| List rows, x 49 - 431, three in sight from y 69, 40 high | select only; the description and the right button appear |
| Drag on a list | scrolls it; the selection ends on a row in sight |
| The small up / down arrows over and under a list | drawings only. A click on the lower one selected the row hidden under it (the 4th) without scrolling, as on the phone's Items before its fix |
| Weapon page rows, y 60 / 100 / 140 (no scroll) | select; shows level, value and description |
| Right round button (455, 295): $ (Buy, Sell, weapon page), hand (Tune-up) | opens the question, or the weapon's page |
| Left round X (24, 295) | back one page; on the menu: leave the merchant, play goes on |
| Question: Yes about y 140, No about y 180, x 60 - 420 | act at once. The $ button is drawn here too and does nothing |
| Message | only the X closes it. The $ button is drawn and does nothing |

### Behaviour

- **Nothing is bought, sold or upgraded without the Yes / No question.** Yes takes the money at once; the save files did
  not change (checked after leaving the shop too).
- Input counts at once (a click about 5 frames after opening was taken), so a double click can go on into the next page.
- Nothing is selected when Buy, Sell or a weapon page opens, so there is no right button. Tune-up opens with the weapon in
  hand selected.
- Back from a message reopens the page with nothing selected. Back from a question keeps the selection.
- After an upgrade the description stays but no row is selected.
- The item in hand has " *" after its name. It can be in the Sell list and is refused with a message. The first handgun is
  not offered for sale.
- **Nothing is greyed.** An item that costs too much, or that the shop has run out of, looks like the others; the message
  comes only after $.
- "Out of stock" is for a case no bigger than yours, a weapon you have and the treasure map once bought. Other items never
  run out.
- A fully upgraded row has no level and no price. $ stays drawn and does nothing; there is no message.
- Upgrades have 3 levels here (handgun).
- An empty Buy list is an empty page: no text, no right button. The down arrow is still drawn.

### Port keys now

The port takes these pages for the radio screen, which puts its keys on the two round buttons by chance:

| Key | Does |
|---|---|
| Esc, right click, pad B | back one page (the X), also out of the shop. A right click that leaves the shop also starts aiming |
| Enter, Space, pad A | the right round button, when there is one; nothing on the menu and in questions |
| Arrows, D-pad | only the "can't" sound |
| Tab, F1, wheel | nothing |

So a list row, a menu row and Yes / No can only be chosen with the mouse.

### Limits for a mock

- The title, the health bar and money, the list and the description fill x 47 - 433 from y 0 to y 318. Free: the side strips
  left of 47 and right of 433 (the round buttons are in them, y 275 - 318) and the black bars outside the picture.
- Under the list there is one line (y 198 - 212) with the down arrow, or the level bar on the weapon page.
- Descriptions are up to 3 lines and fill their box.
- A question's box covers y 60 - 260; a message's box y 48 - 272. Both leave y 275 - 320 free except the round buttons.
- The menu has empty space at y 60 - 125 and y 250 - 320.

### Reached

By using a merchant standing in a level. Of the levels loaded here, the infirmary, the later visit to the VIP lounge and the
west duty free area have one. Nobody walked up to one: the shop was opened with 0xaf8d0(manager, 8), the call the merchant
makes. The stock comes from the level scripts (AddItemToMerchant); at the start of the game it is four things
(`merchant_buy_untouched.png`). The longer stock, the money and the player's things in the other pictures were set by hand
from the game's own item table, with its own names and prices.

## Chapter end

- **Is**: in-game frame 8 ("ChapterEndFrame", handler 0xbd100), opened by event 0x8028 from a level script
  (GotoChapterEndScreen). The level stays drawn behind it; the HUD is gone.
- **Shows**: "Chapter N Clear" fading in and out alone, then RESULTS: chapter, times killed, health used, total time (the
  chapter's own, not the game's). Text fills x 42 - 470, y 32 - 224.
- "Chapter N Clear" takes about 95 frames and can't be skipped: clicks in it are lost.
- **Touch**: only the tick at (435, 275) = the game's "Next" ("Continue"). A click at (450, 295) is inside it; the middle of
  the picture does nothing.
- **Port keys now**: none works (F1, Tab, Space, Esc, Enter, pad A, pad B, right click). Arrows: the "can't" sound.
- **Leaves to**: the next level, named by the script (tried with five levels: each loaded). When the script names none, play goes on in the same level (how it was
  forced here).
- **Saving**: opening and leaving it changed no save file. The scripts save with other calls (ChapterSave, CheckpointSave).
- **Limit**: the tick's right and lower edge is at x 463, y 303. Free below y 224: x 0 - 405. The level behind can be light or
  dark.

## Demo over

- **Is**: in-game frame 7 ("DemoOverFrame"), event 0x8016. "The lite version is finished. Please enjoy the rest of the game in
  the full version.", with Get more, Buy full ver. and a round X at (435, 275) that goes to the title.
- **Cannot come up here**: its only trigger (0x9994c, the script call DemoComplete) first asks 0xefb38 whether this is a trial
  version and does nothing otherwise. The picture was made by sending the event by hand. It needs no mock.

## Memo (a picked-up note)

- **Is**: in-game frame 12 ("MemoViewFrame", handler 0xb071c), event 0x8033, sent when a memo is taken on the take screen
  (item type 0x40). Reading one in the phone is another screen, which already has keys.
- **Shows**: one short text a page over the darkened level, in the middle of the picture (x 5 - 460, about y 135 - 185).
- **Touch**: next page ▶ (443, 36); previous page ◀ (30, 36), from page 2; X (435, 275) closes it. ▶ is gone on the
  last page, ◀ on the first.
- **Port keys now**: none works (F1, Tab, Space, Esc, Enter, pad A, pad B, right click). Arrows: the "can't" sound.
- **Leaves to**: play. Nothing else to choose.
- The round buttons are at the top, so the text between them is free to the sides only.

## Security keypad

- **Is**: state 9 of the game state manager (object vtable 0x12cd4c), opened by a keypad in a level. It knows the code and the
  length of it.
- **Touch**: digits, columns x 148 / 240 / 331, rows y 128 / 177 / 226 / 274 (1 2 3, 4 5 6, 7 8 9, * 0 #), each about 85 x 46;
  X (24, 295) leaves; ◀ (455, 295).
- ◀ clears everything typed, not the last digit.
- **Port keys now** (it is taken for the radio screen): Esc, Backspace: leave. The number keys, Enter, Tab, F1: nothing.
  Arrows: the "can't" sound. So a code can only be typed with the mouse.
- The code is checked by itself when the last digit is in; there is no OK button. "PIN code correct" or
  "PIN code incorrect" shows, and the screen closes by itself either way (it was gone 100 frames later).
- How it was reached: by hand (state 9 with a made-up code, 1234). No level with a keypad was found among the six loaded.
- The wrong and right messages are drawn inside the number field, under the digits.

## Other screens checked

- Yes / No questions of the title menus, including "carry over your items?" at New Game, share one handler (0xa85a8) that
  already has keys. The carry-over question itself was not seen on screen.
- Tutorial pages (in-game frame 4) were not looked at.

## Two small items from the test (cause only, not fixed)

- **Story scores, an empty "-" row turns red on a click.** The game's own list takes the touch: every one of its 5 rows is
  enabled, also the empty ones, and a click on row 5 with 4 scores set its selection to 4 (read from the list at +0x14).
  The port keeps its box off empty rows (`menus.rs`, `rows.retain`) but lets the click through to the game. Nothing else
  changes the selection until the screen closes, so the red stays.
- **Select stage shows Baggage Handling after Esc from the weapon sets.** The game opens that list with nothing selected each
  time (0xa69f8 with -1; read: selection -1 before and after). The port then puts its box on the first row of any list it
  opens (`input.rs`, "Rows read from the game"). The stage picked is still known: the game keeps it at +0xa30 of the
  screen's owner (object +4), written by 0xce92c.

## Approved (2026-12-16)

The user approved the mock on 2026-12-16 ("Yes, build it"): `build\review-2026-12-14\mocks-mouse-only\` (README.md has
the positions, key tables and states).

- **Merchant: layout A** (the round X and $ / hand stay, with their key below).
- **Credits and the two unlock notices: layout B** (the bar only, the round X not drawn).
- Chapter end, memo, security keypad: as drawn (one layout).
- With it: a click on an empty row of the Story scores doesn't reach the game; Select stage reopens on the stage picked.

## Build progress

Exe before this work: `build\review-2026-12-14\mouse-only\red-run-before.exe` (sha256 a8f94fb3...).

| Part | State |
|---|---|
| Reading the code, plan | done |
| Code of all screens (round.rs, shop.rs, keypad.rs, notes.rs, input.rs) | done, exe replaced 10:53 |
| Merchant | keyboard, pad, mouse, held keys, empty list, languages pass |
| Memo, keypad | keyboard, pad, mouse, languages pass |
| Chapter end, Credits, notices, fixes (a) (b) | pass |

## Independent test (2026-12-16) and what is still mouse only

Windows test of the final exe (sha256 559ce7cc): no failures; evidence in `build\review-2026-12-14\tester6\index.md`. Memo, chapter end, Credits
and the notices were tested in `probe.exe` only. Real controllers and natural play not tested.

The phone's Log, its notes, Key Items and the Map were still mouse only then. They were built on 2026-12-16 with the message window
(exe sha256 0a2bee8f, `phone-log-2026-12-16.md`) and tested: `build\review-2026-12-14\tester7\index.md`. Correction: in that earlier exe Q / E did
turn a note's pages; only the round arrows had no key shown.
