//! "You do not have enough room to carry this item.", drawn the port's way
//! (look A, approved 2026-12-21): the next step of the take screen. The
//! item stays, the sentence stands where the question was, under it how full
//! the case is and what the item needs ("33/35 +5"), then OK and Items.
//!
//! The screen is the in-game frame 11 (`CGuiFrameInventoryFull` `G`, handler
//! 0xcbc3c(G, msg): message kind 1 opens it, 2 closes it, 3 comes every
//! step), entered in the same step as the take screen `T` closes. The
//! world, the countdown and the HUD stand still while it is up, as on the
//! take screen. `G` has two children: the dimming and the sentence.
//!
//! - The item is the take screen's own 3D viewer (T+0xc8), closed with it:
//!   it gets its item again (0xbd590) and T is shown with only its dimming
//!   and the viewer; G's dimming is off, or it would lie over the item.
//! - The tutorial's hint (F+0x90, F the frames' owner) is hidden with
//!   the game's own flag and shown again at the close.
//! - The numbers are the game's: 0xefd98 used, 0xefd88 the case's size, the
//!   item's size at item+0x34, what the check after Take (0xcb560) compares.
//!   That check also refuses an item its list doesn't have (0xefe0c): then
//!   nothing is said about room.
//! - Items opens the phone (state 6) from this frame's own step, as the
//!   phone button does (0xe466c, with its conditions). The game changes the
//!   state at the start of its next step, so play doesn't run in between.
//!   The phone's set-up (0xa8c00) takes its first page from two calls, whose
//!   page number is changed to Items: the Map is never up.

use crate::actions::{self, Scheme};
use crate::gfx::{label_width, Ui};
use crate::glyphs;
use crate::labels::{self, Word};
use crate::take::{self, Low};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const HANDLER: u32 = 0xcbc3c;
/// The last call of the handler's set-up.
const SET_UP: u32 = 0xdc698;
const SET_UP_FROM: u32 = 0xcbca9;
/// The take screen's choice (r0 T, r1 the choice).
const CHOICE: u32 = 0xcb560;
const TAKE: u32 = 2;
/// The item a take screen is about (r0 T).
const ITEM: u32 = 0xfa270;
/// Gives the 3D viewer (r0) an item (r1).
const VIEW: u32 = 0xbd590;
const USED: u32 = 0xefd98;
const SIZE: u32 = 0xefd88;
/// The entry of the item list (r0) with this name hash (r1), or 0.
const LISTED: u32 = 0xefe0c;
/// Asks for a game state (r0 the manager, r1 the state).
const SET_STATE: u32 = 0xaf8d0;
const PHONE: u32 = 6;
/// Phone set-up: selects the first page's row, starts the page.
const PAGE_ROW: u32 = 0xa674c;
const PAGE_START: u32 = 0xa1fbc;
const FROM_SETUP: [u32; 2] = [0xa8c8d, 0xa8c97];
const ITEMS_PAGE: u32 = 1;
/// Widget flags (+0xc): drawn.
const SHOWN_BIT: u32 = 8;

const FADE: f64 = 0.2;
/// Items: how long the phone's set-up may take to come (seconds; it is the
/// game's next step, but a slow one must not end on the Map).
const LATE: f64 = 2.0;
/// The middle of the sentence's last line (the game's text: its middle is on
/// y 160, its lines are 24 apart).
const LAST_LINE: f32 = 193.0;
/// The case line: its middle and its size against the menu font's.
const CASE_AT: (f32, f32) = (240.0, 217.5);
const CASE_K: f32 = 0.87;
/// The game's text colour; its warning red.
const TEXT: [f32; 4] = [0.812, 0.812, 0.812, 1.0];
const RED: [f32; 4] = [0.84, 0.243, 0.26, 1.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Ok = 0,
    Items = 1,
}

/// The buttons: what each does, its x centre, its look (Items has the
/// player's phone key).
fn buttons(scheme: Scheme) -> [(Act, f32, Low); 2] {
    // Both plates grow round their centres, 104 apart, and keep 6 between them.
    // (With the keyboard's keys, the wider ones.)
    let plate = |w: Word, key: &str, s: f32| 22.0 + label_width(w.text(), s) + actions::key_w(key, 20.0);
    let size = labels::size_if(16.0, |s| (plate(Word::Ok, "E", s) + plate(Word::Items, "Tab", s)) / 2.0 + 6.0 <= 104.0);
    let (ok, items) = (take::fixed(scheme, "E", "A"), glyphs::items(scheme));
    let size = take::fit(size, &[(Word::Ok, &ok, 188.0), (Word::Items, &items, 292.0)], &["E", "Tab"]);
    [
        (Act::Ok, 188.0, Low { word: Word::Ok, size, key: ok, cell: (6.0, 1.0), glow: true }),
        (Act::Items, 292.0, Low { word: Word::Items, size, key: items, cell: take::CASE, glow: false }),
    ]
}

