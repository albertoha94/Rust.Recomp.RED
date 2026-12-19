//! The title's Load Game, Mercenary and High Scores menus (approved
//! 2026-12-15): their rows are read from the game as it has them, so the box
//! fits every language (the Spanish weapon rows are taller) and never lands
//! on a greyed, hidden or empty one.
//!
//! Each is a frontend object `O` with a handler (O, msg): message kind 1
//! opens it, 2 closes it, 3 comes every step. Its list `L` = O+8: +4 the row
//! elements, +8 how many. An element: byte +0x96 enabled, word +0xc & 0x0808
//! shown, +0x3c its parent; 0xf20f0(out, element) gives x, y, w, h.
//!
//! A row is chosen as the game does when a touch arrives (0xc5cc4): select
//! it, then the object's virtual +0xc, then the chosen sound.
//!
//! The save lists (auto-saves, chapters) show five rows and scroll: the rows'
//! parent `P` keeps how far, 16-bit y at P+0x96, 0 to 40 x (rows - 5).
//! 0xa1684(P, point) sets it and moves the scroll bar. The port scrolls them
//! itself and gives them no touches: in the game, letting go of a drag on a
//! row loaded that save, and rows out of sight could be touched.

use crate::screens::{self, Btn, Screen};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const ROW_RECT: u32 = 0xf20f0;
const SELECT: u32 = 0xa674c;
const CHOICE: u32 = 0xf5602;
const CHOSEN: u32 = 0xfb9ac;
const SET_SCROLL: u32 = 0xa1684;
const SAVE_MANAGER: u32 = 0x238d18;

/// The save lists: the first row's top, a row's height, the rows shown.
const TOP: f32 = 94.0;
const ROW: i32 = 40;
pub const SHOWN: usize = 5;
const BOTTOM: f32 = TOP + (ROW as usize * SHOWN) as f32;
/// Less of a row than this showing: it can't be pointed at.
const LEAST: f32 = 14.0;

struct Page {
    handler: u32,
    screen: &'static Screen,
    /// The box: its width (0: text only, no box), and how much lower than
    /// the row it is.
    width: f32,
    less: f32,
    open: AtomicBool,
    /// Frame (+1) of its last message.
    last: AtomicU64,
}

const fn page(handler: u32, screen: &'static Screen, width: f32, less: f32) -> Page {
    Page { handler, screen, width, less, open: AtomicBool::new(false), last: AtomicU64::new(0) }
}

const SAVES: usize = 1;
const STORY: usize = 5;
const STAGES: usize = 2;
const WEAPONS: usize = 3;
static PAGES: [Page; 11] = [
    page(0xd81cc, &screens::LOAD_GAME, 220.0, 4.0),
    page(0xd4558, &screens::SAVE_LIST, 368.0, 4.0),
    page(0xce8b0, &screens::MERC_STAGE, 220.0, 4.0),
    page(0xd486c, &screens::MERC_WEAPONS, 368.0, 4.0),
    page(0xbcfb8, &screens::HIGH_SCORES, 220.0, 4.0),
    page(0xcaf34, &screens::STORY_SCORES, 368.0, 6.0),
    page(0xd4a38, &screens::STORY_SCORE, 0.0, 0.0),
    page(0xd5f78, &screens::MERC_SCORES, 0.0, 0.0),
    page(0xa8710, &screens::CREDITS, 0.0, 0.0),
    page(0xd1418, &screens::UNLOCKED, 0.0, 0.0),
    page(0xd1390, &screens::CARRIED, 0.0, 0.0),
];

/// The names of the rows, by index (the box remembers its row by name).
const NAMES: [&str; 12] = ["row 1", "row 2", "row 3", "row 4", "row 5", "row 6", "row 7", "row 8", "row 9", "row 10", "row 11", "row 12"];

/// The rows that can be chosen: index and place (a save list's where it is
/// scrolled now, in or out of sight).
#[derive(Clone, Default, Debug)]
struct Rows {
    page: usize,
    rows: Vec<(usize, [f32; 4])>,
}

static ROWS: Mutex<Option<Rows>> = Mutex::new(None);
/// The save list's scroll: what the port asked for last (the game has it on
/// its next step), and whether it has yet to be set.
static SCROLL: AtomicI32 = AtomicI32::new(0);
static SCROLL_SET: AtomicBool = AtomicBool::new(false);
/// The row to choose (+1), and the page (+1) it was asked on.
static CHOOSE: AtomicU32 = AtomicU32::new(0);
static CHOOSE_ON: AtomicU32 = AtomicU32::new(0);
/// The box's row (+1) and the page (+1; 0: another screen) input.rs built the frame's drawing for.
static FOCUS: AtomicU32 = AtomicU32::new(0);
static BUILT: AtomicU32 = AtomicU32::new(0);

