//! The take screen ("Take the Green Herb?" / "You got $100") and the radio's
//! two buttons, drawn the port's way (approved 2026-12-14: option A, the
//! buttons centred low). Both are built as the frame is presented, from what
//! the game did in that frame, so they are right from the first frame to the
//! last; hud.rs leaves out the game's own buttons.
//!
//! The take screen is the in-game frame "ConfirmPickupFrame" `T`, handler
//! 0xcb258(T, msg): message kind 1 opens it (0xcb0bc fills it in), 2 closes
//! it, 3 comes every step. Byte T+0xc4 is set when the item is taken already
//! ("You got..."); T+0xdc, +0xe0, +0xe4 hold what its button slots do (a slot not used keeps
//! its last value; the hand is always the first): 0 OK,
//! 1 the hand (use it now: only if the item can be), 2 take, 3 leave, 4
//! nothing. 0xcb560(T, choice, msg) does a choice, whatever pressed it; the
//! port calls that itself on a step's message, never by touch.
//!
//! The in-game frames' owner "IngameFrame", handler 0xded7c(F, msg): the
//! message's virtual +0x10 is the frame in charge (0 the HUD, so play, also
//! while Leon climbs; 2 the take screen, 5 rankings, 6 game over, ...).

use crate::actions::{self, Pad, Scheme};
use crate::gfx::Ui;
use crate::glyphs::{self, Glyph, PLATE as PLATE_KEY};
use crate::labels::{self, Word};
use crate::palette::{rgba, ACCENT_HI, INK, WHITE};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const HANDLER: u32 = 0xcb258;
const DO_CHOICE: u32 = 0xcb560;
const INGAME: u32 = 0xded7c;
/// The handler of the game's list menus (title, options, load, delete,
/// difficulty, high scores...), every step while one is up.
const LIST_MENU: u32 = 0xc5cc4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Ok = 0,
    Use = 1,
    Take = 2,
    Leave = 3,
}

/// What the screen offers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// "Take the ...?"; with the hand or not.
    Ask { hand: bool },
    /// "You got ...".
    Got,
}

impl State {
    /// The buttons, left to right: what each does, its x centre.
    pub fn buttons(self) -> &'static [(Act, f32)] {
        match self {
            State::Ask { hand: false } => &[(Act::Take, 188.0), (Act::Leave, 292.0)],
            State::Ask { hand: true } => &[(Act::Take, 136.0), (Act::Use, 240.0), (Act::Leave, 344.0)],
            State::Got => &[(Act::Ok, 240.0)],
        }
    }
}

static OBJECT: AtomicU32 = AtomicU32::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);
/// Times it opened.
static SERIAL: AtomicU32 = AtomicU32::new(0);
/// Frame (+1) of its last message; of its close.
static LAST: AtomicU64 = AtomicU64::new(0);
static CLOSED: AtomicU64 = AtomicU64::new(0);
/// The choice asked for (+1), and the opening it was asked in.
static CHOICE: AtomicU32 = AtomicU32::new(0);
static CHOICE_IN: AtomicU32 = AtomicU32::new(0);
/// The in-game frame in charge (+1), and the frame it was read in (+1).
static FRAME: AtomicU32 = AtomicU32::new(0);
static FRAME_AT: AtomicU64 = AtomicU64::new(0);
static OWNER: AtomicU32 = AtomicU32::new(0);
static LIST_AT: AtomicU64 = AtomicU64::new(0);
/// The button under the pointer (+1), from input.rs.
static HOVER: AtomicU32 = AtomicU32::new(0);