/// How full the case is; what the item needs, if the game knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Room {
    pub used: u32,
    pub size: u32,
    pub need: u32,
}

/// The take screen and the item of the last "Take".
static ASKED: Mutex<(u32, u32)> = Mutex::new((0, 0));
static ROOM: Mutex<Option<Room>> = Mutex::new(None);
/// Widgets whose drawn flag this screen changed, and what it was.
static CHANGED: Mutex<Vec<(u32, bool)>> = Mutex::new(Vec::new());
static OPEN: AtomicBool = AtomicBool::new(false);
static SENTENCE: AtomicU32 = AtomicU32::new(0);
static SERIAL: AtomicU32 = AtomicU32::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static CLOSED: AtomicU64 = AtomicU64::new(0);
/// The choice asked for (+1), and the opening it was asked in.
static ASK: AtomicU32 = AtomicU32::new(0);
static ASK_IN: AtomicU32 = AtomicU32::new(0);
static HOVER: AtomicU32 = AtomicU32::new(0);
/// Items was chosen (time): the phone's next opening starts on Items.
static TO_ITEMS: Mutex<Option<f64>> = Mutex::new(None);
static SHOWN: Mutex<(f32, f64)> = Mutex::new((0.0, 0.0));

pub fn hooks() -> [u32; 5] {
    [HANDLER, SET_UP, CHOICE, PAGE_ROW, PAGE_START]
}

pub fn on_enter(h: &mut Host, c: &mut Cpu, addr: u32, frame: u64) {
    match addr {
        CHOICE if c.r[1] == TAKE => {
            let t = c.r[0];
            // (Its pickup, T+0x94, is gone after the choice.)
            let item = if h.rd32(t + 0x94) != 0 { crate::guest_call(c, ITEM, &[t]) } else { 0 };
            *ASKED.lock().unwrap() = (t, item);
        }
        PAGE_ROW | PAGE_START if FROM_SETUP.contains(&c.r[14]) => {
            let mut to = TO_ITEMS.lock().unwrap();
            if to.is_some_and(|t| h.ui.now() - t < LATE) {
                c.r[1] = ITEMS_PAGE;
            }
            if addr == PAGE_START {
                *to = None;
            }
        }
        SET_UP if c.r[14] == SET_UP_FROM && OPEN.load(Relaxed) => place(h),
        HANDLER => {
            let (g, msg) = (c.r[0], c.r[1]);
            let vt = h.rd32(msg);
            match crate::guest_call(c, h.rd32(vt + 0x18), &[msg]) {
                1 => opens(h, c, g, frame),
                2 => {
                    if OPEN.swap(false, Relaxed) {
                        closes(h);
                        CLOSED.store(frame + 1, Relaxed);
                        crate::input::log_line(&format!("case full closes, frame {frame}"));
                    }
                }
                3 if OPEN.load(Relaxed) => {
                    LAST.store(frame + 1, Relaxed);
                    place(h);
                    let asked = ASK.swap(0, Relaxed);
                    if asked != 0 && ASK_IN.load(Relaxed) == SERIAL.load(Relaxed) {
                        if asked == Act::Items as u32 + 1 {
                            open_items(h, c);
                        } else {
                            // As the game's tick: the in-game frame 0, play.
                            crate::guest_call(c, h.rd32(vt + 0x28), &[msg, 0]);
                        }
                    }
                }
                _ => {}
            }
        }
        _ => {}
    }
}

fn opens(h: &mut Host, c: &mut Cpu, g: u32, frame: u64) {
    ASK.store(0, Relaxed);
    HOVER.store(0, Relaxed);
    SERIAL.fetch_add(1, Relaxed);
    LAST.store(frame + 1, Relaxed);
    OPEN.store(true, Relaxed);
    let (t, item) = std::mem::take(&mut *ASKED.lock().unwrap());
    *ROOM.lock().unwrap() = room(h, c, item);
    closes(h);
    let [dim, text] = children(h, g).try_into().unwrap_or([0, 0]);
    SENTENCE.store(text, Relaxed);
    if t != 0 && item != 0 {
        let viewer = h.rd32(t + 0xc8);
        let parts = children(h, t);
        if parts.len() == 4 && parts[1] == viewer {
            for &w in &parts[2..] {
                show(h, w, false);
            }
            show(h, dim, false);
            crate::guest_call(c, VIEW, &[viewer, item]);
            show(h, t, true);
        }
    }
    // The hint, of the frames' owner.
    let owner = crate::take::owner();
    if owner != 0 {
        let hint = h.rd32(owner + 0x90);
        if hint != 0 {
            show(h, hint, false);
        }
    }
    crate::input::log_line(&format!("case full opens, frame {frame}, item {item:#x}, {:?}", *ROOM.lock().unwrap()));
}

