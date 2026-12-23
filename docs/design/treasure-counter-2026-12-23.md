# Treasure counter on the phone (spec, 2026-12-23)

**Status: approved, look A1, from the start, 2026-12-23** ("Build A1"). Built the same day: `treasures.rs`, docs/DEVELOPMENT.md.

Places are the game's 480 x 320 points; in a 1920 x 1080 picture, pixel x = 150 + 3.375 x, y = 3.375 y.

## Goal

"Leon, Kleptomaniac" needs all 17 treasures in one playthrough. The game counts them but never shows the count, and a treasure can be lost for
good without a word. The player should be able to look at the phone at any time and see how many they have.

## Recommendation

**The Map page, in the light bar between the health and the money: "TREASURES 12/17". In every story playthrough, from the start.**

- The Map is the page the phone opens on, so every pause shows it. No key, no new page.
- It belongs there: the Treasure Map's stars are on this page, and the bar already holds the money, which is what treasures are worth.
- That part of the bar is empty in every picture we have. Nothing moves, and the moving map and its legend are not covered.
- The case count is on another page (Items), so the two numbers never stand together.

### Alternatives for the mock

| | What | For | Against |
|---|---|---|---|
| **A1 (recommended)** | Map, light bar, word and number | Says what it counts | The word must be a little smaller than the money |
| A2 | Same place, a star and the number, full size | Shorter, needs no translation; the star is the game's own sign for treasure | Before the Treasure Map is bought nobody has seen that sign, so it can be taken for a rank |
| B | Items page, left of the case count (y about 201), word and number | Room for full size | Two "n/n" side by side, can even read "10/17 10/17"; not seen unless the player turns the page |

Not proposed: **Log** (a list, no free place that is always in sight); **Extras > Achievements** (no playthrough is loaded at the title, so there is no
right number); **end of a chapter** (seen too late to go back).

## When it shows

| State | What is shown |
|---|---|
| Story, no treasure yet | "TREASURES 0/17" |
| Story, some | "TREASURES 5/17" |
| All | "TREASURES 17/17", same look, no fanfare: the achievement has its own notice |
| Achievement already owned | The same; each playthrough counts from 0 |
| Treasure Map bought or not | The same |
| Mercenary mode | Nothing |
| Older saves | The right number at once; the game has always kept it |
| Count or total can't be read, or the count is above the total | Nothing. Never a guessed number |

Why from the start and not after the first treasure: a line that turns up later is easily missed, and a player who lost the first one would see nothing.
It gives away that there are 17, nothing else.

## Lost treasures and hints: not in the first version

- **"16 at most":** no. It helps with this complaint, but it tells the player about a loss the original keeps quiet, and a wrong number would be
  worse than none. If the user wants it later, a developer must first find out: the list of all 17 (level, and the box or pickup each comes
  from); how the record tells "taken" from "box broken, not taken"; whether that can be read for levels that aren't loaded; and that both
  watches in Security are told apart.
- **"Treasures left in this area":** no. That is what the merchant's Treasure Map sells; giving it away changes the game.

So the counter says *that* one is missing, not where or why.

## A note when one is taken: no, not now

"Treasure 5/17" under "You got a Gold Watch" would teach what counts as a treasure, and there is room for it (y about 217, as the case line of
the full case screen). Left out because that screen's look is approved as it is, it stops play for one more line, and the phone already answers
the question. It can be added later without changing anything here.

## Words

The plural of the game's own word; each was looked up in the game's text files.

| Language | Label | Word alone, full size | With " 12/17", at 0.78 |
|---|---|---|---|
| English | TREASURES | 139 | 155 (longest) |
| French | TRÉSORS | 106 | 129 |
| Italian | TESORI | 84 | 112 |
| German | SCHÄTZE | 109 | 131 |
| Spanish | TESOROS | 108 | 131 |

- Widths are worked out from `gamefont.rs`, accented letters taken as wide as the plain ones.
- Capitals, as the Map's legend. Language: the one whose texts are loaded, as `tutorial.rs` reads it; any other language gets the English word.
- The port's rows elsewhere are English only. This one stands among translated words of the game, so it is translated.

## Look (A1)

