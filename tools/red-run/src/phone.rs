//! The phone's pages. Items and the pages over it (2026-12-14): the item's
//! actions (Use or Equip, Examine, Discard, Cancel), Examine's text and the
//! Yes / No dialogs; Log, Key Items, a note, the Map (2026-12-16; the keys
//! and drawing of the last two: pda.rs). The game builds these lists as it opens them, so their
//! rows are read from it, not from a table (screens.rs).
//!
//! A list object `L` (the page's +8): +4 its row elements, +8 how many
//! (Items: 19 elements, the rows filled in are +0x34), +0x14 the selected
//! row (-1: none, or the list is moving). 0xf20f0(out, element) gives an
//! element's x, y, w, h (16-bit landscape points) inside its parent (+0x3c).
//!
//! - Items (0xd8c28 runs every step of it): the selected row is in the
//!   middle of the three slots, and the hand at the bottom right opens its
//!   actions. The game's own step to the next / last row (0xa6c32 /
//!   0xa6c64, with its sounds) selects it; with bit 1 of the list's flags
//!   (+0x1c) set it also scrolls there (0xa67a0). The port sets the bit for
//!   its own steps only. (Dragging by touch, as the port did before, is the
//!   game's other way; a drag now and then leaves no row selected, so such a
//!   list is put on the row nearest the middle: `heal`.)
//! - Actions (0xd8384): an entry the item doesn't allow isn't there at all
//!   (0xfb284: Use / Equip; 0xfb290: Discard); nothing is greyed.
//!   A touch on a row is often lost: the Items page under it still takes
//!   touches, so a row over one of its rows didn't answer (2026-12-14:
//!   Cancel and Examine, 0 of 12 each). So the port chooses a row as the
//!   game does when a touch does arrive (0xd86b0): select it, then the
//!   page's own virtual +0xc with the message of that step.
//! - Examine (0xdad20): text; Back goes to the actions.
//! - Log (0xcecc4) and Key Items (0xd4c24): the same list, but the game opens
//!   them with no row selected; the port selects the first at once. The
//!   message that opens an item's actions opens a note (0xd9cdc) from the
//!   Log and does nothing in Key Items. After a note the game has its row
//!   selected again by itself.
//! - The list has 19 row elements and its fill (0xd3b38) doesn't check: a
//!   20th entry stopped the game. The Log can have 38 (its notes and
//!   objectives), so the port gives the fill 19 of them at a time and moves
//!   those on as the selection nears an end (`fill`, `slide`).
//! - The Yes / No dialogs (0xce9b8): throw the item away, and the phone
//!   options' own (delete the high scores, end the game, quit).

use crate::screens::{self, Screen};
use crate::sound::UPDATE;
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const ROW_RECT: u32 = 0xf20f0;
const STEP_DOWN: u32 = 0xa6c32;
const STEP_UP: u32 = 0xa6c64;
/// Items: the list's panel (+0x18) keeps how far it scrolled, a 16-bit y
/// (40 per row, -45 with the first row in the middle slot).
const SCROLL: u32 = 0x96;
/// The item page's selected item (r0: the list), its arrows' update.
const SELECTED: u32 = 0xfa9e8;
const ARROWS: u32 = 0xd90ea;

/// Selects row r1 of list r0.
const SELECT: u32 = 0xa674c;
/// What the row does (r0: the list, after SELECT).
const CHOICE: u32 = 0xf5602;
/// The page chose something: its sound (r0: the page's +4, r1: 1).
const CHOSEN: u32 = 0xfb9ac;
/// Items: opens the selected item's actions (r0 the page, r1 the message).
const OPEN_ACTIONS: u32 = 0xd8e74;

struct Page {
    addr: u32,
    screen: &'static Screen,
    /// The frame it last ran in (+1), and its object.
    last: AtomicU64,
    object: AtomicU32,
}

const fn page(addr: u32, screen: &'static Screen) -> Page {
    Page { addr, screen, last: AtomicU64::new(0), object: AtomicU32::new(0) }
}

