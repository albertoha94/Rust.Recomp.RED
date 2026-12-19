//! The merchant (approved 2026-12-16, layout A).
//!
//! State 8 of the game state manager `G = *(0x238d4c)`. Its pages are states
//! of one multi-page object, each with a handler (O, msg): message kind 1
//! opens it, 2 closes it, 3 comes every step; the message's virtual +0x28
//! goes to another state, +0x10 is the state.
//!
//! | State | Page | Handler |
//! |---|---|---|
//! | 0 | menu | 0xd1644 |
//! | 1, 2, 3 | Buy, Sell, Tune-up's weapons | 0xceb10, 0xd17ec, 0xd60e4 |
//! | 4 | a weapon's upgrades | 0xda00c |
//! | 5 - 7 | question: buy, sell, upgrade | 0xda72a |
//! | 8 - 12 | message | 0xda79c |
//!
//! A page's list is at O+8 (the upgrades' at O+0xc), as the phone's Items
//! (phone.rs): +4 the row elements, +8 how many, +0x14 the selected one,
//! +0x18 the panel that scrolls; the three item lists have +0x34 filled in.
//! The box is on the game's own selection there; a page that opens with none
//! gets one (its first row, or the one it had before a question or message),
//! so its description and the right button are there at once. The menu's and
//! the questions' box is the port's.
//!
//! What a choice does is what the game does for a touch (0xd8ea4, 0xda00c,
//! 0xd863c, 0xda800): nothing is bought, sold or upgraded without the
//! question's Yes.

use crate::actions::{Act as Rail, Confirm};
use crate::round::{self, Act, Button, Cmd, Nav, View, DIMMED, MENU};
use crate::screens::{self, Screen};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

/// Opens the merchant; closes it.
const OPEN: u32 = 0xc60f0;
const CLOSE: u32 = 0xc6190;
/// Of a list: selects row r1; what the row stands for; whether row r1 can be chosen.
const SELECT: u32 = 0xa674c;
const CHOICE: u32 = 0xf5602;
const CAN_CHOOSE: u32 = 0xf5584;
/// An item list's selected item; the list page's arrows and its $ / hand.
const SELECTED: u32 = 0xfa9e8;
const ARROWS: u32 = 0xd90ea;
const PRESS: u32 = 0xd8e74;
/// The upgrades' page: its description for row r1; its $.
const SHOW_UPGRADE: u32 = 0xda3c8;
const UPGRADE: u32 = 0xda27c;
/// A question's sounds, as the game plays them: chosen, back (r0: the page's
/// +4, r1: 1).
const CHOSEN: u32 = 0xfb9ac;
const WENT_BACK: u32 = 0xfb948;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Menu,
    List,
    Upgrades,
    Ask,
    Message,
}

struct Page {
    handler: u32,
    screen: &'static Screen,
    kind: Kind,
    /// The right button's word.
    go: &'static str,
}

const PAGES: [Page; 7] = [
    Page { handler: 0xd1644, screen: &screens::SHOP_MENU, kind: Kind::Menu, go: "" },
    Page { handler: 0xceb10, screen: &screens::SHOP_BUY, kind: Kind::List, go: "Buy" },
    Page { handler: 0xd17ec, screen: &screens::SHOP_SELL, kind: Kind::List, go: "Sell" },
    Page { handler: 0xd60e4, screen: &screens::SHOP_WEAPONS, kind: Kind::List, go: "Select" },
    Page { handler: 0xda00c, screen: &screens::SHOP_UPGRADES, kind: Kind::Upgrades, go: "Tune up" },
    Page { handler: 0xda72a, screen: &screens::SHOP_ASK, kind: Kind::Ask, go: "" },
    Page { handler: 0xda79c, screen: &screens::SHOP_MESSAGE, kind: Kind::Message, go: "" },
];
const WEAPONS: usize = 3;
const UPGRADES: usize = 4;
const ASK: usize = 5;

