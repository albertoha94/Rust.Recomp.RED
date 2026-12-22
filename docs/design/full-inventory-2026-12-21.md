# "You do not have enough room to carry this item." (spec, 2026-12-21)

**Status: look A approved by the user from the mocks (2026-12-21, "Build look A"), with the Items button, the case numbers and the hint hidden
on this screen. Built 2026-12-21 (`casefull.rs`; findings in `DEVELOPMENT.md`). The hint on the Take screen stays as it is (not asked for).**

Mocks: `build/review-2026-12-21/full-inventory/`. Where they differ from the text below, the mocks count: last line of the sentence centred
on about y 193, case line on y 217.5; with three lines the item is 86 % of its size and about 14 points higher.

The user: "I think this screen also needs an update. This screen appears when i try to get an item when my inventory is full."
"Correction it needs a design update." What bothers them wasn't said; the list under "What is wrong" is ours.

Places are the game's 480 x 320 points; in a 1920 x 1080 picture, pixel x = 150 + 3.375 x, y = 3.375 y.

## Goal

The screen comes right after E on "Take the ...?". It should look like the next step of that screen, say how full the case is, and
let the player make room at once instead of leaving them to find the phone's Items page.

## What it is today (read in the code)

- In-game frame 11, "case full" (`take::case_full`, `screens::CASE_FULL`). It opens one frame after Take, and closing it goes back to play.
- It is the only screen of this family still built as an ordinary menu: a box on the game's touch tick at (435, 275), and a bar with
  "Select" and "Back".
- It was missed on 2026-12-16. The mock for the message window's OK (`build\review-2026-12-14\mocks-message\`) used this very sentence as its
  example, but what was built is in-game frame 3, another window. Frame 11 kept the old tick.

## What is wrong

1. "Select" and "Back" do the same thing: there is only one thing to do.
2. A 72-point touch button with a box round it; every other screen over a level has the port's 44-point buttons with a key.
3. The item has gone from the picture, the sentence is in another place than the question before it, and it lies across Leon.
4. Nothing says how full the case is, or what to do about it.
5. The tutorial hint above ("touch the action icon...") says how to do what was just refused.

## The new screen

### Contents

| Part | What | Notes |
|---|---|---|
| Sentence | The game's own text, font and colour, in the game's language | Never retyped by the port |
| Item | The same turning 3D item as on the Take screen, same place and size | Unknown U1. Fallback: no item, nothing in its place |
| Case line | Case icon and "33/35", then "+5" in the game's warning red: what the item needs | As on the Items page ("11/35"). Numbers and an icon only, so nothing to translate. Unknowns U2, U3 |
| Buttons | **OK** and **Items** | The port's 44-point buttons with plate, label and key, as on the Take screen |
| Bar at the left | None | As on the Take screen. "Select" and "Back" go |
| Selection box | None with keys or a controller; round a button only under the pointer | As on the Take screen |
| Game's tick | Not drawn, takes no click at its old place | |
| Dimming, ammo, health | As the game draws them | The same on the Take screen; health helps to choose what to use up |
| Tutorial hint | Not drawn while this screen is up | Drawing only; the game's timer for it runs on. Unknown U4 |

- If the used or needed number can't be read for certain, show only what can. Never a number worked out by a guess.
- Icons: OK = the HUD sheet's tick, cell (6, 1). Items = the case glyph of the Items page inside the same ring as the other buttons. The
  sheet's phone icon, cell (7, 3), is the fallback. Game art may not go into the repository: it is put together at run time from the
  player's own files, or drawn as shapes.

### Look, option A: as the Take screen (recommended)

- The sentence moves down to where the question was: its **last** line centred on y 200, earlier lines 24 points above each other.
- Item above it, centred about (235, 115), as on Take. With three lines of text it must be raised or made smaller to stay clear.
- Case line centred at (240, 220), 14 to 16 high. It must stay clear of the glow of the buttons, which starts at y 231.
- Buttons at the places of Take and Leave: **OK at (188, 258)** with the glow, **Items at (292, 258)**; plates y 284 to 308.
- No panel, as on Take: the dimmed level is enough there.

Why: Take, this and "You got ..." are three steps of one action, and the hand and eye stay where they are.

### Look, option B: as the message window

- The sentence stays about where it is, on the game's dark message panel (about x 72 to 406, y 64 to 214), so Leon is behind the panel.
- Case line inside the panel, under the sentence. No 3D item.
- Buttons at the right, as on memos and messages: **Items (381, 250)**, **OK (435, 250)**, plates 276 to 316, key over label.

For: the easiest to read. Against: it jumps away from the Take screen just before it, and the item is not shown.

### Opening and closing

- Buttons, case line and panel fade in and out over 0.2 s (`take.rs` `FADE`). Take's buttons must not leave a blank step: in option A OK takes
  over from Take in the same place, by crossfade.
