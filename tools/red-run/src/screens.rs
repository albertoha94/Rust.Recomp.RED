//! RE:D's menu screens and their buttons, for the selection box, the actions
//! bar and the keys (input.rs). The game draws its menus itself (no layout
//! objects the port could walk, as RE4's `LYT_` parts), so each screen is a
//! table here: its buttons' rectangles in landscape points (480 x 320, read
//! from screenshots), which one is "back" and which one the box starts on.
//!
//! Which screen is up comes from the game's code, not its pictures:
//! gamestate.rs `screen` (a game function that runs every step of that
//! screen only).

use crate::mouse_speed::{self, Layout};

/// One button of a screen.
#[derive(Clone, Copy, Debug)]
pub struct Btn {
    pub name: &'static str,
    /// x, y, w, h (landscape points).
    pub rect: [f32; 4],
    /// Where a press touches, if not the centre (Settings' slider rows: the
    /// label, so Select never moves the slider).
    pub press: Option<(f32, f32)>,
    /// Greyed by the game unless this holds (`enabled`).
    pub when: Option<Cond>,
}

impl Btn {
    pub fn centre(&self) -> (f32, f32) {
        (self.rect[0] + self.rect[2] / 2.0, self.rect[1] + self.rect[3] / 2.0)
    }

    /// Where pressing it touches.
    pub fn press_at(&self) -> (f32, f32) {
        self.press.unwrap_or(self.centre())
    }
}

const fn b(name: &'static str, cx: f32, cy: f32, w: f32, h: f32) -> Btn {
    Btn { name, rect: [cx - w / 2.0, cy - h / 2.0, w, h], press: None, when: None }
}

/// A row from y0 to y1 (Settings, Language: the box inset 1 from the band).
const fn row(name: &'static str, x: f32, w: f32, y0: f32, y1: f32) -> Btn {
    Btn { name, rect: [x, y0 + 1.0, w, y1 - y0 - 2.0], press: None, when: None }
}

/// Row `i` of Settings, pressed at `press` (the sliders on their label).
const fn settings_row(l: &Layout, i: i32, name: &'static str, press: f32) -> Btn {
    let (x, w) = if l.is_phone() { (50.0, 380.0) } else { (56.0, 368.0) };
    Btn { name, rect: l.boxed(i, x, w), press: Some((press, l.middle(i))), when: None }
}

/// What a screen is for, for the keys and the actions bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A list of buttons: the selection box, Select, Back.
    Menu,
    /// The title menu: Esc / B closes the game (Quit).
    Title,
    /// A story text or cutscene: Next (Enter / A / E: the skip arrow at the
    /// top right goes to the next page) and Skip.
    Story,
    /// The radio (Hunnigan): Next (the play button) and Skip.
    Radio,
    /// The take screen: a key for each button, no list (take.rs).
    Take,
    /// The case is full: the same (casefull.rs).
    CaseFull,
    /// "You Are Dead": the same (dead.rs).
    Dead,
    /// "Results" after a Mercenary run: the same (results.rs).
    Results,
    /// The merchant, the keypad, a memo, the end of a chapter (round.rs).
    Round,
    /// The Credits: Skip only. The notices after them: Continue only.
    Credits,
    Unlocked,
}

pub struct Screen {
    pub name: &'static str,
    pub kind: Kind,
    pub buttons: &'static [Btn],
    /// Pressed by Esc / B (not in the box's list).
    pub back: Option<Btn>,
    /// Pressed by Enter / A on screens with no box (Story, Radio).
    pub next: Option<Btn>,
    /// The previous and next page arrows (the phone): Q / E, LB / RB.
    pub pages: Option<(Btn, Btn)>,
    /// Left / right adjust the focused row (Settings' sliders).
    pub adjust: bool,
}

