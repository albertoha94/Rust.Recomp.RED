//! The screens whose own round buttons the port draws smaller and higher,
//! with a key on a plate under each (approved 2026-12-16): the merchant
//! (shop.rs), the security keypad (keypad.rs), a picked-up memo, the end
//! of a chapter and a message in a level (notes.rs).
//!
//! Each gives a `View`: what it has on the screen at this moment, read from
//! the game. It is drawn as the frame is presented, so it is right from the
//! first frame to the last; hud.rs leaves out the game's own buttons and
//! input.rs gives them no clicks. What the player chooses is done by the game
//! itself on its next step, never by a touch.

use crate::actions::{self, Act as Rail, Confirm, Pad, Scheme};
use crate::bindings::Action;
use crate::gfx::Ui;
use crate::glyphs;
use crate::labels::{self, Word};
use crate::palette::{rgba, ACCENT_HI, INK, WHITE};
use crate::screens::Screen;
use crate::{keypad, notes, shop, Host};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

/// The round buttons' size, the plates' height, the fade over the level.
const D: f32 = 45.3;
const PLATE_H: f32 = 40.0;
const FADE: f64 = 0.2;
/// The actions bar over a round button at the left.
const RAIL: (f32, f32) = (2.0, 222.0);

/// Icon colours (the sheet's own white is 195): on the menu's screens as the
/// radio's, dimmed under a question or message, over the level.
pub const MENU: [f32; 3] = [224.0 / 255.0, 247.0 / 255.0, 249.0 / 255.0];
pub const DIMMED: [f32; 3] = [191.0 / 255.0, 199.0 / 255.0, 200.0 / 255.0];
pub const LEVEL: [f32; 3] = [190.0 / 255.0, 192.0 / 255.0, 192.0 / 255.0];

/// What a round button does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Leave, Back, Close.
    Back,
    /// Buy, Sell, Tune up, Select, Continue.
    Go,
    /// The keypad's field.
    Clear,
    /// A memo's pages.
    Prev,
    Next,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Button {
    pub act: Act,
    /// The icon's cell of the HUD sheet, its colour and centre.
    pub cell: (f32, f32),
    pub tint: [f32; 3],
    pub at: (f32, f32),
    /// The plate's width, its word and the word's size.
    pub w: f32,
    pub word: Word,
    pub size: f32,
    /// At the screen's edge: the box goes inside the plate.
    pub edge: bool,
}

impl Button {
    fn plate(&self) -> [f32; 4] {
        [self.at.0 - self.w / 2.0, self.at.1 + 26.0, self.w, PLATE_H]
    }

    /// The round button or its plate; over the level all of the box around
    /// both, which is what lights up there.
    fn hit(&self, (x, y): (f32, f32)) -> bool {
        if !self.edge {
            let b = self.focus();
            return x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3];
        }
        let p = self.plate();
        (x - self.at.0).hypot(y - self.at.1) <= D / 2.0 || (x >= p[0] && x < p[0] + p[2] && y >= self.at.1 && y < p[1] + p[3])
    }

    /// The box under the pointer.
    fn focus(&self) -> [f32; 4] {
        let p = self.plate();
        if self.edge {
            return [p[0] + 3.4, p[1] + 3.4, p[2] - 6.8, 33.2];
        }
        let (w, top) = (self.w.max(D), self.at.1 - D / 2.0);
        [self.at.0 - w / 2.0, top, w, p[1] + p[3] - top]
    }

    fn draw(&self, ui: &mut Vec<Ui>, scheme: Scheme, confirm: Confirm) {
        let (cx, cy) = self.at;
        let p = self.plate();
        ui.push(Ui::Icon([cx - D / 2.0, cy - D / 2.0, D, D], [self.cell.0 * 64.0, self.cell.1 * 64.0, 64.0, 64.0], rgba(self.tint, 1.0)));
        ui.push(Ui::Rect(p, rgba(INK, 0.5)));
        ui.push(Ui::Rect([p[0], p[1] + PLATE_H - 1.0, p[2], 1.0], rgba(ACCENT_HI, 1.0)));
        let key = (cx, p[1] + 13.0);
        match self.act {
            Act::Back => ui.extend(actions::prompt(scheme, "Esc", Pad::Face("B"), key, actions::PROMPT)),
            Act::Go => ui.extend(actions::prompt(scheme, confirm.key(), Pad::Face("A"), key, actions::PROMPT)),
            // The left face button (a Switch's Y); the long key a little lower.
            Act::Clear => {
                let left = if actions::device() == actions::Device::Switch { "Y" } else { "X" };
                let h = if scheme == Scheme::Keyboard { 14.0 } else { actions::PROMPT };
                ui.extend(actions::prompt(scheme, "Backspace", Pad::Face(left), key, h));
            }
            // The player's page keys, Q / E, LB / RB (mock approved 2026-12-20); the arrows and the
            // D-pad still turn pages too.
            Act::Prev => ui.extend(glyphs::prompt(scheme, Action::PrevPage, key, actions::PROMPT)),
            Act::Next => ui.extend(glyphs::prompt(scheme, Action::NextPage, key, actions::PROMPT)),
        }
        let w = crate::gfx::label_width(self.word.text(), self.size);
        ui.push(Ui::Label((cx - w / 2.0, p[1] + 28.0), self.word.text().into(), self.size, rgba(WHITE, 1.0)));
    }
}