/// The lists' slots: what is in sight, and where the game takes touches.
const SLOTS: [f32; 4] = [49.0, 69.0, 382.0, 120.0];
const ROW: f32 = 40.0;
/// Rows a Page key goes.
pub const PAGE: i32 = 3;
/// Steps a list stands still with no row selected (a drag) before it gets one.
const HEAL: u32 = 15;

struct State {
    page: Option<usize>,
    /// The page before it, since the merchant opened.
    from: Option<usize>,
    object: u32,
    serial: u32,
    /// The box on the menu and the questions.
    focus: usize,
    /// Each list page's row to come back to.
    want: [Option<usize>; PAGES.len()],
    /// Opened, its first step still to come.
    fresh: bool,
    still: u32,
}

static STATE: Mutex<State> =
    Mutex::new(State { page: None, from: None, object: 0, serial: 0, focus: 0, want: [None; PAGES.len()], fresh: false, still: 0 });
/// Frame (+1) of the last message; of the merchant's close.
static LAST: AtomicU64 = AtomicU64::new(0);
static CLOSED: AtomicU64 = AtomicU64::new(0);

pub fn hooks() -> impl Iterator<Item = u32> {
    PAGES.iter().map(|p| p.handler).chain([OPEN, CLOSE])
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if addr == OPEN || addr == CLOSE {
        let mut s = STATE.lock().unwrap();
        if s.page.take().is_some() || addr == OPEN {
            CLOSED.store(if addr == OPEN { 0 } else { frame + 1 }, Relaxed);
        }
        s.from = None;
        s.want = [None; PAGES.len()];
        return;
    }
    let Some(i) = PAGES.iter().position(|p| p.handler == addr) else { return };
    let (object, msg) = (c.r[0], c.r[1]);
    match crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]) {
        1 => {
            let mut s = STATE.lock().unwrap();
            let from = s.from;
            match PAGES[i].kind {
                // Back from a page: on its row again.
                Kind::Menu => s.focus = from.filter(|f| (1..=WEAPONS).contains(f)).map_or(0, |f| f - 1),
                // Never on Yes by itself.
                Kind::Ask => s.focus = 1,
                Kind::List | Kind::Upgrades => {
                    let back = from.is_some_and(|f| f >= ASK || (i == WEAPONS && f == UPGRADES));
                    if !back {
                        s.want[i] = None;
                    }
                }
                Kind::Message => {}
            }
            s.page = Some(i);
            s.from = Some(i);
            s.object = object;
            s.fresh = true;
            s.still = 0;
            s.serial = round::opened();
            LAST.store(frame + 1, Relaxed);
            crate::input::log_line(&format!("{} opens, frame {frame}", PAGES[i].screen.name));
        }
        2 => {
            let mut s = STATE.lock().unwrap();
            if s.page == Some(i) {
                s.page = None;
                CLOSED.store(frame + 1, Relaxed);
            }
        }
        3 if STATE.lock().unwrap().page == Some(i) => {
            LAST.store(frame + 1, Relaxed);
            step(h, c, i, object, msg);
        }
        _ => {}
    }
}

/// A page's list (its object's).
fn list_of(i: usize, object: u32) -> u32 {
    object + if i == UPGRADES { 0xc } else { 8 }
}

/// The rows there are (an item list has more elements than items).
fn count(h: &Host, i: usize, list: u32) -> usize {
    match PAGES[i].kind {
        Kind::List => h.rd32(list + 0x34).min(64) as usize,
        _ => (0..h.rd32(list + 8).min(8)).take_while(|&k| shown(h, element(h, list, k))).count(),
    }
}

fn element(h: &Host, list: u32, row: u32) -> u32 {
    h.rd32(h.rd32(list + 4) + row * 4)
}

fn shown(h: &Host, e: u32) -> bool {
    e != 0 && h.rd32(e + 0xc) & 0x0808 == 0x0808
}

fn selected(h: &Host, list: u32) -> Option<usize> {
    let n = h.rd32(list + 0x14) as i32;
    (n >= 0).then_some(n as usize)
}