/// The page opened before (+1), and the row the one up starts on (+1; 0: the
/// first). Back from the weapon sets, Select stage starts on the stage picked:
/// the game keeps it at +0xa30 of the screens' owner (O+4), but opens the list
/// with nothing selected.
static BEFORE: AtomicU32 = AtomicU32::new(0);
static START: AtomicU32 = AtomicU32::new(0);
const STAGE_PICKED: u32 = 0xa30;

/// The row the box starts on, if not the first.
pub fn start() -> Option<&'static str> {
    NAMES.get(START.load(Relaxed).checked_sub(1)? as usize).copied()
}

pub fn hooks() -> impl Iterator<Item = u32> {
    PAGES.iter().map(|p| p.handler)
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    let Some(i) = PAGES.iter().position(|p| p.handler == addr) else { return };
    let p = &PAGES[i];
    let (object, msg) = (c.r[0], c.r[1]);
    match crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]) {
        1 => {
            *ROWS.lock().unwrap() = None;
            CHOOSE.store(0, Relaxed);
            SCROLL.store(0, Relaxed);
            SCROLL_SET.store(i == SAVES, Relaxed);
            let before = BEFORE.swap(i as u32 + 1, Relaxed);
            let picked = if i == STAGES && before == WEAPONS as u32 + 1 { h.rd32(h.rd32(object + 4) + STAGE_PICKED) + 1 } else { 0 };
            START.store(picked, Relaxed);
            p.last.store(frame + 1, Relaxed);
            p.open.store(true, Relaxed);
        }
        2 => p.open.store(false, Relaxed),
        3 if p.open.load(Relaxed) => {
            p.last.store(frame + 1, Relaxed);
            step(h, c, i, object, msg);
        }
        _ => {}
    }
}

/// A step of page `i`, before the game's own.
fn step(h: &Host, c: &mut Cpu, i: usize, object: u32, msg: u32) {
    let list = object + 8;
    let count = h.rd32(list + 8).min(NAMES.len() as u32);
    let elements = h.rd32(list + 4);
    if i == SAVES && count > 0 && SCROLL_SET.swap(false, Relaxed) {
        let panel = h.rd32(h.rd32(elements) + 0x3c);
        let sp = c.r[13];
        c.r[13] = sp - 8;
        h.wr32(sp - 8, (SCROLL.load(Relaxed) as u32) << 16);
        crate::guest_call(c, SET_SCROLL, &[panel, sp - 8]);
        c.r[13] = sp;
    }
    let mut r = Rows { page: i, rows: Vec::new() };
    for k in 0..count {
        let e = h.rd32(elements + k * 4);
        if PAGES[i].width > 0.0 && h.rd8(e + 0x96) != 0 && h.rd32(e + 0xc) & 0x0808 == 0x0808 {
            let mut at = rect(h, c, e);
            if i == SAVES {
                at[1] -= h.rd16(h.rd32(e + 0x3c) + 0x96) as i16 as f32;
            }
            r.rows.push((k as usize, at));
        }
    }
    if i == STORY {
        // Empty places ("-") are after the scores.
        let scores = h.rd32(h.rd32(SAVE_MANAGER) + 0x2fc) as usize;
        r.rows.retain(|e| e.0 < scores);
    }
    let rows = r.rows.clone();
    *ROWS.lock().unwrap() = Some(r);
    let row = CHOOSE.swap(0, Relaxed) as usize;
    if row == 0 || CHOOSE_ON.load(Relaxed) != i as u32 + 1 || !rows.iter().any(|e| e.0 == row - 1) {
        return;
    }
    crate::guest_call(c, SELECT, &[list, row as u32 - 1]);
    let choice = crate::guest_call(c, CHOICE, &[list]);
    let act = h.rd32(h.rd32(object) + 0xc);
    if crate::guest_call(c, act, &[object, row as u32 - 1, choice, msg]) != 0 {
        let owner = h.rd32(object + 4);
        crate::guest_call(c, CHOSEN, &[owner, 1]);
    }
}