/// Indices in `PAGES`.
const ITEMS: usize = 0;
const LOG: usize = 1;
const KEYS: usize = 2;
pub const MAP: usize = 3;
const OPTIONS: usize = 4;
const EXAMINE: usize = 6;
pub const NOTE: usize = 8;
/// The later entry wins when two ran in a frame (one opens over another).
static PAGES: [Page; 9] = [
    page(0xd8c28, &screens::PHONE_ITEMS),
    page(0xcecc4, &screens::PHONE_LOG),
    page(0xd4c24, &screens::PHONE_KEYS),
    page(0xcee08, &screens::PHONE_MAP),
    page(0xd7888, &screens::PHONE_OPTIONS),
    page(0xd8384, &screens::PHONE_ACTIONS),
    page(0xdad20, &screens::PHONE_EXAMINE),
    page(0xce9b8, &screens::PHONE_CONFIRM),
    page(0xd9cdc, &screens::PHONE_NOTE),
];

/// Items, Log, Key Items: one stop, the selected row.
fn is_list(i: usize) -> bool {
    i <= KEYS
}

/// The same, for input.rs.
pub fn is_list_screen(s: &Screen) -> bool {
    PAGES[..=KEYS].iter().any(|p| std::ptr::eq(p.screen, s))
}

/// The rows of the list on top.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Rows {
    /// Their places (Items: see `offset`).
    pub rects: Vec<[f32; 4]>,
    pub count: usize,
    pub selected: Option<usize>,
    /// Items: how far the selected row is below the middle slot: 0, or a
    /// slot (40) up or down after a touch chose the row there.
    pub offset: f32,
}

static ROWS: Mutex<Option<(usize, Rows)>> = Mutex::new(None);

/// Rows to move the item selection by (-1 / 1), asked by input.rs.
static MOVE: AtomicI32 = AtomicI32::new(0);
/// Items: the last scroll position, and the steps since it changed.
static SCROLL_Y: AtomicI32 = AtomicI32::new(-45);
static STILL: AtomicU32 = AtomicU32::new(0);

/// Moves the Items page's selection a row up (-1) or down (1).
pub fn move_selection(by: i32) {
    MOVE.store(by, Relaxed);
}

/// The row a scroll position has in the middle slot.
fn row_at(y: i32, count: u32) -> u32 {
    ((y + 45 + 20).div_euclid(40)).clamp(0, count.max(1) as i32 - 1) as u32
}

/// How far below the middle slot the selected row is, the list at `y`.
fn offset(selected: u32, y: i32) -> f32 {
    (selected as i32 * 40 - (y + 45)) as f32
}

/// The row to choose on the list on top, plus 1 (Items: any, its selected
/// one), asked by input.rs.
static CHOOSE: AtomicU32 = AtomicU32::new(0);

/// Chooses a row (from 0) of the list on top, on the game's next step.
pub fn choose(row: usize) {
    CHOOSE.store(row as u32 + 1, Relaxed);
}

pub fn hooks() -> impl Iterator<Item = u32> {
    PAGES.iter().map(|p| p.addr).chain([FILL])
}

/// The page that ran last, if one did in the last `within` frames.
fn top(frame: u64, within: u64) -> Option<usize> {
    let last = |p: &Page| p.last.load(Relaxed);
    let (i, p) = PAGES.iter().enumerate().max_by_key(|(_, p)| last(p))?;
    (last(p) != 0 && last(p) + within > frame).then_some(i)
}

/// The page up, for input.rs.
pub fn screen(frame: u64) -> Option<&'static Screen> {
    top(frame, 5).map(|i| PAGES[i].screen)
}

/// Items, the Log, Key Items or a page over Items is up, read at draw time
/// (hud.rs hides the hand from the page's first frame).
pub fn hand_hidden(frame: u64) -> bool {
    top(frame, 5).is_some_and(|i| !matches!(i, MAP | OPTIONS | NOTE))
}