pub fn hooks() -> [u32; 3] {
    [HANDLER, INGAME, LIST_MENU]
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if addr != HANDLER && addr != INGAME && addr != LIST_MENU {
        return;
    }
    let (object, msg) = (c.r[0], c.r[1]);
    let vt = h.rd32(msg);
    let kind = crate::guest_call(c, h.rd32(vt + 0x18), &[msg]);
    if addr == LIST_MENU {
        // A menu closed gets other messages too (a cutscene starts).
        if kind == 3 {
            LIST_AT.store(frame + 1, Relaxed);
        }
        return;
    }
    if addr == INGAME {
        if kind == 3 {
            let f = crate::guest_call(c, h.rd32(vt + 0x10), &[msg]);
            if FRAME.swap(f.wrapping_add(1), Relaxed) != f.wrapping_add(1) {
                crate::input::log_line(&format!("in-game frame {f}, frame {frame}"));
            }
            FRAME_AT.store(frame + 1, Relaxed);
            OWNER.store(object, Relaxed);
        }
        return;
    }
    match kind {
        1 => {
            OBJECT.store(object, Relaxed);
            CHOICE.store(0, Relaxed);
            HOVER.store(0, Relaxed);
            SERIAL.fetch_add(1, Relaxed);
            LAST.store(frame + 1, Relaxed);
            OPEN.store(true, Relaxed);
            crate::input::log_line(&format!("take screen opens, frame {frame}"));
        }
        2 => {
            if OPEN.swap(false, Relaxed) {
                CLOSED.store(frame + 1, Relaxed);
                crate::input::log_line(&format!("take screen closes, frame {frame}"));
            }
        }
        3 if OPEN.load(Relaxed) => {
            LAST.store(frame + 1, Relaxed);
            let choice = CHOICE.swap(0, Relaxed);
            if choice != 0 && CHOICE_IN.load(Relaxed) == SERIAL.load(Relaxed) {
                crate::guest_call(c, DO_CHOICE, &[object, choice - 1, msg]);
            }
        }
        _ => {}
    }
}

/// A level is running (its frames' owner stepped in the last few frames): not
/// the title, nor the scene behind the logos before it.
pub fn in_level(frame: u64) -> bool {
    let at = FRAME_AT.load(Relaxed);
    at != 0 && at + 5 > frame
}

/// The take screen is up (its last step was in the last few frames).
pub fn up(frame: u64) -> bool {
    OPEN.load(Relaxed) && LAST.load(Relaxed) + 10 > frame
}

/// Which opening of the screen this is.
pub fn serial() -> u32 {
    SERIAL.load(Relaxed)
}

/// What it offers, as the game has it.
pub fn state(h: &Host) -> State {
    let t = OBJECT.load(Relaxed);
    if h.rd8(t + 0xc4) != 0 {
        State::Got
    } else {
        State::Ask { hand: h.rd32(t + 0xdc) == Act::Use as u32 }
    }
}

/// Does a button, on the game's next step.
pub fn choose(a: Act) {
    CHOICE_IN.store(serial(), Relaxed);
    CHOICE.store(a as u32 + 1, Relaxed);
}

pub fn set_hover(a: Option<Act>) {
    HOVER.store(a.map_or(0, |a| a as u32 + 1), Relaxed);
}

/// The game's own buttons aren't drawn: while it is up and as it closes.
pub fn hide_buttons(frame: u64) -> bool {
    let closed = CLOSED.load(Relaxed);
    up(frame) || (closed != 0 && closed + 30 > frame)
}

/// A frame of the game that waits for the player, without a table in
/// screens.rs: a list menu, or an in-game frame with buttons (rankings, game
/// over, demo over, chapter end, case full, memo).
pub fn waits(frame: u64) -> bool {
    let recent = |a: &AtomicU64| a.load(Relaxed) != 0 && a.load(Relaxed) + 5 > frame;
    recent(&LIST_AT) || (recent(&FRAME_AT) && matches!(FRAME.load(Relaxed), 3 | 6 | 7 | 8 | 9 | 12 | 13))
}

/// The in-game frames' owner F (0: no level yet).
pub fn owner() -> u32 {
    OWNER.load(Relaxed)
}

/// The HUD's frame is in charge: play, and the moves that leave the player's
/// update (climbs, drops, jumps).
pub fn hud_frame(frame: u64) -> bool {
    FRAME_AT.load(Relaxed) + 5 > frame && matches!(FRAME.load(Relaxed), 1 | 2)
}

// ---------------------------------------------------------------- drawing