/// When the game enables a button that it can grey out. The game decides
/// from its save manager `S = *(0x238d18)` when a screen opens (title
/// 0xaee70, extras 0xa08c8; the result goes to the UI element's byte +0x96
/// through 0x87ee8); `refresh` reads the same fields each pass:
/// - CONTINUE (`fe_MM_Continue`, 0x8b53e): byte S+0x33d and a used record in
///   the list *(S+0x18) (count *(S+0x1c), 0x94 bytes each, used: first byte);
/// - LOAD GAME (`fe_MM_LoadGame`), and Options' Delete Save Data (setup
///   0xa8918): a used record in that list or in the list *(S+0x8) (count
///   *(S+0xc));
/// - Mercenary: byte S+0x319; High scores: *(S+0x2fc) or *(S+0x30c) (its
///   own two rows, setup 0xbcfb8, by one each, and the Load Game screen's
///   by the two lists: menus.rs reads those from the rows themselves).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cond {
    Continue,
    LoadGame,
    Mercenary,
    HighScores,
}

impl Cond {
    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Bit 7: the save manager was read; the others: `Cond::bit`.
static GAME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
const KNOWN: u8 = 0x80;

/// Reads which greyable buttons the game has enabled (see `Cond`).
pub fn refresh(h: &crate::Host) {
    let sm = h.rd32(0x238d18);
    let mut v = 0;
    if sm != 0 {
        // Any used record in a list (pointer, count).
        let used = |list: u32, count: u32| {
            let (a, n) = (h.rd32(list), h.rd32(count));
            a != 0 && n < 256 && (0..n).any(|i| h.rd8(a + i * 0x94) != 0)
        };
        let saves = used(sm + 0x18, sm + 0x1c);
        let others = used(sm + 0x8, sm + 0xc);
        v = KNOWN;
        if h.rd8(sm + 0x33d) != 0 && saves {
            v |= Cond::Continue.bit();
        }
        if saves || others {
            v |= Cond::LoadGame.bit();
        }
        if h.rd8(sm + 0x319) != 0 {
            v |= Cond::Mercenary.bit();
        }
        if h.rd32(sm + 0x2fc) != 0 || h.rd32(sm + 0x30c) != 0 {
            v |= Cond::HighScores.bit();
        }
    }
    GAME.store(v, std::sync::atomic::Ordering::Relaxed);
}

/// The game has this button enabled (not greyed): never focused, stepped
/// onto or hovered otherwise. Unknown (save manager not up yet): enabled.
pub fn enabled(b: &Btn) -> bool {
    let v = GAME.load(std::sync::atomic::Ordering::Relaxed);
    match b.when {
        None => true,
        Some(c) => v & KNOWN == 0 || v & c.bit() != 0,
    }
}

impl Btn {
    const fn when(self, c: Cond) -> Btn {
        Btn { when: Some(c), ..self }
    }
}

pub static TITLE: Screen = Screen {
    name: "title",
    kind: Kind::Title,
    buttons: &[
        b("CONTINUE", 240.0, 98.0, 220.0, 36.0).when(Cond::Continue),
        b("NEW GAME", 240.0, 138.0, 220.0, 36.0),
        b("LOAD GAME", 240.0, 178.0, 220.0, 36.0).when(Cond::LoadGame),
        b("OPTIONS", 240.0, 218.0, 220.0, 36.0),
        b("EXTRAS", 240.0, 258.0, 220.0, 36.0),
    ],
    back: None,
    next: None,
    pages: None,
    adjust: false,
};

pub static DIFFICULTY: Screen = Screen {
    name: "difficulty",
    kind: Kind::Menu,
    buttons: &[
        b("Easy", 240.0, 164.0, 200.0, 36.0),
        b("Normal", 240.0, 204.0, 200.0, 36.0),
        b("Professional", 240.0, 244.0, 200.0, 36.0),
    ],
    back: Some(b("back", 24.0, 295.0, 40.0, 40.0)),
    next: None,
    pages: None,
    adjust: false,
};

pub static STORY: Screen = Screen {
    name: "story",
    kind: Kind::Story,
    buttons: &[],
    // Esc / B: the same skip arrow (the next page; a cutscene ends).
    back: Some(b("skip", 435.0, 45.0, 60.0, 60.0)),
    next: Some(b("skip", 435.0, 45.0, 60.0, 60.0)),
    pages: None,
    adjust: false,
};

/// "Take the ...?" / "You got ...": its buttons are take.rs's.
pub static TAKE: Screen = Screen { name: "take", kind: Kind::Take, buttons: &[], back: None, next: None, pages: None, adjust: false };

/// "You Are Dead": Retry and Quit are dead.rs's.
pub static DEAD: Screen = Screen { name: "dead", kind: Kind::Dead, buttons: &[], back: None, next: None, pages: None, adjust: false };

/// "You do not have enough room to carry this item.": OK and Items are
/// casefull.rs's.
pub static CASE_FULL: Screen = Screen { name: "case full", kind: Kind::CaseFull, buttons: &[], back: None, next: None, pages: None, adjust: false };

pub static RADIO: Screen = Screen {
    name: "radio",
    kind: Kind::Radio,
    buttons: &[],
    back: Some(b("skip", 22.0, 300.0, 40.0, 40.0)),
    next: Some(b("next", 455.0, 300.0, 40.0, 40.0)),
    pages: None,
    adjust: false,
};

pub static OPTIONS: Screen = Screen {
    name: "options",
    kind: Kind::Menu,
    buttons: &[
        b("Settings", 240.0, 124.0, 220.0, 36.0),
        b("Language", 240.0, 165.0, 220.0, 36.0),
        // The port's own, in the place of "Get more" (settings_ui.rs).
        b(crate::settings_ui::NAME, 240.0, 204.4, 220.0, 36.0),
        b("Delete High Scores", 240.0, 244.0, 220.0, 36.0),
        b("Delete Save Data", 240.0, 285.0, 220.0, 36.0).when(Cond::LoadGame),
    ],
    back: Some(b("back", 24.0, 295.0, 40.0, 40.0)),
    next: None,
    pages: None,
    adjust: false,
};

pub static EXTRAS: Screen = Screen {
    name: "extras",
    kind: Kind::Menu,
    buttons: &[
        b("Mercenary", 240.0, 165.0, 220.0, 36.0).when(Cond::Mercenary),
        b("High scores", 240.0, 205.0, 220.0, 36.0).when(Cond::HighScores),
        // The port's own row; "About" is moved down for it (achievements_ui.rs).
        b(crate::achievements_ui::NAME, 240.0, 245.0, 220.0, 36.0),
        b("About", 240.0, 285.0, 220.0, 36.0),
    ],
    back: Some(b("back", 24.0, 295.0, 40.0, 40.0)),
    next: None,
    pages: None,
    adjust: false,
};

/// Extras > Achievements, the port's own page (achievements_ui.rs).
pub static ACHIEVEMENTS: Screen = Screen { name: "achievements", kind: Kind::Menu, buttons: &[], back: None, next: None, pages: None, adjust: false };

/// Options > Recomp settings, the port's own page (settings_ui.rs), at the
/// title and in the phone.
pub static RECOMP: Screen = Screen { name: "recomp settings", kind: Kind::Menu, buttons: &[], back: None, next: None, pages: None, adjust: true };
pub static PHONE_RECOMP: Screen = Screen { name: "phone: recomp settings", kind: Kind::Menu, buttons: &[], back: None, next: None, pages: None, adjust: true };

/// The phone's pages, turned by the arrows at the top; the X at the bottom
/// left closes the phone (Back). gamestate.rs says which page is up.
const PHONE_CLOSE: Btn = b("close", 22.0, 300.0, 44.0, 44.0);
const PHONE_PAGES: (Btn, Btn) = (b("previous page", 22.0, 22.0, 44.0, 44.0), b("next page", 458.0, 22.0, 44.0, 44.0));

pub static PHONE_MAP: Screen = Screen {
    name: "phone: map",
    kind: Kind::Menu,
    // No box: its keys move the map, + and - change floors (phone.rs).
    buttons: &[],
    back: Some(PHONE_CLOSE),
    next: None,
    pages: Some(PHONE_PAGES),
    adjust: false,
};

/// The item list: one stop, the game's selected row (phone.rs reads where it
/// is; at rest the middle of the three slots). Select opens that item's actions, as the
/// game's hand does (`HAND`, not drawn: hud.rs).
pub static PHONE_ITEMS: Screen = Screen {
    name: "phone: items",
    kind: Kind::Menu,
    buttons: &[SELECTED_ROW],
    back: Some(PHONE_CLOSE),
    next: None,
    pages: Some(PHONE_PAGES),
    adjust: false,
};

/// The selected row of the phone's lists in the middle slot, as the box sits
/// on it: the row's fill is y 114 to 154, x 49 to 425 (measured 2026-12-16).
pub const SELECTED_ROW: Btn = b("item", 237.0, 134.0, 372.0, 36.0);

/// The Items page's hand: opens the selected item's actions.
pub const HAND: Btn = b("actions (hand)", 457.0, 296.0, 44.0, 44.0);

/// The Items page's small arrows over and under the list: only pictures in
/// the game (more rows that way). A click there touched a row scrolled out of
/// sight under the header; the port moves the selection instead, as Up / Down
/// do (2026-12-15).
pub const ITEMS_UP: [f32; 4] = [50.0, 56.0, 34.0, 14.0];
pub const ITEMS_DOWN: [f32; 4] = [50.0, 193.0, 34.0, 22.0];
/// The list's three slots: what a touch can choose there.
pub const ITEMS_SLOTS: [f32; 4] = [50.0, 70.0, 382.0, 120.0];

/// The item's actions: up to four rows, as many as the game lists
/// (phone.rs). The first is Use / Equip or Examine, never Discard.
pub static PHONE_ACTIONS: Screen = Screen {
    name: "phone: item actions",
    kind: Kind::Menu,
    buttons: &[b("row 1", 240.0, 90.0, 364.0, 38.0), b("row 2", 240.0, 130.0, 364.0, 38.0), b("row 3", 240.0, 170.0, 364.0, 38.0), b("row 4", 240.0, 210.0, 364.0, 38.0)],
    back: Some(PHONE_CLOSE),
    next: None,
    pages: None,
    adjust: false,
};

/// Examine: text only, Back (to the actions).
pub static PHONE_EXAMINE: Screen = Screen { name: "phone: examine", kind: Kind::Menu, buttons: &[], back: Some(PHONE_CLOSE), next: None, pages: None, adjust: false };

/// The phone's Yes / No dialogs: the box starts on No (the last row).
pub static PHONE_CONFIRM: Screen = Screen {
    name: "phone: confirm",
    kind: Kind::Menu,
    buttons: &[b("row 1", 240.0, 140.0, 364.0, 38.0), b("row 2", 240.0, 180.0, 364.0, 38.0)],
    back: Some(PHONE_CLOSE),
    next: None,
    pages: None,
    adjust: false,
};

/// The title's Yes / No questions (Restore to Default, Delete High Scores,
/// Delete Save Data); starts on No, as the phone's.
pub static CONFIRM: Screen = Screen {
    name: "confirm",
    kind: Kind::Menu,
    buttons: &[b("Yes", 240.0, 171.5, 220.0, 36.0), b("No", 240.0, 211.5, 220.0, 36.0)],
    back: Some(b("back", 24.0, 295.0, 40.0, 40.0)),
    next: None,
    pages: None,
    adjust: false,
};

/// The log: the same list; Read opens the selected note (2026-12-16).
pub static PHONE_LOG: Screen =
    Screen { name: "phone: log", kind: Kind::Menu, buttons: &[SELECTED_ROW], back: Some(PHONE_CLOSE), next: None, pages: Some(PHONE_PAGES), adjust: false };

/// The key items: the same list again; nothing to choose, the selected one's
/// description shows under it.
pub static PHONE_KEYS: Screen =
    Screen { name: "phone: key items", kind: Kind::Menu, buttons: &[SELECTED_ROW], back: Some(PHONE_CLOSE), next: None, pages: Some(PHONE_PAGES), adjust: false };

/// A note opened from the log: Left / Right turn its pages (phone.rs).
pub static PHONE_NOTE: Screen = Screen { name: "phone: note", kind: Kind::Menu, buttons: &[], back: Some(PHONE_CLOSE), next: None, pages: None, adjust: false };

pub static PHONE_OPTIONS: Screen = Screen {
    name: "phone: options",
    kind: Kind::Menu,
    buttons: &[
        // 34 high, for the port's row (settings_ui.rs).
        b("Settings", 240.0, 104.5, 380.0, 32.0),
        b(crate::settings_ui::NAME, 240.0, 138.5, 380.0, 32.0),
        b("Delete High Scores", 240.0, 172.5, 380.0, 32.0),
        b("End game", 240.0, 206.5, 380.0, 32.0),
        b("Quit game", 240.0, 240.5, 380.0, 32.0),
        b("Resume game", 240.0, 274.5, 380.0, 32.0),
    ],
    back: Some(PHONE_CLOSE),
    next: None,
    pages: Some(PHONE_PAGES),
    adjust: false,
};

/// Options > Settings (mock 1): three sliders and the port's Mouse Speed
/// (mouse_speed.rs, which moves the rows), two switches, Restore. The
/// sliders are dragged with the mouse; keys and pads select the rows, and
/// Left / Right move the selected slider a level (sliders.rs).
pub static SETTINGS: Screen = Screen {
    name: "settings",
    kind: Kind::Menu,
    buttons: &[
        settings_row(&mouse_speed::TITLE, 0, "SFX Volume", 120.0),
        settings_row(&mouse_speed::TITLE, 1, "Music Volume", 120.0),
        settings_row(&mouse_speed::TITLE, 2, "Brightness", 120.0),
        settings_row(&mouse_speed::TITLE, 3, crate::mouse_speed::NAME, 120.0),
        // The game takes a touch on the value only (x from about 270): so do
        // the keys, and a click on the name is moved there (input.rs,
        // 2026-12-15; before, Enter / A on these two did nothing).
        settings_row(&mouse_speed::TITLE, 4, "Invert Y-Axis", 360.0),
        settings_row(&mouse_speed::TITLE, 5, "Mirror Controls", 360.0),
        settings_row(&mouse_speed::TITLE, 6, "Restore to Default", 240.0),
    ],
    back: Some(b("back", 24.0, 295.0, 40.0, 40.0)),
    next: None,
    pages: None,
    adjust: true,
};

/// Settings opened from the phone's options: the same rows, a little higher and
/// wider, under the phone's header (measured 2026-12-14).
pub static PHONE_SETTINGS: Screen = Screen {
    name: "phone: settings",
    kind: Kind::Menu,
    buttons: &[
        settings_row(&mouse_speed::PHONE, 0, "SFX Volume", 120.0),
        settings_row(&mouse_speed::PHONE, 1, "Music Volume", 120.0),
        settings_row(&mouse_speed::PHONE, 2, "Brightness", 120.0),
        settings_row(&mouse_speed::PHONE, 3, crate::mouse_speed::NAME, 120.0),
        // On the value, as at the title.
        settings_row(&mouse_speed::PHONE, 4, "Invert Y-Axis", 360.0),
        settings_row(&mouse_speed::PHONE, 5, "Mirror Controls", 360.0),
        settings_row(&mouse_speed::PHONE, 6, "Restore to Default", 240.0),
    ],
    back: Some(PHONE_CLOSE),
    next: None,
    pages: None,
    adjust: true,
};

/// Options > Language.
pub static LANGUAGE: Screen = Screen {
    name: "language",
    kind: Kind::Menu,
    buttons: &[
        row("English", 130.0, 220.0, 73.0, 109.0),
        row("Francais", 130.0, 220.0, 112.0, 148.0),
        row("Italiano", 130.0, 220.0, 152.0, 188.0),
        row("Deutsch", 130.0, 220.0, 192.0, 228.0),
        row("Espanol", 130.0, 220.0, 232.0, 268.0),
        row("Restore to Default", 130.0, 220.0, 272.0, 308.0),
    ],
    back: Some(b("back", 24.0, 295.0, 40.0, 40.0)),
    next: None,
    pages: None,
    adjust: false,
};

/// The row of the language on screen (its place in tutorial.rs LANGUAGES: the
/// rows have the same order), where the box starts on the Language page.
pub fn language_row(language: usize) -> Option<&'static str> {
    LANGUAGE.buttons[..5].get(language).map(|b| b.name)
}