/// An element's place on the screen: in its parent, that in its own, and so
/// on. A parent's scroll isn't in it.
fn rect(h: &Host, c: &mut Cpu, element: u32) -> [f32; 4] {
    let sp = c.r[13];
    let out = sp - 0x20;
    c.r[13] = out;
    let mut r = [0.0; 4];
    let mut e = element;
    for depth in 0..10 {
        if e == 0 {
            break;
        }
        crate::guest_call(c, ROW_RECT, &[out, e]);
        let v = |o: u32| h.rd16(out + o) as i16 as f32;
        r[0] += v(0);
        r[1] += v(2);
        if depth == 0 {
            (r[2], r[3]) = (v(4), v(6));
        }
        e = h.rd32(e + 0x3c);
    }
    c.r[13] = sp;
    r
}

/// The page up.
fn top(frame: u64) -> Option<usize> {
    PAGES.iter().enumerate().filter(|(_, p)| p.open.load(Relaxed) && p.last.load(Relaxed) + 10 > frame).max_by_key(|(_, p)| p.last.load(Relaxed)).map(|e| e.0)
}

pub fn screen(frame: u64) -> Option<&'static Screen> {
    top(frame).map(|i| PAGES[i].screen)
}

pub fn is_saves(s: &Screen) -> bool {
    std::ptr::eq(s, &screens::SAVE_LIST)
}

fn index_of(s: &Screen) -> Option<usize> {
    PAGES.iter().position(|p| std::ptr::eq(p.screen, s))
}

/// The box on a row of page `i`.
fn box_on(i: usize, [_, y, _, h]: [f32; 4]) -> [f32; 4] {
    let p = &PAGES[i];
    let (top, bottom) = (y + p.less / 2.0, y + h - p.less / 2.0);
    if i != SAVES {
        return [240.0 - p.width / 2.0, top, p.width, bottom - top];
    }
    // Only the part in sight; a row wholly out of it (its scroll comes with
    // the next step) waits at the edge.
    let y = y.clamp(TOP - h + LEAST, BOTTOM - LEAST);
    let (top, bottom) = ((y + p.less / 2.0).max(TOP + p.less / 2.0), (y + h - p.less / 2.0).min(BOTTOM - p.less / 2.0));
    [240.0 - p.width / 2.0, top, p.width, bottom - top]
}

/// The rows of `s` that can be chosen, as buttons (None: not one of these
/// screens; none yet before its first step).
pub fn buttons(s: &Screen) -> Option<Vec<Btn>> {
    let i = index_of(s)?;
    let g = ROWS.lock().unwrap();
    let rows = g.as_ref().filter(|r| r.page == i).map_or(&[][..], |r| &r.rows);
    Some(rows.iter().map(|&(k, r)| Btn { name: NAMES[k], rect: box_on(i, r), press: None, when: None }).collect())
}

fn row_of(name: &str) -> Option<usize> {
    NAMES.iter().position(|n| *n == name)
}

/// Chooses a row, on the game's next step.
pub fn choose(s: &Screen, name: &str) {
    if let (Some(i), Some(row)) = (index_of(s), row_of(name)) {
        CHOOSE_ON.store(i as u32 + 1, Relaxed);
        CHOOSE.store(row as u32 + 1, Relaxed);
    }
}

/// What input.rs built this frame's drawing for, and the box's row.
pub fn built(s: Option<&Screen>, focus: Option<&str>) {
    BUILT.store(s.and_then(index_of).map_or(0, |i| i as u32 + 1), Relaxed);
    FOCUS.store(focus.and_then(row_of).map_or(0, |r| r as u32 + 1), Relaxed);
}

/// At draw time: the box for the frame being presented, given the one
/// input.rs had. None over a screen it wasn't built for (a menu opened or
/// closed since); a save list's where its row is now.
pub fn box_now(frame: u64, given: Option<[f32; 4]>) -> Option<[f32; 4]> {
    let (up, built) = (top(frame).map_or(0, |i| i as u32 + 1), BUILT.load(Relaxed));
    if up != built {
        return None;
    }
    given?;
    if up == 0 {
        return given;
    }
    let row = FOCUS.load(Relaxed) as usize;
    let g = ROWS.lock().unwrap();
    let r = g.as_ref().filter(|r| r.page as u32 + 1 == up)?;
    r.rows.iter().find(|e| e.0 + 1 == row).map(|e| box_on(r.page, e.1))
}

// -------------------------------------------------------------- scrolling

fn max_scroll(rows: usize) -> i32 {
    rows.saturating_sub(SHOWN) as i32 * ROW
}