/// The Map is up or just closed.
pub fn map_lately(frame: u64) -> bool {
    let last = PAGES[MAP].last.load(Relaxed);
    last != 0 && last + 5 > frame
}

/// The page that ran for this frame (or the one before) and its object.
pub fn up_page(frame: u64) -> Option<(usize, u32)> {
    top(frame, 2).map(|i| (i, PAGES[i].object.load(Relaxed)))
}

/// The box at draw time: on a list, on the selected row where the game has
/// it now (none without one); on the Map on the floor button
/// under the pointer; on a note none; else as `given`.
pub fn box_now(h: &Host, frame: u64, given: Option<[f32; 4]>) -> Option<[f32; 4]> {
    match up_page(frame) {
        Some((i, page)) if is_list(i) => {
            let list = page + 8;
            let selected = h.rd32(list + 0x14);
            let panel = h.rd32(list + 0x18);
            if panel == 0 || selected >= h.rd32(list + 0x34) {
                return None;
            }
            box_at(offset(selected, scroll(h, panel)))
        }
        Some((MAP, _)) => crate::pda::map_box(h, frame),
        Some((NOTE, _)) => None,
        _ => given,
    }
}

/// The box `off` below the middle slot: the part of it in the list's
/// window (a drag can leave a row half out of it); none if hardly any.
fn box_at(off: f32) -> Option<[f32; 4]> {
    let [x, y, w, t] = screens::SELECTED_ROW.rect;
    let (top, bottom) = ((y + off).max(WINDOW.0), (y + off + t).min(WINDOW.1));
    (bottom - top > 8.0).then_some([x, top, w, bottom - top])
}

/// Where the list's rows show, top and bottom.
const WINDOW: (f32, f32) = (69.0, 189.0);

fn scroll(h: &Host, panel: u32) -> i32 {
    h.rd16(panel + SCROLL) as i16 as i32
}

/// The rows of `s` as the game has them now (None: not one of these pages,
/// or not read yet).
pub fn rows(s: &Screen) -> Option<Rows> {
    let r = ROWS.lock().unwrap();
    r.as_ref().filter(|(i, _)| std::ptr::eq(PAGES[*i].screen, s)).map(|(_, r)| r.clone())
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if let Some(p) = PAGES.iter().find(|p| p.addr == addr) {
        let (page, msg) = (c.r[0], c.r[1]);
        let kind = crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]);
        if kind == 2 {
            // Closing: the page that opens in this frame is the one up.
            p.last.store(p.last.load(Relaxed).min(frame), Relaxed);
            return;
        }
        p.last.store(frame + 1, Relaxed);
        p.object.store(page, Relaxed);
        match (kind, p.addr) {
            (1, _) => {
                OPENED.store(true, Relaxed);
                STILL.store(0, Relaxed);
                MOVE.store(0, Relaxed);
                CHOOSE.store(0, Relaxed);
                crate::pda::opened();
                if p.addr == PAGES[MAP].addr {
                    crate::treasures::opened(h, c);
                }
            }
            (3, a) if a == PAGES[MAP].addr => crate::pda::step_map(h, c, page),
            (3, a) if a == PAGES[NOTE].addr => crate::pda::step_note(h, c, page),
            _ => {}
        }
        if CHOOSE.load(Relaxed) != 0 && top(frame, 3).is_some_and(|i| PAGES[i].addr == addr) {
            choose_now(h, c, addr);
        }
        return;
    }
    if addr != UPDATE {
        return;
    }
    let by = MOVE.swap(0, Relaxed);
    let Some(i) = top(frame, 3) else {
        *ROWS.lock().unwrap() = None;
        return;
    };
    let items = is_list(i);
    let object = PAGES[i].object.load(Relaxed);
    if matches!(i, MAP | OPTIONS | NOTE) {
        *ROWS.lock().unwrap() = None;
        return;
    }
    if i == EXAMINE {
        *ROWS.lock().unwrap() = Some((i, Rows::default()));
        return;
    }
    let list = object + 8;
    if items {
        step_items(h, c, object, by, i);
    }
    let count = h.rd32(list + if items { 0x34 } else { 8 }).min(64);
    let elements = h.rd32(list + 4);
    let selected = h.rd32(list + 0x14);
    let mut r = Rows { rects: Vec::new(), count: count as usize, selected: (selected < count).then_some(selected as usize), offset: 0.0 };
    // While the list slides (the port's step) the box waits in the middle.
    if items && r.selected.is_some() && STILL.load(Relaxed) > 3 {
        r.offset = offset(selected, SCROLL_Y.load(Relaxed));
    }
    if !items {
        let sp = c.r[13];
        let out = sp - 0x20;
        c.r[13] = out;
        for k in 0..count {
            let mut e = h.rd32(elements + k * 4);
            let mut rect = [0.0; 4];
            // The row in its parent, the parent in its own, up to the screen.
            for depth in 0..8 {
                if e == 0 {
                    break;
                }
                crate::guest_call(c, ROW_RECT, &[out, e]);
                let v = |o: u32| h.rd16(out + o) as i16 as f32;
                rect[0] += v(0);
                rect[1] += v(2);
                if depth == 0 {
                    (rect[2], rect[3]) = (v(4), v(6));
                }
                e = h.rd32(e + 0x3c);
            }
            r.rects.push(rect);
        }
        c.r[13] = sp;
    }
    *ROWS.lock().unwrap() = Some((i, r));
}