/// The labels too long for their screen's box, by the language on screen
/// (tutorial.rs LANGUAGES: English, French, Italian, German, Spanish; 0: it
/// fits), and the width of the box around them: the letters as measured at
/// 1280x800 and 6 to 10 points each side. Every other label keeps the
/// screen's own box; the game's text is never touched.
const WIDER: [(&str, &str, [f32; 5]); 4] = [
    ("title", "NEW GAME", [0.0, 246.0, 0.0, 0.0, 0.0]),
    ("options", "Delete High Scores", [0.0, 0.0, 298.0, 0.0, 0.0]),
    ("options", "Delete Save Data", [0.0, 0.0, 0.0, 0.0, 278.0]),
    ("language", "Restore to Default", [0.0, 356.0, 244.0, 236.0, 308.0]),
];

/// The screen's buttons with those boxes; None: its own fit.
pub fn fitted(s: &Screen, language: usize) -> Option<Vec<Btn>> {
    let width = |b: &Btn| WIDER.iter().find(|w| w.0 == s.name && w.1 == b.name).map(|w| w.2[language]).filter(|&w| w > 0.0);
    s.buttons.iter().any(|b| width(b).is_some()).then(|| {
        let wider = |b: &Btn| width(b).map_or(*b, |w| Btn { rect: [b.centre().0 - w / 2.0, b.rect[1], w, b.rect[3]], ..*b });
        s.buttons.iter().map(wider).collect()
    })
}