/// The sentence's place: 16-bit y at +0x26. The game puts it back while it
/// opens the screen (after its handler's entry), so this comes last.
fn place(h: &mut Host) {
    let text = SENTENCE.load(Relaxed);
    if text != 0 {
        let xy = h.rd32(text + 0x24);
        let y = (LAST_LINE - 160.0 - 12.0) as i16;
        h.wr32(text + 0x24, (xy & 0xffff) | ((y as u16 as u32) << 16));
    }
}

/// Everything this screen changed, as it was.
fn closes(h: &mut Host) {
    for (w, on) in std::mem::take(&mut *CHANGED.lock().unwrap()) {
        set_flag(h, w, on);
    }
}

/// A widget's children (their array at +0x50, count at +0x54).
fn children(h: &Host, w: u32) -> Vec<u32> {
    let (at, n) = (h.rd32(w + 0x50), h.rd32(w + 0x54).min(16));
    (0..n).map(|i| h.rd32(at + 4 * i)).collect()
}

fn set_flag(h: &mut Host, w: u32, on: bool) {
    let f = h.rd32(w + 0xc);
    h.wr32(w + 0xc, if on { f | SHOWN_BIT } else { f & !SHOWN_BIT });
}

/// Shows or hides a widget until the screen closes.
fn show(h: &mut Host, w: u32, on: bool) {
    if w == 0 {
        return;
    }
    let was = h.rd32(w + 0xc) & SHOWN_BIT != 0;
    if was != on {
        CHANGED.lock().unwrap().push((w, was));
        set_flag(h, w, on);
    }
}

/// The game's numbers; none if it refused the item for another reason.
fn room(h: &Host, c: &mut Cpu, item: u32) -> Option<Room> {
    let inventory = h.rd32(0x238cf4);
    if item == 0 || inventory == 0 || h.rd32(0x238d18) == 0 {
        return None;
    }
    if crate::guest_call(c, LISTED, &[inventory + 8, h.rd32(item + 4)]) == 0 {
        return None;
    }
    let r = Room { used: crate::guest_call(c, USED, &[inventory]), size: crate::guest_call(c, SIZE, &[]), need: h.rd32(item + 0x34) };
    r.sane().then_some(r)
}

impl Room {
    /// What the game's check says no to.
    fn sane(&self) -> bool {
        self.size > 0 && self.size < 1000 && self.used <= self.size && self.need < 1000 && self.used + self.need > self.size
    }

    fn texts(&self) -> (String, String) {
        (format!("{}/{}", self.used, self.size), format!("+{}", self.need))
    }
}

/// Opens the phone as its button does; nothing while the game wouldn't.
fn open_items(h: &mut Host, c: &mut Cpu) {
    let at = |h: &Host, a: u32| if a == 0 { 0 } else { h.rd32(a) };
    let level = at(h, 0x238d20);
    let player = if level == 0 { 0 } else { at(h, level + 0x1c) };
    let body = if player == 0 { 0 } else { at(h, player + 0x58) };
    let pending = at(h, 0x234b34);
    let ok = body != 0 && crate::guest_call(c, 0xdca78, &[0]) == 0 && crate::guest_call(c, 0xfc468, &[body]) == 0 && (pending == 0 || at(h, pending + 0x24) == 0);
    if !ok {
        crate::input::log_line("case full: the phone can't open now");
        return;
    }
    *TO_ITEMS.lock().unwrap() = Some(h.ui.now());
    let states = h.rd32(0x238d4c);
    crate::guest_call(c, SET_STATE, &[states, PHONE]);
}

/// The screen is up (its last step was in the last few frames).
pub fn up(frame: u64) -> bool {
    OPEN.load(Relaxed) && LAST.load(Relaxed) + 10 > frame
}

pub fn serial() -> u32 {
    SERIAL.load(Relaxed)
}

/// Does a button, on the game's next step.
pub fn choose(a: Act) {
    ASK_IN.store(serial(), Relaxed);
    ASK.store(a as u32 + 1, Relaxed);
}

/// The game's own tick isn't drawn: while it is up and as it closes.
pub fn hide_buttons(frame: u64) -> bool {
    let closed = CLOSED.load(Relaxed);
    up(frame) || (closed != 0 && closed + 30 > frame)
}

/// It has just closed and another screen is up, not play: the phone.
pub fn to_screen(frame: u64) -> bool {
    !up(frame) && hide_buttons(frame) && crate::gamestate::screen_now(frame)
}