/// Items, once a step: the move asked for, or a row for a list left without
/// one (see the top).
fn step_items(h: &Host, c: &mut Cpu, page: u32, by: i32, which: usize) {
    let list = page + 8;
    let count = h.rd32(list + 0x34);
    let lost = (h.rd32(list + 0x14) as i32) < 0 && count > 0;
    let touched = (0..4).any(|f| crate::touch::is_down(h, f));
    let opened = OPENED.swap(false, Relaxed) && which != ITEMS;
    let y = scroll(h, h.rd32(list + 0x18));
    if SCROLL_Y.swap(y, Relaxed) != y || by != 0 {
        STILL.store(0, Relaxed);
    }
    let still = STILL.fetch_add(1, Relaxed);
    if which == LOG && !touched && !lost {
        slide(h, c, list, by, still);
    }
    if by == 0 && !(lost && !touched && (opened || still > HEAL_STEPS)) {
        return;
    }
    let flags = h.rd8(list + 0x1c);
    h.wr8(list + 0x1c, flags | 2);
    if lost {
        let row = if opened { 0 } else { row_at(SCROLL_Y.load(Relaxed), count) };
        crate::guest_call(c, SELECT, &[list, row]);
    }
    let moved = by != 0 && crate::guest_call(c, if by > 0 { STEP_DOWN } else { STEP_UP }, &[list]) != 0;
    h.wr8(list + 0x1c, flags);
    if !moved && !lost {
        return;
    }
    // As the page does after its own step (0xd8faa): the item's picture and
    // numbers, then the arrows.
    let item = crate::guest_call(c, SELECTED, &[list]);
    if item != 0 {
        let show = h.rd32(h.rd32(page) + 0x14);
        crate::guest_call(c, show, &[page, item, 0]);
    }
    crate::guest_call(c, ARROWS, &[page]);
}

/// Steps a list stands still with no row selected before it gets one.
const HEAL_STEPS: u32 = 15;