const CY: f32 = 258.0;
const D: f32 = 44.0;
const PLATE: (f32, f32) = (284.0, 24.0);
const LINE_Y: f32 = 296.0;
const KEY: f32 = 20.0;
const PAD: f32 = 8.0;
const GAP: f32 = 6.0;
const LABEL: f32 = 16.0;
const FADE: f64 = 0.2;
const TOP: f32 = CY - D / 2.0;

impl Act {
    fn word(self) -> Word {
        [Word::Ok, Word::Use, Word::Take, Word::LeaveItem][self as usize]
    }

    /// Its key: the player's Interact takes (OK is the fixed Select), his
    /// Reload uses.
    fn key(self, scheme: Scheme) -> Glyph {
        match self {
            Act::Ok => fixed(scheme, "E", "A"),
            Act::Take => glyphs::take(scheme),
            Act::Use => glyphs::uses(scheme),
            Act::Leave => fixed(scheme, "Esc", "B"),
        }
    }

    /// Its icon's cell of the HUD sheet: tick, hand, X.
    fn cell(self) -> (f32, f32) {
        match self {
            Act::Ok | Act::Take => (6.0, 1.0),
            Act::Use => (0.0, 0.0),
            Act::Leave => (7.0, 2.0),
        }
    }
}

/// Instead of a cell of the sheet: a case in the buttons' ring (Items).
pub const CASE: (f32, f32) = (-1.0, -1.0);

/// The Items page's case, `w` wide, centred at a point: its body, and the
/// handle in three pieces.
pub fn case_icon(at: (f32, f32), w: f32, c: [f32; 4]) -> Vec<Ui> {
    let p = |x: f32, y: f32| (at.0 + (x - 0.5) * w, at.1 + (y - 0.3725) * w);
    let poly = |v: &[(f32, f32)]| Ui::Poly(v.iter().map(|q| p(q.0, q.1)).collect(), c, c);
    let (x, y) = p(0.0, 0.153);
    vec![
        Ui::RoundRect([x, y, w, 0.592 * w], 0.05 * w, c, c),
        poly(&[(0.27, 0.16), (0.32, 0.03), (0.36, 0.0), (0.4, 0.06), (0.37, 0.16)]),
        poly(&[(0.36, 0.0), (0.64, 0.0), (0.6, 0.06), (0.4, 0.06)]),
        poly(&[(0.73, 0.16), (0.68, 0.03), (0.64, 0.0), (0.6, 0.06), (0.63, 0.16)]),
    ]
}

/// One of a screen's buttons in the low row: the icon, its plate with label
/// and key (the dead screen's and the full case's too, dead.rs, casefull.rs).
pub struct Low {
    pub word: Word,
    /// The word's size (LABEL in English).
    pub size: f32,
    pub key: Glyph,
    pub cell: (f32, f32),
    pub glow: bool,
}

/// Room for a word on such a plate; beside Esc's key, which is wider.
pub const ROOM: f32 = 58.0;
pub const ROOM_ESC: f32 = 53.0;

/// A key and a face button that never change.
pub fn fixed(scheme: Scheme, key: &str, face: &'static str) -> Glyph {
    match scheme {
        Scheme::Keyboard => Glyph::key(key),
        Scheme::Controller => Glyph::Face(face),
    }
}

/// Between two plates; with the smallest words.
const BETWEEN: f32 = 6.0;
const BETWEEN_SMALL: f32 = 3.4;
/// The first plate starts right of this (the rail's gutter).
const FIRST: f32 = 50.0;