- The first drawn frame is already right: no flash of the game's big tick, the old bar or the hint; the same on the way out.

## Keys

| | Keyboard | Mouse, touch | Xbox | PS5 | Switch | Steam Deck |
|---|---|---|---|---|---|---|
| OK (shown) | **E** | click or tap on it | A | Cross | A | A |
| OK (also) | Enter, Space, Esc, Backspace | right click | B | Circle | B | B |
| Items (shown) | **Tab** | click or tap on it | Y | Triangle | X (top) | Y |
| Items (also) | | | Menu | Options | Plus | Menu |

- Tab / Y is the phone's key everywhere else, so nothing new to learn. Esc is not used for Items: on a screen it always goes back.
- Directions, wheel, fire, R, F and F1 do nothing, silently, as on the Take screen. A click beside the buttons does nothing.
- **Only new presses count.** The E, A or click that chose Take does nothing here until let go. What closes this screen does nothing in play
  (E takes, Space and the mouse buttons fire and aim) until let go.
- One choice per opening; mashing E and Tab together does the first only.
- Sounds: `ui_select` for OK (by any key) and for Items. The game's sound on opening, if any, stays.
- Pointer: the port's own, as on Take: hidden at first, shown once the mouse or right stick moves, hidden by a key or button. In play it is
  captured again.
- F1 picture: no change (this screen shows its own keys). Add one row to the table in `DESIGN-CONTROLS.md`.

## Items: making room

1. The screen closes as with OK and the phone opens **on Items**, first row selected. The Map page is never seen on the way.
2. There the player uses, throws away or looks at things as always. Nothing is thrown away by the port, and the game's Yes / No question
   still starts on No.
3. Closing the phone (Tab, Esc, right click, B, Y) goes back to play, as always. Leon stands where he was, the item is still there, and the
   "Take [E]" prompt fades in. E asks again.
4. The Take question is **not** opened by itself: the player may have changed their mind, or an enemy may be near.

If the game leaves play before the phone is up (a hit, a grab, a cutscene), the request is dropped, after half a second at the latest. The phone
must never open later by surprise.

If Items can't be opened directly (U5), **leave the Items button out** and build OK alone, centred at (240, 258) in A, at (435, 250) in B. A
button called Items that lands on the Map would be worse than none. Tell the main session before building that version.

## Other messages

| Screen | Same object? | What to do |
|---|---|---|
| Take question, "You got ..." | Frame 2, `take.rs` | Unchanged; the model for option A |
| Message window (crank door and others, seven levels) | Frame 3, `notes.rs` | Unchanged: approved 2026-12-16, OK at the right |
| "The door appears to be locked..." | **No.** A banner in play (`gamestate::message_up`), gone by itself after 3 s, no button | Unchanged |
| Merchant: "not enough room" | No. A page of the merchant (`shop.rs`), same sentence | Unchanged: approved 2026-12-16, Close |
| Tutorial window | Frame 4; no level uses it | Nothing |

So only frame 11 changes.

## Edge cases

- **Focus loss / Alt+Tab:** the screen stays and waits, the system's pointer is free, nothing held counts afterwards. The click that brings the
  window back must not press a button.
- **Device changed while it is up:** the keys on the plates change at once. Controller unplugged: the usual notice, the screen stays.
- **Scheme notice** (icon 4, 4, 44 x 30; text from 52, 4): always top left; nothing of ours may reach it.
- **Achievement notice** (bottom centre): it can meet the buttons of option A. Same rule as on the Take screen; check it, don't move either here.
- **Countdown** under the health bar: not drawn on this screen, nor on the Take screen, and it stands still on both; it runs on afterwards.
  The same in 1.2.2 (checked 2026-12-22), so the game's own way.
- **Empty Items list, or only things that can't be thrown away:** the phone opens all the same, as the game has it.
- **Several items on one spot:** the prompt offers what the game offers.
- **Healing item while hurt:** "Use" is on the Take screen before this one and needs no room. Not repeated here.
- **Mercenary mode:** same frame if it comes up at all; there, too, Items opens the phone.
- **Languages:** the sentence is known in frame 11 only in English (two lines). In the narrower message window German has three. All five must
  be looked at in the build; up to three lines must fit.
- **Window sizes:** 1280 x 800 (Deck) and 480 x 320 as well as 1080p. 30 or 60 fps: fades and the half second go by time, not frames.

## Known and not known in the game's code

Known:
- Which frame is up: `take::case_full` (0xded7c, value 11). Reliable from the step after Take.
- Closing: a touch on the tick at (435, 275) does it, and all keys above except Tab already work that way.
- Case size: S + 0xd8, S = `*(0x238d18)`. The Items page shows used / size, and a case number for the selected item.
- Opening the phone: a tap at (30, 30) in play, as Tab and focus loss do. The phone's pages are states of one object: 0 Map, 1 Items.
- Moving something the game draws: done for the countdown (`countdown.rs`). Leaving out its buttons: `hud.rs`.