/// The round X of the merchant and the keypad, bottom left.
pub const fn x_left(word: Word, tint: [f32; 3]) -> Button {
    Button { act: Act::Back, cell: (7.0, 2.0), tint, at: (23.0, 250.0), w: 42.0, word, size: 16.0, edge: true }
}

/// Room for a word on a plate at the screen's edge.
pub const ROOM: f32 = 40.0;

/// The size of the words on a page's two plates: one for both, also while
/// only one is there. English: each its own.
pub fn pair(buttons: &mut [Button], words: &[(Word, f32)]) {
    if !labels::english() {
        let size = labels::size(16.0, words);
        buttons.iter_mut().for_each(|b| b.size = size);
    }
}

/// How the keys move on a screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    None,
    /// Up / Down, a row at a time.
    Rows,
    /// The same, and three rows at a time.
    Pages,
    /// The keypad: all four ways.
    Grid,
    /// A memo: Left / Right turn its pages.
    Turn,
}

/// What is on the screen now.
#[derive(Clone, Debug)]
pub struct View {
    pub buttons: Vec<Button>,
    pub rail: Vec<Rail>,
    pub nav: Nav,
    /// The box.
    pub focus: Option<[f32; 4]>,
    /// What a click chooses at once, by index.
    pub rows: Vec<[f32; 4]>,
    /// The box follows the pointer over `rows`.
    pub hover: bool,
    /// Where the game takes touches itself (a list: select, drag).
    pub touch: Option<[f32; 4]>,
    /// Over the level: fades in and out.
    pub fade: bool,
    /// The key shown for Go and Select, and whether E does them.
    pub confirm: Confirm,
    /// One button, for every key that answers or leaves.
    pub any: bool,
}

impl View {
    pub fn new() -> View {
        View { buttons: Vec::new(), rail: Vec::new(), nav: Nav::None, focus: None, rows: Vec::new(), hover: false, touch: None, fade: false, confirm: Confirm::E, any: false }
    }

    pub fn button_at(&self, p: (f32, f32)) -> Option<Act> {
        self.buttons.iter().find(|b| b.hit(p)).map(|b| b.act)
    }

    pub fn has(&self, a: Act) -> bool {
        self.buttons.iter().any(|b| b.act == a)
    }
}

/// What input.rs asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cmd {
    Act(Act),
    /// Along the list, by rows.
    Move(i32),
    /// Chooses row `n` (the keypad: presses that key).
    Row(usize),
}

pub fn screen(frame: u64) -> Option<&'static Screen> {
    shop::screen(frame).or_else(|| keypad::screen(frame)).or_else(|| notes::screen(frame))
}

pub fn up(frame: u64) -> bool {
    screen(frame).is_some()
}