/// The size of a row's words with the player's keys: `size`, as with the usual
/// ones, or smaller until the plates keep apart.
pub fn fit(size: f32, row: &[(Word, &Glyph, f32)], usual: &[&str]) -> f32 {
    if row.iter().zip(usual).all(|(r, u)| r.1.w_in(PLATE_KEY) <= actions::key_w(u, KEY).max(KEY)) {
        return size;
    }
    let fits = |s: f32| {
        let w = |r: &(Word, &Glyph, f32)| 2.0 * PAD + GAP + crate::gfx::label_width(r.0.text(), s) + r.1.w_in(PLATE_KEY);
        let apart = if s > 12.0 { BETWEEN } else { BETWEEN_SMALL };
        row[0].2 - w(&row[0]) / 2.0 >= FIRST && row.windows(2).all(|p| p[1].2 - p[0].2 - (w(&p[0]) + w(&p[1])) / 2.0 >= apart)
    };
    let mut s = size;
    while s > 12.0 && !fits(s) {
        s = (s - 1.0).max(12.0);
    }
    s
}

impl Low {
    /// The plate: x, width (and the key's width).
    fn plate(&self, cx: f32) -> (f32, f32, f32) {
        let k = self.key.w_in(PLATE_KEY).max(KEY);
        let w = PAD + crate::gfx::label_width(self.word.text(), self.size) + GAP + k + PAD;
        (cx - w / 2.0, w, k)
    }

    /// Its mouse target: icon and plate together.
    pub fn target(&self, cx: f32) -> [f32; 4] {
        let (x, w, _) = self.plate(cx);
        let w2 = w.max(D);
        [x - (w2 - w) / 2.0, TOP, w2, PLATE.0 + PLATE.1 - TOP]
    }

    pub fn draw(&self, ui: &mut Vec<Ui>, cx: f32) {
        let (x, w, k) = self.plate(cx);
        ui.push(Ui::Rect([x, PLATE.0, w, PLATE.1], rgba(INK, 0.5)));
        ui.push(Ui::Rect([x, PLATE.0 + PLATE.1 - 1.0, w, 1.0], rgba(ACCENT_HI, 1.0)));
        if self.glow {
            crate::interact::glow(ui, (cx, CY), D);
        }
        ui.push(Ui::Circle((cx, CY), D / 2.0 * 0.86, rgba(INK, 0.35)));
        let c = rgba(WHITE, 0.86);
        if self.cell == CASE {
            // The sheet's own grey, as its icons beside it.
            let c = [0.584, 0.616, 0.616, 1.0];
            ui.push(Ui::Ring((cx, CY), 18.5, 21.6, c, c));
            ui.extend(case_icon((cx, CY - 0.6), 20.4, c));
        } else {
            ui.push(cell_icon(self.cell, (cx, CY), D, c));
        }
        ui.push(Ui::Label((x + PAD, LINE_Y), self.word.text().into(), self.size, rgba(WHITE, 1.0)));
        self.key.draw_in(ui, (x + w - PAD - k / 2.0, LINE_Y), PLATE_KEY);
    }
}

/// The question's three buttons, wherever there is a hand.
const ASKED: [(Act, f32); 3] = [(Act::Take, 136.0), (Act::Use, 240.0), (Act::Leave, 344.0)];

fn low(a: Act, scheme: Scheme) -> Low {
    // One size for the question's buttons, with the hand or without.
    let size = labels::size(LABEL, &[(Word::Take, ROOM), (Word::Use, ROOM), (Word::LeaveItem, ROOM_ESC)]);
    let keys = ASKED.map(|(a, _)| a.key(scheme));
    let row = [0, 1, 2].map(|i| (ASKED[i].0.word(), &keys[i], ASKED[i].1));
    let size = fit(size, &row, &["E", "R", "Esc"]);
    Low { word: a.word(), size, key: a.key(scheme), cell: a.cell(), glow: matches!(a, Act::Take | Act::Ok) }
}

/// A button's mouse target.
pub fn target(a: Act, cx: f32, scheme: Scheme) -> [f32; 4] {
    low(a, scheme).target(cx)
}

/// The button at a point.
pub fn at(s: State, scheme: Scheme, (x, y): (f32, f32)) -> Option<Act> {
    s.buttons().iter().find(|&&(a, cx)| {
        let r = target(a, cx, scheme);
        x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
    }).map(|b| b.0)
}

