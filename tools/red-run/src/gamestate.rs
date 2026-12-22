//! What the game is doing, from its own code (no HUD pictures: the touch
//! controls will be hidden). A few game functions are hooked (main.rs
//! `add_hook`, so `rc_trace` calls `on_enter` at their entry), and the frame
//! each last ran says whether the player is in gameplay, aiming, and so on.
//!
//! The functions were found by comparing which game functions run (with
//! `--coverage` / `--coverage-from`) in menus, cutscenes and gameplay, and
//! in gameplay with and without aiming (DEVELOPMENT.md, "Gameplay signal").
//! Addresses are RE:D 1.03.00.

use crate::screens::{self, Screen};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

/// One signal: a game function that runs every game step while (and only
/// while) the game is in that state.
struct Signal {
    addr: u32,
    /// Presented frame it last ran in (+1; 0 = never).
    last: AtomicU64,
}

impl Signal {
    const fn new(addr: u32) -> Signal {
        Signal { addr, last: AtomicU64::new(0) }
    }

    /// It ran in the last `within` presented frames.
    fn recent(&self, frame: u64, within: u64) -> bool {
        let l = self.last.load(Relaxed);
        l != 0 && l + within > frame
    }
}

/// Runs every step of gameplay, not in menus, the phone, cutscenes, the
/// radio screens or the attract demo.
static GAMEPLAY: Signal = Signal::new(0x86d14);
/// Runs every step of gameplay except while the player aims (stops at the
/// crosshair's tap, runs again once the gun is lowered).
static NOT_AIMING: Signal = Signal::new(0xe4b00);
/// Runs every step while the game offers its action icon (door, ladder...):
/// state 3 of the HUD's action-button state machine (0xcb8ca), which shows
/// the icon from the action object at *(0x238d48) + 0x60 (2026-12-13).
static ACTION: Signal = Signal::new(0xcb910);

/// The game's in-level message (the banner low on the screen, e.g. "The door
/// appears to be locked from the other side", found 2026-12-14 by a coverage
/// diff with the message up / not up): a message object `m` shows it while
/// byte `m + 0xa4` is set. 0xa9728(m, ms) opens it (sets the byte, from the
/// game's event handler 0xa98fe with a 3000 ms timer for the door), 0xa974c(m)
/// runs every step while it is up (counts the timer at `m + 0xa8` down) and
/// closes it with 0xa970c(m) (clears `m + 0xa4`, `m + 0xa5`).
static MESSAGE_OPEN: Signal = Signal::new(0xa9728);
static MESSAGE_STEP: Signal = Signal::new(0xa974c);
/// The message object last opened or stepped (0: none yet).
static MESSAGE_OBJ: AtomicU32 = AtomicU32::new(0);

/// The cutscene manager's step (0xa7934, `r0` = the manager). It counts only
/// while a scene plays, by the scene's name hash at manager + 0x74 (0 once it
/// ended), and only in a level: the logos before the title have one too. Until 2026-12-19 the signal was
/// 0xf72ec, which is the test of one character against another: it never ran
/// in a scene with Leon alone (no Next / Skip, dead keys on timed circles).
const CUTSCENE_STEP: u32 = 0xa7934;
static STORY: Signal = Signal::new(CUTSCENE_STEP);

/// Screens out of gameplay: a function that runs every step of that
/// screen only, and the screen's table (screens.rs). On a tie (two ran this
/// frame) the later entry wins, so sub-screens come after the title.
static SCREENS: [(Signal, &Screen); 10] = [
    (Signal::new(0xaee70), &screens::TITLE),
    (Signal::new(0xbced0), &screens::DIFFICULTY),
    (Signal::new(0x9a76c), &screens::RADIO),
    (Signal::new(0xa8838), &screens::OPTIONS),
    (Signal::new(0xa08c8), &screens::EXTRAS),
    // After RADIO: its function (0x9a76c) runs on the phone too. The page
    // comes from PAGES.
    (Signal::new(0xa8a50), &screens::PHONE_MAP),
    // Options > Settings, Options > Language, Extras > About (found
    // 2026-12-12 by coverage diff and RED_TRACE_SPANS: each runs every step
    // of its screen only). After the phone: Settings may open from it too.
    (Signal::new(0x9db26), &screens::SETTINGS),
    (Signal::new(0xaece4), &screens::LANGUAGE),
    (Signal::new(0x99288), &screens::ABOUT),
    // The title's Yes / No questions: Restore to Default, Delete High Scores,
    // Delete Save Data (2026-12-15).
    (Signal::new(0xa85a8), &screens::CONFIRM),
];