/// A row's top on the screen: its place in its parent, that one's in its own
/// and so on, less how far an item list is scrolled (the others' panels don't
/// scroll and keep something else there).
fn top(h: &Host, i: usize, list: u32, row: usize) -> f32 {
    let half = |a: u32| h.rd16(a) as i16 as f32;
    let panel = if PAGES[i].kind == Kind::List { h.rd32(list + 0x18) } else { 0 };
    let (mut e, mut y) = (element(h, list, row as u32), 0.0);
    for _ in 0..10 {
        if e == 0 {
            break;
        }
        y += half(e + 0x26);
        if e == panel {
            y -= half(e + 0x96);
        }
        e = h.rd32(e + 0x3c);
    }
    y
}

/// Selects a row as the game does for a touch: the list, the description,
/// the arrows (and brings it into sight).
fn select(h: &Host, c: &mut Cpu, i: usize, object: u32, msg: u32, row: usize) {
    let list = list_of(i, object);
    if i == UPGRADES {
        crate::guest_call(c, SELECT, &[list, row as u32]);
        crate::guest_call(c, SHOW_UPGRADE, &[object, row as u32]);
        return;
    }
    let flags = h.rd8(list + 0x1c);
    h.wr8(list + 0x1c, flags | 2);
    crate::guest_call(c, SELECT, &[list, row as u32]);
    h.wr8(list + 0x1c, flags);
    let item = crate::guest_call(c, SELECTED, &[list]);
    if item != 0 {
        let show = h.rd32(h.rd32(object) + 0x14);
        crate::guest_call(c, show, &[object, item, msg]);
    }
    crate::guest_call(c, ARROWS, &[object]);
}

fn go_to(h: &Host, c: &mut Cpu, msg: u32, state: u32) {
    let f = h.rd32(h.rd32(msg) + 0x28);
    crate::guest_call(c, f, &[msg, state]);
}

/// Once a step, before the game's own: the selection, then what was asked.
fn step(h: &Host, c: &mut Cpu, i: usize, object: u32, msg: u32) {
    let kind = PAGES[i].kind;
    let list = list_of(i, object);
    let (serial, fresh, want, still) = {
        let mut s = STATE.lock().unwrap();
        s.still += 1;
        (s.serial, std::mem::take(&mut s.fresh), s.want[i], s.still)
    };
    let rows = if kind == Kind::Message { 0 } else { count(h, i, list) };
    if matches!(kind, Kind::List | Kind::Upgrades) && rows > 0 {
        let now = selected(h, list);
        let touched = (0..4).any(|f| crate::touch::is_down(h, f));
        let target = if fresh {
            Some(want.or(now).unwrap_or(0).min(rows - 1))
        } else if now.is_none() && !touched && still > HEAL {
            // Left without one by a drag: the row nearest the middle.
            let off = |r: usize| (top(h, i, list, r) + ROW / 2.0 - (SLOTS[1] + SLOTS[3] / 2.0)).abs();
            (0..rows).min_by(|&a, &b| off(a).total_cmp(&off(b)))
        } else {
            None
        };
        if let Some(r) = target.filter(|&r| now != Some(r)) {
            select(h, c, i, object, msg, r);
        }
        if touched || now.is_some() {
            STATE.lock().unwrap().still = 0;
        }
    }
    for cmd in round::take(serial) {
        if act(h, c, i, object, msg, rows, cmd) {
            break;
        }
    }
    if matches!(kind, Kind::List | Kind::Upgrades) {
        if let Some(n) = selected(h, list) {
            STATE.lock().unwrap().want[i] = Some(n);
        }
    }
}