/// Counts the openings (a new page too), so a key or click meant for one
/// never reaches the next.
static SERIAL: AtomicU32 = AtomicU32::new(0);

pub fn serial() -> u32 {
    SERIAL.load(Relaxed)
}

pub fn opened() -> u32 {
    HOVER.store(0, Relaxed);
    SERIAL.fetch_add(1, Relaxed) + 1
}

static QUEUE: Mutex<Vec<(u32, Cmd)>> = Mutex::new(Vec::new());

/// Asks for something on the game's next step of the page up now.
pub fn ask(c: Cmd) {
    let mut q = QUEUE.lock().unwrap();
    let now = serial();
    q.retain(|e| e.0 == now);
    if q.len() < 16 {
        q.push((now, c));
    }
}

/// What was asked for on this page (opening `serial`).
pub fn take(serial: u32) -> Vec<Cmd> {
    std::mem::take(&mut *QUEUE.lock().unwrap()).into_iter().filter(|e| e.0 == serial).map(|e| e.1).collect()
}

pub fn view(h: &Host, frame: u64) -> Option<View> {
    shop::view(h, frame).or_else(|| keypad::view(h, frame)).or_else(|| notes::view(h, frame))
}

/// The button under the pointer (+1), from input.rs.
static HOVER: AtomicU32 = AtomicU32::new(0);

pub fn set_hover(a: Option<Act>) {
    HOVER.store(a.map_or(0, |a| a as u32 + 1), Relaxed);
}

/// Whether the game's own button (a cell of the sheet drawn at `at`) is one
/// the port draws, or shows a moment longer as its screen closes.
pub fn game_button(cell: (i32, i32), at: (f32, f32), frame: u64) -> bool {
    let left = at.0 < 60.0 && at.1 > 260.0;
    let right = at.0 > 420.0 && at.1 > 260.0;
    if shop::lately(frame) && ((cell == (7, 2) && left) || (matches!(cell, (6, 3) | (0, 0)) && right)) {
        return true;
    }
    if keypad::lately(frame) && ((cell == (7, 2) && left) || (cell == (1, 3) && right)) {
        return true;
    }
    let low = at.0 > 390.0 && at.1 > 235.0;
    ((notes::lately(frame, notes::CHAPTER) || notes::lately(frame, notes::MESSAGE)) && cell == (6, 1) && low)
        || (notes::lately(frame, notes::MEMO) && ((cell == (7, 2) && low) || (matches!(cell, (1, 3) | (4, 3)) && at.1 < 80.0)))
}

/// One of them is up or just closed (hud.rs looks at the sheet's draws).
pub fn lately(frame: u64) -> bool {
    shop::lately(frame) || keypad::lately(frame) || notes::lately(frame, notes::CHAPTER) || notes::lately(frame, notes::MEMO) || notes::lately(frame, notes::MESSAGE)
}

/// The buttons over the level and how visible each is; the last frame's time.
static SHOWN: Mutex<(Vec<(Button, f32)>, f64)> = Mutex::new((Vec::new(), 0.0));

fn fade(list: &mut Vec<(Button, f32)>, now: &[Button], step: f32) {
    for b in now {
        if !list.iter().any(|e| e.0 == *b) {
            list.push((*b, 0.0));
        }
    }
    for e in list.iter_mut() {
        e.1 = if now.contains(&e.0) { (e.1 + step).min(1.0) } else { e.1 - step };
    }
    list.retain(|e| e.1 > 0.0 || now.contains(&e.0));
}