/// At the entry of the page's handler (r0 the page, r1 the message).
fn choose_now(h: &Host, c: &mut Cpu, addr: u32) {
    let (page, msg) = (c.r[0], c.r[1]);
    // Only on the step's own message (kind 3), as the page is up.
    let kind = h.rd32(h.rd32(msg) + 0x18);
    if crate::guest_call(c, kind, &[msg]) != 3 {
        return;
    }
    // A step still to do comes first.
    let on = PAGES.iter().position(|p| p.addr == addr).unwrap_or(ITEMS);
    if is_list(on) && MOVE.load(Relaxed) != 0 {
        return;
    }
    let row = CHOOSE.swap(0, Relaxed) - 1;
    let list = page + 8;
    if is_list(on) {
        // Nothing to open in Key Items.
        if on != KEYS && (h.rd32(list + 0x14) as i32) >= 0 {
            crate::guest_call(c, OPEN_ACTIONS, &[page, msg]);
        }
        return;
    }
    if matches!(on, EXAMINE | MAP | OPTIONS | NOTE) || row >= h.rd32(list + 8) {
        return;
    }
    crate::guest_call(c, SELECT, &[list, row]);
    let choice = crate::guest_call(c, CHOICE, &[list]);
    let act = h.rd32(h.rd32(page) + 0xc);
    crate::guest_call(c, act, &[page, row, choice, msg]);
    let owner = h.rd32(page + 4);
    crate::guest_call(c, CHOSEN, &[owner, 1]);
}

/// A list page opened and its first step hasn't run yet.
static OPENED: AtomicBool = AtomicBool::new(false);

/// Fills a list (r0) from the player's things of the kinds r3, the row
/// elements in the panel r1. A list's container (+0x2c): its entries at +0
/// (8 bytes: the item, its kinds at +0x14, and the player's count of it,
/// whose byte +4 is 0 if there is none), how many at +4.
const FILL: u32 = 0xd3b38;
/// Fills a list again as it was filled (r0).
const REFILL: u32 = 0xd3d0c;
/// The Log's kinds, and the row elements of a list.
const LOG_KINDS: u32 = 0x240;
const ROW_ELEMENTS: u32 = 19;
/// The player's things: the Log's container is at +8 of what this points to.
const THINGS: u32 = 0x238cf4;

/// The Log's entries left out before the ones in the list, how many there
/// are, and the fill the port runs itself.
static FIRST: AtomicU32 = AtomicU32::new(0);
static TOTAL: AtomicU32 = AtomicU32::new(0);
static FILLING: AtomicBool = AtomicBool::new(false);

/// At the entry of a list's fill: more entries in the Log than it has rows
/// for, and the port fills it (true: done) with 19, from `FIRST` on. The
/// others are hidden from the game's function by their count, put back
/// right after.
pub fn fill(h: &Host, c: &mut Cpu, addr: u32) -> bool {
    if addr != FILL || c.r[3] != LOG_KINDS || FILLING.load(Relaxed) {
        return false;
    }
    let things = h.rd32(THINGS) + 8;
    let (entries, n) = (h.rd32(things), h.rd32(things + 4));
    let mut counts = Vec::new();
    for k in 0..n {
        let (item, count) = (h.rd32(entries + k * 8), h.rd32(entries + k * 8 + 4));
        if h.rd32(item + 0x14) & LOG_KINDS != 0 && h.rd8(count + 4) != 0 && h.rd32(count) != 0 {
            counts.push((count + 4, h.rd8(count + 4)));
        }
    }
    let total = counts.len() as u32;
    TOTAL.store(total, Relaxed);
    // A note was open over it: the same ones as before.
    let frame = crate::frames();
    let note = PAGES[NOTE].last.load(Relaxed);
    if !SLIDING.load(Relaxed) && !(note != 0 && note + 10 > frame) {
        FIRST.store(0, Relaxed);
    }
    let first = FIRST.load(Relaxed).min(total.saturating_sub(ROW_ELEMENTS));
    FIRST.store(first, Relaxed);
    if total <= ROW_ELEMENTS {
        return false;
    }
    let hidden: Vec<_> = counts.iter().enumerate().filter(|(k, _)| !(first..first + ROW_ELEMENTS).contains(&(*k as u32))).map(|(_, e)| *e).collect();
    hidden.iter().for_each(|e| h.wr8(e.0, 0));
    FILLING.store(true, Relaxed);
    let args = [c.r[0], c.r[1], c.r[2], c.r[3]];
    let r = crate::guest_call(c, FILL, &args);
    FILLING.store(false, Relaxed);
    hidden.iter().for_each(|e| h.wr8(e.0, e.1));
    c.r[0] = r;
    true
}