/// The phone's pages: a function that runs once as the page opens (none
/// runs every step of one page only). The last one that ran is the page up.
/// The log and the key items share one; phone.rs tells them apart (and the
/// note, the map and the options), so these are only for when it can't.
static PAGES: [(Signal, &Screen); 4] = [
    (Signal::new(0xdf6d4), &screens::PHONE_MAP),
    (Signal::new(0xd3a38), &screens::PHONE_ITEMS),
    (Signal::new(0x7b0b4), &screens::PHONE_LOG),
    (Signal::new(0xf55be), &screens::PHONE_OPTIONS),
];

fn signals() -> impl Iterator<Item = &'static Signal> {
    [&GAMEPLAY, &STORY, &NOT_AIMING, &ACTION, &MESSAGE_OPEN, &MESSAGE_STEP].into_iter().chain(SCREENS.iter().map(|e| &e.0)).chain(PAGES.iter().map(|e| &e.0))
}

/// The functions to hook.
pub fn hooks() -> Vec<u32> {
    signals().map(|s| s.addr).filter(|&a| a != 0).collect()
}

/// Called at the entry of a hooked game function (`r0`: its first argument).
pub fn on_enter(addr: u32, r0: u32, frame: u64) {
    if addr == MESSAGE_OPEN.addr || addr == MESSAGE_STEP.addr {
        MESSAGE_OBJ.store(r0, Relaxed);
    }
    if addr == CUTSCENE_STEP && crate::host_mut().rd32(r0 + 0x74) == 0 {
        return;
    }
    for s in signals() {
        if s.addr == addr {
            s.last.store(frame + 1, Relaxed);
        }
    }
}

/// The player's update ran during this presented frame (`frame` = the
/// frames presented so far): the first gameplay frame after a radio or story
/// screen, before the input pass has seen it (hud.rs, gfx.rs draw by it).
pub fn gameplay_now(frame: u64) -> bool {
    GAMEPLAY.last.load(Relaxed) > frame
}

/// The player is in gameplay: its update ran in the last 5 presented frames.
pub fn in_gameplay(frame: u64) -> bool {
    GAMEPLAY.recent(frame, 5)
}

/// The player aims (gun or knife); None if the game can't say (no hook).
pub fn aiming(frame: u64) -> Option<bool> {
    (NOT_AIMING.addr != 0 && in_gameplay(frame)).then(|| !NOT_AIMING.recent(frame, 3))
}

/// The game shows its action icon (an action is in reach): touching it at
/// the aim button's place does it.
pub fn action(frame: u64) -> bool {
    in_gameplay(frame) && ACTION.recent(frame, 3)
}

/// The game's in-level message is up now: opened during this presented frame,
/// or stepped in the last 3 and still showing (its byte, read now). Exact at
/// draw time (gfx.rs `present`, called at the end of the game's step): the
/// frame the game first draws the message and the last one are both covered,
/// and the frame after its close is not.
pub fn message_up(frame: u64) -> bool {
    let m = MESSAGE_OBJ.load(Relaxed);
    if m == 0 || !in_gameplay(frame) {
        return false;
    }
    MESSAGE_OPEN.last.load(Relaxed) > frame || (MESSAGE_STEP.recent(frame, 3) && crate::host_mut().rd8(m + 0xa4) != 0)
}

/// A cutscene played during this presented frame, out of gameplay.
fn story_now(frame: u64) -> bool {
    STORY.last.load(Relaxed) > frame && !gameplay_now(frame) && scene_counts(frame)
}

/// A scene the cutscene manager steps is the game's cutscene, not the one
/// behind the logos or the title: in a level, or once the title was left (no
/// menu screen in the last half second, no movie). The first scene of a new
/// game starts while its level still loads, its skip arrow already drawn
/// (2026-12-20: the bar came a few frames late, longer on a busy PC).
fn scene_counts(frame: u64) -> bool {
    crate::take::in_level(frame)
        || (SCREENS[0].0.last.load(Relaxed) != 0
            && !SCREENS.iter().any(|e| e.0.recent(frame, 30))
            && crate::host_mut().ui.movie.is_none())
}