fn cell_icon(cell: (f32, f32), at: (f32, f32), d: f32, c: [f32; 4]) -> Ui {
    Ui::Icon([at.0 - d / 2.0, at.1 - d / 2.0, d, d], [cell.0 * 64.0, cell.1 * 64.0, 64.0, 64.0], c)
}

/// The group's fades: each state shown lately and how visible it is.
static SHOWN: Mutex<(Vec<(State, f32)>, f64)> = Mutex::new((Vec::new(), 0.0));

fn fade(list: &mut Vec<(State, f32)>, now: Option<State>, step: f32) {
    if let Some(s) = now {
        if !list.iter().any(|e| e.0 == s) {
            list.push((s, 0.0));
        }
    }
    for e in list.iter_mut() {
        e.1 = if Some(e.0) == now { (e.1 + step).min(1.0) } else { e.1 - step };
    }
    list.retain(|e| e.1 > 0.0 || Some(e.0) == now);
}

/// The group is still on the screen (fading too): no interact prompt, which
/// has the same place.
pub fn visible() -> bool {
    !SHOWN.lock().unwrap().0.is_empty()
}

/// The take screen's buttons for the frame being presented, and the box under
/// the pointer.
pub fn frame(h: &Host, now: f64, frame: u64, scheme: Scheme) -> (Vec<Ui>, Option<[f32; 4]>) {
    let open = up(frame).then(|| state(h));
    let mut g = SHOWN.lock().unwrap();
    let dt = if g.1 == 0.0 { 0.0 } else { (now - g.1).clamp(0.0, 0.1) };
    g.1 = now;
    fade(&mut g.0, open, (dt / FADE) as f32);
    let mut ui = Vec::new();
    for &(s, vis) in &g.0 {
        let mut one = Vec::new();
        for &(a, cx) in s.buttons() {
            low(a, scheme).draw(&mut one, cx);
        }
        ui.extend(one.into_iter().map(|u| u.faded(vis)));
    }
    let hover = HOVER.load(Relaxed);
    let focus = open.and_then(|s| s.buttons().iter().find(|b| b.0 as u32 + 1 == hover)).map(|&(a, cx)| target(a, cx, scheme));
    (ui, focus)
}

// ---------------------------------------------------------------- radio

pub const SKIP: usize = 0;
#[cfg(test)]
pub const NEXT: usize = 1;
/// The radio's buttons: cell of the sheet, the game's place, the port's.
const RADIO: [((i32, i32), (f32, f32), (f32, f32)); 2] = [((6, 0), (23.0, 297.0), (23.0, 250.0)), ((4, 3), (457.0, 297.0), (457.0, 250.0))];
const RADIO_D: f32 = 45.3;
/// Their plates (42 x 40) start here.
const RADIO_PLATE: [f32; 2] = [2.0, 436.0];
const RADIO_WORDS: [Word; 2] = [Word::SkipRadio, Word::NextRadio];
/// The game's colour for these icons.
const RADIO_TINT: [f32; 3] = [224.0 / 255.0, 247.0 / 255.0, 249.0 / 255.0];
/// The frame (+1) the game last drew each in.
static DRAWN: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];

/// Which radio button a triangle of the sheet belongs to (at its old place).
pub fn radio_button(cell: (i32, i32), at: (f32, f32)) -> Option<usize> {
    RADIO.iter().position(|b| b.0 == cell && (at.0 - b.1 .0).abs() < 30.0 && (at.1 - b.1 .1).abs() < 30.0)
}

/// The game drew radio button `i` in this frame (and hud.rs left it out).
pub fn radio_drawn(i: usize, frame: u64) {
    DRAWN[i].store(frame + 1, Relaxed);
}

/// The radio button at a point: the button and its plate together.
pub fn radio_at(p: (f32, f32), frame: u64) -> Option<usize> {
    (0..2).find(|&i| {
        let x = RADIO_PLATE[i];
        DRAWN[i].load(Relaxed) + 3 > frame
            && (((p.0 - RADIO[i].2 .0).powi(2) + (p.1 - RADIO[i].2 .1).powi(2)).sqrt() <= RADIO_D / 2.0 || (p.0 >= x && p.0 < x + 42.0 && p.1 >= 250.0 && p.1 < 316.0))
    })
}