For dev-recomp to find out, **before the mocks are final if possible** (U1, U2 and U5 decide what is on them):

| | Unknown | If not possible |
|---|---|---|
| U1 | Can the Take screen's 3D item be kept or drawn again during frame 11? | No item |
| U2 | Where the used amount is, and what the game compares before it opens frame 11 (is it only size, or also a limit per item?) | Only what is certain; "+5" goes first |
| U3 | Is the case number on the Items page for one item or for all of that kind? "+5" must be what **this pickup** needs | No "+5" |
| U4 | How to tell the tutorial hint's draws (panel and text) from the rest | Hint stays; option A's item must then stay below y 77 (four-line hint) |
| U5 | Opening the phone directly on Items (state 1), or turning the page before anything is drawn | No Items button |
| U6 | The handler of frame 11 and a call that closes it, instead of a touch on the hidden tick | Keep the touch, held 10 frames as on "You Are Dead" |
| U7 | Do enemies stand still during frame 11, and in the few steps of play between it and the phone? | If they move, go to the phone without a step of play, or report it |
| U8 | Moving the sentence (option A) in all five languages | Leave it in place; tell the main session |

Game code is never called from inside the sound walk: use `sound::UPDATE` or the frame's own step message (`DEVELOPMENT.md`, 2026-12-21).

## Mocks to make

1920 x 1080 from real pictures. Backgrounds: the user's screenshot (session file `image-c5d7ec0a...webp`),
`build\review-2026-12-14\phone-log\before\message\casefull_en.png`, `...\screens\take_t2_kb.png` (item, places) and
`...\tester\shots\tk2-items-after-take.png` (case icon and numbers). The numbers in the mocks are examples.

| # | State | Option |
|---|---|---|
| 1 | Keyboard, nothing hovered, "33/35 +5", hint gone | A and B |
| 2 | Mouse: pointer on Items, with its box | A and B |
| 3 | Xbox | A and B |
| 4 | PS5, Switch, Steam Deck | A (B only if chosen) |
| 5 | Three lines of text (German) | A and B |
| 6 | Without the 3D item, and with "33/35" alone | A |
| 7 | Without the Items button (U5) | A |
| 8 | Scheme notice up at the same time | A |
| 9 | One strip: Take question, this screen, phone on Items, back in play with "Take [E]" | A |
| 10 | Before / after beside each other, from the user's screenshot | A and B |

States without a real picture, to be checked in the build: German, French, Italian and Spanish in frame 11; the 3D item in frame 11; the
countdown, an achievement notice and Mercenary mode with this screen.

## Tests

Hidden, muted, one run at a time, on a copy of the save folder; never while the user plays. A full case can be made by lowering S + 0xd8
in the test run, then Take on the real Green Herb (`DEVELOPMENT.md`, 2026-12-15).

1. Every key, button and click of the table closes it, or opens Items, once. The old tick's place takes no click.
2. E held from Take: the screen stays. E held while closing: no new Take. Space, left and right mouse held while closing: no shot, no aim.
3. Items: the phone is on Items in its first drawn frame, no Map frame. Throw something away (Yes), close: the prompt is back, Take works and the
   item is in the list. Again with No: the case is still full and this screen comes again.
4. The numbers equal the Items page's, before and after throwing away. At exactly full, and one short of fitting.
5. Every frame of opening and closing: no big tick, bar, hint or blank step.
6. A hit or a grab right after Items: the phone doesn't open late.
7. Focus loss while it is up, and in the step between it and the phone.
8. Five languages; `RED_DEVICE` xbox, ps5, switch, deck; 1080p, 1280 x 800, 480 x 320.
9. Unchanged: Take (all three states), message window, locked door, memo, merchant's "not enough room".
10. Then Windows, Mac and Deck by the testers.

## Rules

- Follows: pointer hidden in play and own pointer on screens; fades; select / back with sounds; only the actions that work, for the device in
  use; E shown to confirm; nothing left of the touch buttons; port UI not moved per screen (scheme notice, "?"); F1 for gameplay keys only.
- To know: the keys stand under the buttons and not in the bar at the left. That is the approved way on Take, "You Are Dead" and messages.

## Questions for the user

1. **Look A** (as the Take screen, recommended) **or B** (as the message window)? From the mocks.
2. **The Items button:** recommended yes. Or only OK?
3. **The tutorial hint:** hidden on this screen in the spec. Hide it on the Take screen too, so that it goes one step earlier? Recommended yes,
   but the Take screen is approved as it is, so it is only done if the user says so.