pub fn set_hover(a: Option<Act>) {
    HOVER.store(a.map_or(0, |a| a as u32 + 1), Relaxed);
}

/// The button at a point: icon and plate together.
pub fn at(scheme: Scheme, (x, y): (f32, f32)) -> Option<Act> {
    buttons(scheme)
        .iter()
        .find(|(_, cx, b)| {
            let r = b.target(*cx);
            x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
        })
        .map(|b| b.0)
}

/// Still on the screen (fading too).
pub fn visible() -> bool {
    SHOWN.lock().unwrap().0 > 0.0
}

// ---------------------------------------------------------------- drawing

/// The case line: icon, "33/35", "+5"; centred as a whole on `CASE_AT`.
fn case_line(r: &Room) -> Vec<Ui> {
    let (full, need) = r.texts();
    let w = |t: &str| crate::gamefont::width(t) * CASE_K;
    const ICON: f32 = 17.8;
    let (gap, gap2) = (7.0, 10.4);
    let x = CASE_AT.0 - (ICON + gap + w(&full) + gap2 + w(&need)) / 2.0;
    let mut ui = crate::take::case_icon((x + ICON / 2.0, CASE_AT.1), ICON, TEXT);
    let x = x + ICON + gap;
    let next = x + w(&full) + gap2;
    ui.push(Ui::GameAt((x, CASE_AT.1), full, CASE_K, TEXT));
    ui.push(Ui::GameAt((next, CASE_AT.1), need, CASE_K, RED));
    ui
}

/// The screen's parts for the frame being presented, and the box under the
/// pointer.
pub fn frame(now: f64, frame: u64, scheme: Scheme) -> (Vec<Ui>, Option<[f32; 4]>) {
    let open = up(frame);
    let mut g = SHOWN.lock().unwrap();
    let dt = if g.1 == 0.0 { 0.0 } else { (now - g.1).clamp(0.0, 0.1) };
    let step = (dt / FADE) as f32;
    // Back in play it fades; on the phone it is gone at once.
    let step = if to_screen(frame) { 1.0 } else { step };
    *g = ((if open { g.0 + step } else { g.0 - step }).clamp(0.0, 1.0), now);
    let mut ui = Vec::new();
    if g.0 > 0.0 {
        if let Some(r) = &*ROOM.lock().unwrap() {
            ui.extend(case_line(r));
        }
        for (_, cx, b) in &buttons(scheme) {
            b.draw(&mut ui, *cx);
        }
    }
    let hover = HOVER.load(Relaxed);
    let focus = buttons(scheme).iter().find(|b| open && b.0 as u32 + 1 == hover).map(|(_, cx, b)| b.target(*cx));
    (ui.into_iter().map(|u| u.faded(g.0)).collect(), focus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_where_the_mock_has_them() {
        let k = Scheme::Keyboard;
        assert_eq!(at(k, (188.0, 258.0)), Some(Act::Ok));
        assert_eq!(at(k, (292.0, 300.0)), Some(Act::Items));
        // Between them, and the game's tick (hidden): nothing.
        for p in [(240.0, 258.0), (435.0, 275.0), (240.0, 217.5)] {
            assert_eq!(at(k, p), None);
        }
    }

    #[test]
    fn numbers_only_when_they_say_why() {
        let r = Room { used: 33, size: 35, need: 5 };
        assert!(r.sane());
        assert_eq!(r.texts(), ("33/35".into(), "+5".into()));
        // Exactly full; one short.
        assert!(Room { used: 35, need: 1, ..r }.sane() && Room { used: 31, ..r }.sane());
        // It would fit, or no size at all: something else was read.
        assert!(!Room { used: 30, ..r }.sane() && !Room { size: 0, ..r }.sane() && !Room { used: 0xffff_ffff, ..r }.sane());
    }

    /// The whole line is centred, icon first, and stays clear of the
    /// sentence and the buttons.
    #[test]
    fn case_line_centred() {
        for r in [Room { used: 33, size: 35, need: 5 }, Room { used: 4, size: 8, need: 12 }] {
            let ui = case_line(&r);
            let Ui::RoundRect(body, ..) = &ui[0] else { panic!() };
            let Some(Ui::GameAt((x, y), text, k, red)) = ui.last() else { panic!() };
            let right = x + crate::gamefont::width(text) * k;
            assert!(((body[0] + right) / 2.0 - CASE_AT.0).abs() < 0.01, "{} {right}", body[0]);
            assert!(*y == CASE_AT.1 && *red == RED && text.starts_with('+'));
            assert!(body[1] + body[3] < 231.0);
        }
    }
}