- **Room:** the light bar is y 36 to 56. The health frame ends at x 157. The money ends at x 426 and grows to the left: "$3000" starts at x 368,
  six digits would start at about x 342. Free: 157 to 342.
- **Text:** the game's menu font at **0.78** of its size, left edge at **x 166**, middle at **y 46**. It ends at x 321 in English. Left edge fixed, so
  nothing shifts as the number grows.
- **Colour:** the dark ink of the money, taken from the picture. No shadow, plate or box.
- **A2:** star 15 high in the same ink, centre about (180, 46); number from x 192, full size (about 51 wide). The star is a drawn shape; no game art
  goes into the repository.
- **B:** 0.87 as the case line, colour of the case number, left edge x 82, middle y 201. Ends about x 255; the case icon starts at x 311, the
  list's small arrow ends at x 75.

## Behaviour

- Text only: no selection box, no hover, no click, no sound. A click there does what it does today. Same for every device.
- **No new keys**, so the F1 picture, the action bar and the hints don't change.
- It comes and goes with the Map page, in the same drawn frame, like the Floor up / Floor down plates. Turning a page: it is gone with the Map.
- Floor changes and moving the map don't touch it. The number can't change while the phone is open.
- Focus loss in play opens the phone, so it shows then too; the phone's own rules for pointer and pause stay.
- 30 or 60 fps: nothing moves, no difference.

### Things in the same place

| Thing | Meets it? |
|---|---|
| Scheme notice (top left, down to y 34) | No, the bar starts at y 36. It stays where it is |
| Achievement notice (bottom centre) | No |
| Money of six digits | 21 points apart. Seven digits: see check 4 |
| Floor name (414, 69), plates at the right | No |
| Health bar when full or when Leon is hurt | The frame keeps its size in all pictures; check with full health |

## For the developer to check before building

| | What | How |
|---|---|---|
| 1 | Count: byte S+0xdc, S = `*(0x238d18)`. Right on the Map in a new game, after Continue, Load Game, death and a chapter end | Hidden runs with treasures taken by the known tricks; compare with the log |
| 2 | Total: where the loaded "AchTreasureCount" (17) can be read | Follow what 0x9b0a0 compares with. If only a fixed 17 is possible, say so in the report |
| 3 | How to tell story from Mercenary on the phone, and what S+0xdc holds there | Start Mercenary after a story save with treasures, open the phone |
| 4 | The most money the game allows or can show | Look for a limit in the code; draw the largest. If it needs more than six digits, report before changing the size |
| 5 | É and Ä in the menu font: the game writes "HÄNDLER", but `gamefont.rs` has no accents | Find their cells or how the game puts them together. If impossible, tell the main session; don't drop the accents |
| 6 | The Map with the Treasure Map bought: does the legend or bar change? | Picture with stars, at the start of the work: none exists |
| 7 | Does a star go when the box breaks, or when the treasure is taken? | Same run. Only to be reported: it decides how useful the stars are to someone who missed one |

## Tests

Hidden, muted, one run at a time, on a copy of the save folder; never while the user plays.

1. 0, 1, 9, 10, 16 and 17 of 17, right against the game's byte.
2. New game, death and Continue, Load Game of another save, chapter end, restart of the program.
3. 17/17: achievement and its notice as before; the count stays. With the achievement already owned: the same.
4. Mercenary mode: nothing in the bar.
5. Money $0, $3000, the largest possible; health low and full.
6. Items, Log, Key Items, Options, notes and questions: pixel for pixel as before. Map: only the free part of the bar differs.
7. First and last drawn frame of the Map, by opening, Q / E and closing: never without its page, never late.
8. Five languages; keyboard, Xbox, PS5, Switch, Deck; scheme notice up; 1080p, 1280 x 800, 480 x 320 (still readable).
9. Then Windows, Mac and Steam Deck by the testers.

States without a real picture, to be looked at in the build: the Map with stars, six-digit money, the phone in Mercenary mode.

## Rules

Follows: nothing in the layout moves, scheme notice stays top left, no new keys, game font and the game's words, no game art in the repository.
Breaks none.

## For the user, from the mocks

1. A1 (word), A2 (star) or B (Items page)?
2. Shown from the start as "0/17" (recommended), or only after the first treasure?