/// Does one thing; true: the page is left (or its question asked).
fn act(h: &Host, c: &mut Cpu, i: usize, object: u32, msg: u32, rows: usize, cmd: Cmd) -> bool {
    let kind = PAGES[i].kind;
    let list = list_of(i, object);
    let vt = h.rd32(object);
    match cmd {
        Cmd::Move(by, fresh) => {
            let Some(now) = selected(h, list).filter(|_| rows > 0) else { return false };
            let to = along(now, by, rows);
            if to != now {
                select(h, c, i, object, msg, to);
                crate::sound::play(crate::sound::HIGHLIGHT);
            } else if fresh {
                crate::sound::play(crate::sound::DUD);
            }
            false
        }
        Cmd::Row(r) if r < rows && kind == Kind::Upgrades => {
            if selected(h, list) != Some(r) {
                select(h, c, i, object, msg, r);
                crate::sound::play(crate::sound::HIGHLIGHT);
            }
            false
        }
        Cmd::Row(r) if r < rows && matches!(kind, Kind::Menu | Kind::Ask) => {
            if crate::guest_call(c, CAN_CHOOSE, &[list, r as u32]) == 0 {
                crate::sound::play(crate::sound::DUD);
                return false;
            }
            STATE.lock().unwrap().focus = r;
            crate::guest_call(c, SELECT, &[list, r as u32]);
            if kind == Kind::Menu {
                go_to(h, c, msg, r as u32 + 1);
                crate::sound::play(crate::sound::SELECT);
            } else {
                let choice = crate::guest_call(c, CHOICE, &[list]);
                crate::guest_call(c, h.rd32(vt + 0xc), &[object, r as u32, choice, msg]);
                crate::guest_call(c, CHOSEN, &[h.rd32(object + 4), 1]);
            }
            true
        }
        Cmd::Act(Act::Go) if rows > 0 && kind == Kind::List && selected(h, list).is_some() => {
            crate::guest_call(c, PRESS, &[object, msg]);
            crate::sound::play(crate::sound::SELECT);
            true
        }
        Cmd::Act(Act::Go) if kind == Kind::Upgrades && can_upgrade(h, list) => {
            crate::guest_call(c, UPGRADE, &[object, msg]);
            crate::sound::play(crate::sound::SELECT);
            true
        }
        Cmd::Act(Act::Back) => {
            match kind {
                Kind::Ask => {
                    crate::guest_call(c, h.rd32(vt + 0x10), &[object, msg]);
                    crate::guest_call(c, WENT_BACK, &[h.rd32(object + 4), 1]);
                    return true;
                }
                Kind::Message => {
                    // As 0xda800: no money to upgrade, the item in hand; else Buy.
                    let state = crate::guest_call(c, h.rd32(h.rd32(msg) + 0x10), &[msg]);
                    go_to(h, c, msg, after_message(state));
                }
                _ => {
                    crate::guest_call(c, h.rd32(vt + 0xc), &[object, msg]);
                }
            }
            crate::sound::play(crate::sound::BACK);
            true
        }
        _ => false,
    }
}

fn along(now: usize, by: i32, rows: usize) -> usize {
    (now as i32 + by).clamp(0, rows as i32 - 1) as usize
}

fn after_message(state: u32) -> u32 {
    match state {
        0xa => 4,
        0xc => 2,
        _ => 1,
    }
}

/// The selected upgrade has a next level.
fn can_upgrade(h: &Host, list: u32) -> bool {
    selected(h, list).is_some_and(|r| h.rd8(element(h, list, r as u32) + 0x96) != 0)
}

fn up(frame: u64) -> Option<usize> {
    STATE.lock().unwrap().page.filter(|_| LAST.load(Relaxed) + 10 > frame)
}

pub fn screen(frame: u64) -> Option<&'static Screen> {
    up(frame).map(|i| PAGES[i].screen)
}

/// Up, or closed a moment ago.
pub fn lately(frame: u64) -> bool {
    let closed = CLOSED.load(Relaxed);
    up(frame).is_some() || (closed != 0 && closed + 30 > frame)
}

/// The menu's and the questions' rows as the mock has their boxes.
const ASK_ROWS: [[f32; 4]; 2] = [[60.0, 123.0, 359.0, 36.0], [60.0, 163.0, 359.0, 36.0]];

/// The box moves at once on the menu and the questions (no game list to ask).
pub fn set_focus(row: usize) {
    STATE.lock().unwrap().focus = row;
}

pub fn focus() -> usize {
    STATE.lock().unwrap().focus
}