static SLIDING: AtomicBool = AtomicBool::new(false);

/// Where the 19 rows should start, with row `row` of the list selected: the
/// same, or a new start with that entry about in the middle once it is at
/// an end with more entries past it.
fn new_first(first: u32, total: u32, row: u32) -> u32 {
    let end = total.saturating_sub(ROW_ELEMENTS);
    if (row == 0 && first > 0) || (row + 1 >= ROW_ELEMENTS && first < end) {
        (first + row).saturating_sub(ROW_ELEMENTS / 2).min(end)
    } else {
        first
    }
}

/// More entries than rows: the list gets others around the selected one,
/// which stays where it is on the screen.
fn slide(h: &Host, c: &mut Cpu, list: u32, by: i32, still: u32) {
    let (first, total) = (FIRST.load(Relaxed), TOTAL.load(Relaxed));
    let row = h.rd32(list + 0x14);
    if total <= ROW_ELEMENTS || (by == 0 && still < 4) {
        return;
    }
    let to = new_first(first, total, row);
    if to == first {
        return;
    }
    let panel = h.rd32(list + 0x18);
    let y = scroll(h, panel) + (first as i32 - to as i32) * 40;
    FIRST.store(to, Relaxed);
    h.wr32(list + 0x14, first + row - to);
    SLIDING.store(true, Relaxed);
    crate::guest_call(c, REFILL, &[list]);
    SLIDING.store(false, Relaxed);
    set_scroll(h, panel, y);
    SCROLL_Y.store(y, Relaxed);
    crate::input::log_line(&format!("log: entries {} to {} of {total}", to + 1, to + ROW_ELEMENTS));
}

fn set_scroll(h: &Host, panel: u32, y: i32) {
    h.wr8(panel + SCROLL, y as u8);
    h.wr8(panel + SCROLL + 1, (y >> 8) as u8);
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_box_is_on_the_selected_row() {
        assert_eq!(super::offset(0, -45), 0.0);
        assert_eq!(super::offset(2, 35), 0.0);
        // A click on the row under / over the middle: selected, not scrolled.
        assert_eq!(super::offset(1, -45), 40.0);
        assert_eq!(super::offset(1, 35), -40.0);
        assert_eq!(super::box_at(0.0), Some([51.0, 116.0, 372.0, 36.0]));
        // Dragged: a row half out of the window, and one out of it.
        assert_eq!(super::box_at(49.0), Some([51.0, 165.0, 372.0, 24.0]));
        assert_eq!((super::box_at(80.0), super::box_at(-200.0)), (None, None));
    }

    #[test]
    fn a_long_log_shows_every_entry() {
        // Down to the last and up again, a row at a time: each entry once.
        for total in [20u32, 27, 38] {
            let (mut first, mut row, mut seen) = (0, 0, vec![0]);
            let mut go = |by: i32, seen: &mut Vec<u32>| {
                let to = super::new_first(first, total, row);
                (row, first) = (first + row - to, to);
                row = (row as i32 + by).clamp(0, 18) as u32;
                seen.push(first + row);
                assert!(first + super::ROW_ELEMENTS <= total);
            };
            (1..total).for_each(|_| go(1, &mut seen));
            (1..total).for_each(|_| go(-1, &mut seen));
            let want: Vec<u32> = (0..total).chain((0..total - 1).rev()).collect();
            assert_eq!(seen, want);
        }
    }

    #[test]
    fn the_row_in_the_middle_slot() {
        // Positions seen: -5 = row 1, 35 = row 2, 75 = row 3 (of 4).
        for (y, row) in [(-45, 0), (-5, 1), (35, 2), (75, 3), (48, 2), (60, 3), (-300, 0), (500, 3)] {
            assert_eq!(super::row_at(y, 4), row, "y {y}");
        }
    }
}