fn rows() -> usize {
    ROWS.lock().unwrap().as_ref().filter(|r| r.page == SAVES).map_or(0, |r| r.rows.len())
}

/// How far the save list is scrolled (or will be on its next step).
pub fn scroll() -> i32 {
    SCROLL.load(Relaxed)
}

pub fn scroll_to(y: i32) {
    let y = y.clamp(0, max_scroll(rows()));
    if SCROLL.swap(y, Relaxed) != y {
        SCROLL_SET.store(true, Relaxed);
    }
}

/// The wheel: rows down (up: negative), back on the grid.
pub fn wheel(by: i32) {
    scroll_to(wheeled(scroll(), by));
}

fn wheeled(y: i32, by: i32) -> i32 {
    // From between two rows, the first notch goes to the next one.
    let from = if by > 0 { y.div_euclid(ROW) } else { (y + ROW - 1).div_euclid(ROW) };
    (from + by) * ROW
}

/// Scrolls so that row `n` is wholly in sight and the rows are on the grid.
pub fn show(n: usize) {
    scroll_to(shown(n as i32, scroll()));
}

fn shown(n: i32, y: i32) -> i32 {
    let first = (y + ROW / 2).div_euclid(ROW);
    first.clamp(n + 1 - SHOWN as i32, n).max(0) * ROW
}

/// The row nearest to `n` with enough of it in sight to be pointed at.
pub fn in_sight(n: usize) -> usize {
    sight(n as i32, scroll(), rows() as i32)
}

fn sight(n: i32, y: i32, rows: i32) -> usize {
    let least = LEAST as i32;
    let first = (y + least - 1).div_euclid(ROW).max(0);
    let last = ((y + ROW * SHOWN as i32 - least).div_euclid(ROW)).min(rows - 1).max(first);
    n.clamp(first, last) as usize
}

/// A point of the save list's rows or its scroll bar, where a press starts a
/// click or a drag.
pub fn on_list((x, y): (f32, f32)) -> bool {
    (62.0..470.0).contains(&x) && (TOP..BOTTOM).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_keep_the_row_in_sight_on_the_grid() {
        assert_eq!(shown(0, 0), 0);
        assert_eq!(shown(4, 0), 0);
        assert_eq!(shown(5, 0), 40);
        assert_eq!(shown(10, 0), 240);
        assert_eq!(shown(3, 240), 120);
        // From a drag's place between rows: on the grid again.
        for y in 0..=240 {
            for n in 0..11 {
                let s = shown(n, y);
                assert!(s % 40 == 0 && s <= n * 40 && n * 40 + 40 <= s + 200, "row {n} from {y}: {s}");
            }
        }
    }

    #[test]
    fn the_wheel_goes_a_row_a_notch() {
        assert_eq!((wheeled(0, 1), wheeled(80, -1)), (40, 40));
        assert_eq!((wheeled(96, 1), wheeled(96, -1)), (120, 80));
    }

    #[test]
    fn the_box_stays_on_a_row_in_sight() {
        assert_eq!(sight(0, 0, 11), 0);
        assert_eq!(sight(0, 80, 11), 2);
        assert_eq!(sight(10, 0, 11), 4);
        // 16 of row 3 left in sight at 96 (it can be pointed at), 10 at 110.
        assert_eq!(sight(0, 104, 11), 2);
        assert_eq!(sight(0, 110, 11), 3);
        assert_eq!(sight(3, 0, 1), 0);
        for y in 0..=240 {
            for n in 0..11 {
                let b = box_on(SAVES, [62.0, TOP + (sight(n, y, 11) as i32 * 40 - y) as f32, 355.0, 40.0]);
                assert!(b[1] >= TOP && b[1] + b[3] <= BOTTOM && b[3] >= 9.0, "{y} {n} {b:?}");
            }
        }
    }

    #[test]
    fn boxes_as_in_the_mock() {
        assert_eq!(box_on(0, [48.0, 165.0, 384.0, 40.0]), [130.0, 167.0, 220.0, 36.0]);
        assert_eq!(box_on(SAVES, [62.0, 94.0, 355.0, 40.0]), [56.0, 96.0, 368.0, 36.0]);
        // Spanish weapon set; Story scores.
        assert_eq!(box_on(3, [48.0, 106.0, 384.0, 66.0]), [56.0, 108.0, 368.0, 62.0]);
        assert_eq!(box_on(STORY, [62.0, 101.0, 355.0, 40.0]), [56.0, 104.0, 368.0, 34.0]);
    }
}