/// The box on a radio button: inside its plate (round both it would be cut
/// at the screen's edge).
pub fn radio_box(i: usize) -> [f32; 4] {
    [RADIO_PLATE[i] + 3.4, 279.4, 35.2, 33.2]
}

/// The radio's buttons with their keys, for the frame being presented: each
/// one only if the game drew it.
pub fn radio(frame: u64, scheme: Scheme) -> Vec<Ui> {
    let size = labels::size(LABEL, &RADIO_WORDS.map(|w| (w, crate::round::ROOM)));
    let mut ui = Vec::new();
    for (i, (key, pad, word)) in [("Esc", "B", RADIO_WORDS[0]), ("E", "A", RADIO_WORDS[1])].into_iter().enumerate() {
        if DRAWN[i].load(Relaxed) != frame + 1 {
            continue;
        }
        let (cell, _, at) = RADIO[i];
        ui.push(cell_icon((cell.0 as f32, cell.1 as f32), at, RADIO_D, rgba(RADIO_TINT, 1.0)));
        let x = RADIO_PLATE[i];
        ui.push(Ui::Rect([x, 276.0, 42.0, 40.0], rgba(INK, 0.5)));
        ui.push(Ui::Rect([x, 315.0, 42.0, 1.0], rgba(ACCENT_HI, 1.0)));
        ui.extend(actions::prompt(scheme, key, Pad::Face(pad), (at.0, 289.0), actions::PROMPT));
        let w = crate::gfx::label_width(word.text(), size);
        ui.push(Ui::Label((at.0 - w / 2.0, 304.0), word.text().into(), size, rgba(WHITE, 1.0)));
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_and_targets() {
        let t2 = State::Ask { hand: true };
        assert_eq!(t2.buttons().len(), 3);
        let k = Scheme::Controller;
        assert_eq!(at(t2, k, (136.0, 258.0)), Some(Act::Take));
        assert_eq!(at(t2, k, (240.0, 300.0)), Some(Act::Use));
        assert_eq!(at(t2, k, (344.0, 237.0)), Some(Act::Leave));
        // The game's own places, hidden: nothing.
        for p in [(435.0, 113.0), (435.0, 194.0), (435.0, 275.0)] {
            assert_eq!(at(t2, k, p), None);
        }
        assert_eq!(at(State::Got, k, (188.0, 258.0)), None);
        let r = target(Act::Ok, 240.0, k);
        assert!(r[2] >= 44.0 && (r[0] + r[2] / 2.0 - 240.0).abs() < 1e-3);
    }

    #[test]
    fn states_fade_over_each_other() {
        let mut l = Vec::new();
        for _ in 0..20 {
            fade(&mut l, Some(State::Got), 0.1);
        }
        assert_eq!(l, vec![(State::Got, 1.0)]);
        fade(&mut l, Some(State::Ask { hand: false }), 0.1);
        assert_eq!(l.len(), 2);
        for _ in 0..12 {
            fade(&mut l, None, 0.1);
        }
        assert!(l.is_empty());
    }

    #[test]
    fn radio_buttons() {
        assert_eq!(radio_button((6, 0), (15.0, 289.0)), Some(SKIP));
        assert_eq!(radio_button((4, 3), (465.0, 305.0)), Some(NEXT));
        // The story's skip arrow, the phone's next page.
        assert_eq!(radio_button((6, 0), (423.0, 33.0)), None);
        assert_eq!(radio_button((4, 3), (449.0, 15.0)), None);
        radio_drawn(NEXT, 100);
        assert_eq!(radio_at((457.0, 240.0), 101), Some(NEXT));
        assert_eq!(radio_at((440.0, 300.0), 101), Some(NEXT));
        assert_eq!(radio_at((440.0, 300.0), 110), None);
        assert_eq!(radio_at((23.0, 250.0), 101), None);
        assert_eq!(radio_box(NEXT), [439.4, 279.4, 35.2, 33.2]);
    }
}