/// The cutscene's Next / Skip row, drawn in this frame: the game's skip arrow
/// is up in a cutscene (none with timed circles) and no other screen is. Read
/// once per present (gfx.rs): the game draws a frame from the state its step
/// left the frame before (seen frame by frame, 2026-12-20: the flag set at
/// one present, the arrow drawn at the next), so the row follows the state
/// read at the previous present and comes and goes with the arrow. A scene
/// that starts in this step with its arrow up has it drawn at once (the new
/// game's first card): then the row comes now too.
pub fn story_row(frame: u64) -> bool {
    static DRAWN: AtomicBool = AtomicBool::new(false);
    static SCENE: AtomicU32 = AtomicU32::new(0);
    let h = crate::host_mut();
    let up = crate::qte::skip_arrow(h)
        && !crate::qte::scene_has_circles(h)
        && scene_counts(frame)
        // The difficulty page's step still ran a few frames ago as the new
        // game's first scene draws its arrow (2026-12-20: the row came two
        // frames late); in a level that page can't be up.
        && !SCREENS.iter().filter(|e| !std::ptr::eq(e.1, &screens::TITLE) && !std::ptr::eq(e.1, &screens::DIFFICULTY)).any(|e| e.0.recent(frame, 5))
        && !(crate::round::up(frame) || crate::take::up(frame) || crate::dead::up(frame) || crate::results::up(frame) || crate::casefull::up(frame))
        && crate::menus::screen(frame).is_none();
    let scene = crate::qte::playing(h);
    let fresh = SCENE.swap(scene, Relaxed) != scene;
    DRAWN.swap(up, Relaxed) || (up && fresh)
}

/// A screen the port knows (title, phone, radio, story...) ran during this
/// presented frame: read at draw time (gfx.rs), before the input pass has
/// seen it.
pub fn screen_now(frame: u64) -> bool {
    crate::round::up(frame) || crate::take::up(frame) || crate::casefull::up(frame) || crate::dead::up(frame) || crate::results::up(frame) || crate::menus::screen(frame).is_some() || SCREENS.iter().any(|e| e.0.last.load(Relaxed) > frame) || story_now(frame)
}

/// The radio ran during this presented frame or the one before, and not the
/// phone, the merchant or the keypad (which share its function): read at
/// draw time.
pub fn radio_now(frame: u64) -> bool {
    let last = |t: &Screen| SCREENS.iter().find(|e| std::ptr::eq(e.1, t)).map_or(0, |e| e.0.last.load(Relaxed));
    let radio = last(&screens::RADIO);
    radio != 0 && radio + 2 > frame && !crate::round::lately(frame) && last(&screens::PHONE_MAP) < radio && !gameplay_now(frame)
}

/// The screen up now (out of gameplay), if it is one the port knows.
pub fn screen(frame: u64) -> Option<&'static Screen> {
    // First: the merchant and the keypad run the radio's function too, and
    // the merchant's questions the phone's.
    if let Some(s) = crate::round::screen(frame) {
        return Some(s);
    }
    if crate::take::up(frame) {
        return Some(&screens::TAKE);
    }
    if crate::dead::up(frame) {
        return Some(&screens::DEAD);
    }
    if crate::results::up(frame) {
        return Some(&screens::RESULTS);
    }
    if let Some(s) = crate::menus::screen(frame) {
        return Some(s);
    }
    if crate::casefull::up(frame) {
        return Some(&screens::CASE_FULL);
    }
    let s = SCREENS.iter().filter(|e| e.0.recent(frame, 5)).max_by_key(|e| e.0.last.load(Relaxed)).map(|e| e.1);
    // Last: the title's background and the radio may have a scene under them.
    let Some(s) = s else { return (STORY.recent(frame, 5) && !in_gameplay(frame) && scene_counts(frame)).then_some(&screens::STORY) };
    if std::ptr::eq(s, &screens::PHONE_MAP) {
        // Items and the pages over it say so themselves, every step.
        if let Some(p) = crate::phone::screen(frame) {
            let ours = std::ptr::eq(p, &screens::PHONE_OPTIONS) && crate::settings_ui::is_open();
            return Some(if ours { &screens::PHONE_RECOMP } else { p });
        }
        // The phone: the page opened last (the map if none has yet).
        return Some(PAGES.iter().filter(|e| e.0.last.load(Relaxed) != 0).max_by_key(|e| e.0.last.load(Relaxed)).map_or(s, |e| e.1));
    }
    if std::ptr::eq(s, &screens::EXTRAS) && crate::achievements_ui::is_open() {
        return Some(&screens::ACHIEVEMENTS);
    }
    if std::ptr::eq(s, &screens::OPTIONS) && crate::settings_ui::is_open() {
        return Some(&screens::RECOMP);
    }
    // Settings over the phone: the phone's own step still runs under it.
    let phone = SCREENS.iter().any(|e| std::ptr::eq(e.1, &screens::PHONE_MAP) && e.0.recent(frame, 5));
    if std::ptr::eq(s, &screens::SETTINGS) && phone {
        return Some(&screens::PHONE_SETTINGS);
    }
    Some(s)
}