// The Load Game, Mercenary and High Scores menus: their rows come from the
// game (menus.rs), so no places here.

/// Load Game: auto-saves or chapters.
pub static LOAD_GAME: Screen = Screen { name: "load game", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// Select auto-save, Select chapter: a list that scrolls.
pub static SAVE_LIST: Screen = Screen { name: "save list", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// Mercenary: the stage.
pub static MERC_STAGE: Screen = Screen { name: "mercenary: stage", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// Mercenary: the weapon set (starts the run).
pub static MERC_WEAPONS: Screen = Screen { name: "mercenary: weapons", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// Extras > High scores.
pub static HIGH_SCORES: Screen = Screen { name: "high scores", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// The Story Mode scores.
pub static STORY_SCORES: Screen = Screen { name: "story scores", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// A Story Mode score: text only.
pub static STORY_SCORE: Screen = Screen { name: "story score", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// The Mercenary scores: text only.
pub static MERC_SCORES: Screen = Screen { name: "mercenary scores", kind: Kind::Menu, buttons: &[], back: Some(b("back", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };

/// "Results" after a Mercenary run: Retry and Scores are results.rs's.
pub static RESULTS: Screen = Screen { name: "results", kind: Kind::Results, buttons: &[], back: None, next: None, pages: None, adjust: false };

/// Extras > About: text only, Back.
pub static ABOUT: Screen = Screen {
    name: "about",
    kind: Kind::Menu,
    buttons: &[],
    back: Some(b("back", 24.0, 295.0, 40.0, 40.0)),
    next: None,
    pages: None,
    adjust: false,
};

// The screens with round buttons of the port's (round.rs).
pub static SHOP_MENU: Screen = Screen { name: "merchant: menu", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static SHOP_BUY: Screen = Screen { name: "merchant: buy", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static SHOP_SELL: Screen = Screen { name: "merchant: sell", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static SHOP_WEAPONS: Screen = Screen { name: "merchant: weapons", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static SHOP_UPGRADES: Screen = Screen { name: "merchant: upgrades", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static SHOP_ASK: Screen = Screen { name: "merchant: question", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static SHOP_MESSAGE: Screen = Screen { name: "merchant: message", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static KEYPAD: Screen = Screen { name: "keypad", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static MEMO: Screen = Screen { name: "memo", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static CHAPTER_END: Screen = Screen { name: "chapter end", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };
pub static MESSAGE: Screen = Screen { name: "message", kind: Kind::Round, buttons: &[], back: None, next: None, pages: None, adjust: false };

/// The Credits: Esc / B skips them. The notices after them (Mercenary mode
/// unlocked, items carried over): Enter / A goes on. The same round X of the
/// game, not drawn; the bar's entry takes the click.
pub static CREDITS: Screen = Screen { name: "credits", kind: Kind::Credits, buttons: &[], back: Some(b("skip", 24.0, 295.0, 40.0, 40.0)), next: None, pages: None, adjust: false };
pub static UNLOCKED: Screen = Screen { name: "unlocked", kind: Kind::Unlocked, buttons: &[], back: None, next: Some(b("continue", 24.0, 295.0, 40.0, 40.0)), pages: None, adjust: false };
pub static CARRIED: Screen = Screen { name: "carried over", kind: Kind::Unlocked, buttons: &[], back: None, next: Some(b("continue", 24.0, 295.0, 40.0, 40.0)), pages: None, adjust: false };

#[cfg(test)]
mod tests {
    use super::*;

    const HAVE: [&Screen; 3] = [&TITLE, &OPTIONS, &LANGUAGE];

    #[test]
    fn only_the_long_labels_get_a_wider_box() {
        let mut found = 0;
        for s in HAVE {
            for language in 0..5 {
                let Some(v) = fitted(s, language) else { continue };
                assert_eq!(v.len(), s.buttons.len());
                for (new, old) in v.iter().zip(s.buttons) {
                    assert_eq!((new.name, new.when, new.press_at()), (old.name, old.when, old.press_at()));
                    if new.rect != old.rect {
                        found += 1;
                        assert_eq!((new.rect[1], new.rect[3]), (old.rect[1], old.rect[3]));
                        // Clear of the keys at the left (to x 46) and in the picture.
                        assert!(new.rect[2] > old.rect[2] && new.rect[0] > 50.0 && new.rect[0] + new.rect[2] < 430.0);
                    }
                }
            }
        }
        // Each width in the table belongs to a button there is.
        assert_eq!(found, WIDER.iter().flat_map(|w| w.2).filter(|&w| w > 0.0).count());
    }

    #[test]
    fn the_language_page_starts_on_the_language_on_screen() {
        let rows: Vec<_> = (0..5).filter_map(language_row).collect();
        assert_eq!(rows, ["English", "Francais", "Italiano", "Deutsch", "Espanol"]);
        assert_eq!(language_row(5), None);
    }

    #[test]
    fn the_other_screens_and_languages_are_as_they_were() {
        assert!(HAVE.iter().all(|s| fitted(s, 0).is_none()), "English");
        for language in 0..5 {
            for s in [&DIFFICULTY, &EXTRAS, &CONFIRM, &SETTINGS, &PHONE_OPTIONS] {
                assert!(fitted(s, language).is_none());
            }
        }
        assert!([2, 3, 4].iter().all(|&l| fitted(&TITLE, l).is_none()));
    }
}