/// The port's own box is used (the menu, a question), not the game's list.
pub fn own_box(frame: u64) -> bool {
    up(frame).is_some_and(|i| matches!(PAGES[i].kind, Kind::Menu | Kind::Ask))
}

fn right(word: &'static str) -> Button {
    let (cell, size) = match word {
        "Select" => ((0.0, 0.0), 16.0),
        "Tune up" => ((6.0, 3.0), 14.0),
        _ => ((6.0, 3.0), 16.0),
    };
    Button { act: Act::Go, cell, tint: MENU, at: (457.0, 250.0), w: 42.0, word, size, edge: true }
}

pub fn view(h: &Host, frame: u64) -> Option<View> {
    let i = up(frame)?;
    let (object, focus) = {
        let s = STATE.lock().unwrap();
        (s.object, s.focus)
    };
    let p = &PAGES[i];
    let list = list_of(i, object);
    let mut v = View::new();
    let word = match p.kind {
        Kind::Menu => "Leave",
        Kind::Message => "Close",
        _ => "Back",
    };
    v.buttons.push(round::x_left(word, if matches!(p.kind, Kind::Ask | Kind::Message) { DIMMED } else { MENU }));
    match p.kind {
        Kind::Menu => {
            v.rows = (0..count(h, i, list)).map(|r| [51.0, top(h, i, list, r) + 2.0, 378.0, 36.0]).collect();
            v.focus = v.rows.get(focus).copied();
            (v.hover, v.nav, v.rail) = (true, Nav::Rows, vec![Rail::Move("ud"), Rail::Select(Confirm::E)]);
        }
        Kind::Ask => {
            v.rows = ASK_ROWS.to_vec();
            v.focus = v.rows.get(focus).copied();
            (v.hover, v.nav, v.rail) = (true, Nav::Rows, vec![Rail::Move("ud"), Rail::Select(Confirm::E)]);
        }
        Kind::List | Kind::Upgrades => {
            let rows = count(h, i, list);
            let long = p.kind == Kind::List && rows > 3;
            let now = selected(h, list).filter(|&r| r < rows);
            if now.is_some() && (p.kind == Kind::List || can_upgrade(h, list)) {
                v.buttons.push(right(p.go));
            }
            if rows > 1 {
                v.rail.push(Rail::Move("ud"));
            }
            if long {
                v.rail.push(Rail::Page);
            }
            v.nav = if long { Nav::Pages } else { Nav::Rows };
            if p.kind == Kind::List {
                // Q and E turn these lists' pages; Enter also when they are
                // too short to (it must not change while the player sells).
                v.confirm = Confirm::Enter;
                v.touch = Some(SLOTS);
                // While it slides, only with enough of the row in sight.
                v.focus = now.map(|r| top(h, i, list, r)).filter(|t| (SLOTS[1] - 12.0..=SLOTS[1] + SLOTS[3] - ROW + 12.0).contains(t)).map(|t| [51.0, t + 2.0, 372.0, 36.0]);
            } else {
                v.rows = (0..rows).map(|r| [51.0, top(h, i, list, r) + 2.0, 378.0, 36.0]).collect();
                v.focus = now.and_then(|r| v.rows.get(r).copied());
            }
        }
        Kind::Message => {}
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_stop_at_the_ends() {
        assert_eq!((along(0, -1, 12), along(0, PAGE, 12), along(10, PAGE, 12)), (0, 3, 11));
        assert_eq!((along(0, 1, 1), along(2, -PAGE, 5)), (0, 0));
    }

    #[test]
    fn messages_go_back_where_the_game_goes() {
        assert_eq!([8, 9, 0xa, 0xb, 0xc].map(after_message), [1, 1, 4, 1, 2]);
    }

    #[test]
    fn the_right_button() {
        assert_eq!((right("Select").cell, right("Buy").cell), ((0.0, 0.0), (6.0, 3.0)));
        assert_eq!((right("Tune up").size, right("Sell").size), (14.0, 16.0));
    }
}