/// All of it for the frame being presented, and the box.
pub fn frame(h: &Host, now: f64, frame: u64, scheme: Scheme) -> (Vec<Ui>, Option<[f32; 4]>) {
    let v = view(h, frame);
    let mut g = SHOWN.lock().unwrap();
    let dt = if g.1 == 0.0 { 0.0 } else { (now - g.1).clamp(0.0, 0.1) };
    g.1 = now;
    let over_level: &[Button] = v.as_ref().filter(|v| v.fade).map_or(&[], |v| &v.buttons);
    fade(&mut g.0, over_level, (dt / FADE) as f32);
    let mut ui = Vec::new();
    for (b, vis) in &g.0 {
        let mut one = Vec::new();
        // (Over the level: nothing there has pages of Q / E.)
        b.draw(&mut one, scheme, Confirm::E);
        ui.extend(one.into_iter().map(|u| u.faded(*vis)));
    }
    let Some(v) = v else { return (ui, None) };
    if !v.fade {
        // As the radio's: there and gone with the game's own screen.
        ui.clear();
        g.0.clear();
        for b in &v.buttons {
            b.draw(&mut ui, scheme, v.confirm);
        }
    }
    // Typing is the keyboard's only.
    let acts: Vec<Rail> = v.rail.iter().copied().filter(|a| *a != Rail::Type || scheme == Scheme::Keyboard).collect();
    ui.extend(actions::rail_at(scheme, &acts, RAIL.0, RAIL.1));
    let hover = HOVER.load(Relaxed);
    let on = v.buttons.iter().find(|b| b.act as u32 + 1 == hover).map(Button::focus);
    (ui, on.or(v.focus))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.11)
    }

    #[test]
    fn buttons_where_the_mock_has_them() {
        let x = x_left(Word::Back, MENU);
        assert!(near(x.plate(), [2.0, 276.0, 42.0, 40.0]));
        assert!(near(x.focus(), [5.4, 279.4, 35.2, 33.2]));
        let t = notes::TICK;
        assert!(near(t.plate(), [406.8, 276.0, 56.4, 40.0]));
        assert!(near(t.focus(), [406.8, 227.35, 56.4, 88.65]));
        let ok = notes::OK;
        assert!(near(ok.plate(), [414.0, 276.0, 42.0, 40.0]));
        assert!(near(ok.focus(), [412.35, 227.35, 45.3, 88.65]));
        // The game's tick went from 72 wide at (435, 275): its old edge.
        assert!(!ok.hit((405.0, 275.0)) && !ok.hit((465.0, 275.0)) && ok.hit((435.0, 250.0)) && ok.hit((435.0, 310.0)));
    }

    #[test]
    fn the_games_old_places_do_nothing() {
        let x = x_left(Word::Leave, MENU);
        assert!(x.hit((23.0, 250.0)) && x.hit((4.0, 300.0)) && x.hit((40.0, 312.0)));
        // The game's X reached to x 47 and y 318; the gap beside the button.
        assert!(!x.hit((46.5, 295.0)) && !x.hit((23.0, 318.0)) && !x.hit((3.0, 232.0)));
        // The chapter's tick, at (435, 275) before.
        assert!(!notes::TICK.hit((398.0, 275.0)) && !notes::TICK.hit((435.0, 225.0)));
        // The bottom row: neither the game's places (30 and 443, 36), the first mock's (57) nor a click between Next and Close.
        assert!(notes::PREV.hit((45.0, 250.0)) && !notes::PREV.hit((30.0, 57.0)) && !notes::PREV.hit((75.0, 250.0)));
        assert!(notes::NEXT.hit((381.0, 300.0)) && !notes::NEXT.hit((443.0, 57.0)) && !notes::NEXT.hit((408.0, 250.0)) && !notes::CLOSE.hit((408.0, 250.0)));
        assert!(notes::NEXT.hit((359.0, 300.0)) && notes::PREV.hit((72.0, 230.0)) && notes::NEXT.hit((403.0, 250.0)) && notes::CLOSE.hit((413.0, 250.0)));
    }

    #[test]
    fn page_buttons_fade_one_by_one() {
        let mut l = Vec::new();
        fade(&mut l, &[notes::NEXT, notes::CLOSE], 1.0);
        assert!(l.iter().all(|e| e.1 == 1.0));
        fade(&mut l, &[notes::PREV, notes::CLOSE], 0.25);
        let vis = |b: Button| l.iter().find(|e| e.0 == b).map(|e| e.1);
        assert_eq!((vis(notes::PREV), vis(notes::NEXT), vis(notes::CLOSE)), (Some(0.25), Some(0.75), Some(1.0)));
    }
}
