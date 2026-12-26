//! The phone's Map and the notes opened from its Log (approved 2026-12-16):
//! the port's keys for them, the Map's floor buttons, and what is written on
//! them (the keys, a note's page count). phone.rs says which page is up and
//! calls `step` on its every step; everything is done there by the game's
//! own functions, and drawn from the game's state as the frame is presented.
//!
//! - Map (0xcee08, the map object at page+8): the floor is the byte map+0x84
//!   (0 = the lowest), how many at +0x90; 0xe0658 / 0xe066a go a floor up /
//!   down, 0xcef5c then writes its name and shows or hides the game's + / -.
//!   0xe0b20(map, &(dx, dy)) moves the picture (+x shows what is to the
//!   right, +y what is below) and stops at its edges, each axis apart.
//! - Note (0xd9cdc): its text object at page+0x14: the item at +4 (pages at
//!   item+0x30), the page from 0 at +8, as a picked-up memo's (notes.rs).

use crate::actions::{self, Pad, Scheme};
use crate::gfx::{label_width, Ui};
use crate::labels::{self, Word};
use crate::palette::{rgba, ACCENT, ACCENT_HI, INK, WHITE};
use crate::{phone, round, sound, Cpu, Host};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

const FLOOR_UP: u32 = 0xe0658;
const FLOOR_DOWN: u32 = 0xe066a;
const FLOOR_SHOWN: u32 = 0xcef5c;
const PAN: u32 = 0xe0b20;
const NEXT_PAGE: u32 = 0xbfd10;
const PREV_PAGE: u32 = 0xbfd28;

/// The Map moves this fast with a key or the stick all the way (points / s).
const PAN_SPEED: f64 = 220.0;

/// A round button's size; the plates, from its centre (the Map's) or at a
/// place (a note's, under the game's own arrows).
const D: f32 = 45.3;
const UP_AT: (f32, f32) = (457.0, 110.0);
const DOWN_AT: (f32, f32) = (457.0, 214.0);
const PREV_PLATE: [f32; 4] = [1.1, 49.0, 44.0, 40.0];
const NEXT_PLATE: [f32; 4] = [434.9, 49.0, 44.0, 40.0];
/// The strip right of the map: the game's + and - had their touches there.
const STRIP: [f32; 4] = [425.0, 60.0, 55.0, 260.0];

fn floor_plate(at: (f32, f32)) -> [f32; 4] {
    [at.0 - 21.0, at.1 + 26.0, 42.0, 52.0]
}

/// The button and its plate: what a click takes, and the box under the
/// pointer, as at the end of a chapter (round.rs).
fn floor_box(at: (f32, f32)) -> [f32; 4] {
    let (p, top) = (floor_plate(at), at.1 - D / 2.0);
    [at.0 - D / 2.0, top, D, p[1] + p[3] - top]
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

/// Floors or pages to go by (-1 / 1) on the page up now, asked by input.rs.
static TURN: AtomicI32 = AtomicI32::new(0);
/// The way the Map moves, -1..1 each (as f32 bits).
static WAY: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
/// The last step's time and the parts of a point not moved yet.
static LEFT: Mutex<(f64, f64, f64)> = Mutex::new((0.0, 0.0, 0.0));

/// A floor up / down, or the next / previous page of the note.
pub fn turn(by: i32) {
    TURN.store(by, Relaxed);
}

/// Moves the Map this way until told otherwise.
pub fn set_way(w: (f32, f32)) {
    WAY[0].store(w.0.to_bits(), Relaxed);
    WAY[1].store(w.1.to_bits(), Relaxed);
}

/// A page opened: nothing asked for before is for it.
pub fn opened() {
    TURN.store(0, Relaxed);
    set_way((0.0, 0.0));
    *LEFT.lock().unwrap() = (0.0, 0.0, 0.0);
}

/// The Map's floor and how many there are.
fn floors(h: &Host, page: u32) -> (u32, u32) {
    let map = h.rd32(page + 8);
    if map == 0 { (0, 0) } else { (h.rd8(map + 0x84) as u32, h.rd32(map + 0x90)) }
}

/// A note's page (from 0) and how many it has.
fn pages(h: &Host, page: u32) -> (u32, u32) {
    let item = h.rd32(page + 0x18);
    if item == 0 { (0, 0) } else { (h.rd16(page + 0x1c) as u32, h.rd16(item + 0x30) as u32) }
}

/// Once a step of the Map.
pub fn step_map(h: &Host, c: &mut Cpu, page: u32) {
    let map = h.rd32(page + 8);
    if map == 0 {
        return;
    }
    let by = TURN.swap(0, Relaxed);
    if by != 0 {
        let (floor, n) = floors(h, page);
        if (by > 0 && floor + 1 < n) || (by < 0 && floor > 0) {
            crate::guest_call(c, if by > 0 { FLOOR_UP } else { FLOOR_DOWN }, &[map]);
            crate::guest_call(c, FLOOR_SHOWN, &[page]);
            sound::play(sound::SELECT);
            crate::input::log_line(&format!("map: floor {} of {n}", floors(h, page).0 + 1));
        } else {
            sound::play(sound::DUD);
        }
    }
    let way = (f32::from_bits(WAY[0].load(Relaxed)), f32::from_bits(WAY[1].load(Relaxed)));
    let (dx, dy) = travel(&mut LEFT.lock().unwrap(), h.ui.now(), way);
    if (dx, dy) != (0, 0) {
        let sp = c.r[13];
        let at = sp - 8;
        c.r[13] = at;
        h.wr32(at, (dx as u16 as u32) | ((dy as u16 as u32) << 16));
        crate::guest_call(c, PAN, &[map, at]);
        c.r[13] = sp;
    }
}

/// Whole points to move since the last step, by the time that passed: as
/// fast at any frame rate. The rest is kept for the next step.
fn travel(left: &mut (f64, f64, f64), now: f64, way: (f32, f32)) -> (i16, i16) {
    let dt = if left.0 == 0.0 { 0.0 } else { (now - left.0).clamp(0.0, 0.1) };
    left.0 = now;
    let axis = |rest: &mut f64, w: f32| {
        if w == 0.0 {
            *rest = 0.0;
            return 0;
        }
        *rest += w as f64 * PAN_SPEED * dt;
        let whole = rest.trunc();
        *rest -= whole;
        whole as i16
    };
    (axis(&mut left.1, way.0), axis(&mut left.2, way.1))
}

/// Once a step of a note.
pub fn step_note(h: &Host, c: &mut Cpu, page: u32) {
    let by = TURN.swap(0, Relaxed);
    if by == 0 {
        return;
    }
    let (at, n) = pages(h, page);
    if (by > 0 && at + 1 < n) || (by < 0 && at > 0) {
        crate::guest_call(c, if by > 0 { NEXT_PAGE } else { PREV_PAGE }, &[page + 0x14]);
        sound::play(sound::HIGHLIGHT);
        crate::input::log_line(&format!("note: page {} of {n}", pages(h, page).0 + 1));
    } else {
        sound::play(sound::DUD);
    }
}

/// What a click does on the Map or a note: Some(by) the port's own
/// button, Some(0) nothing (the game's old places), None: the game's touch.
pub fn click(h: &Host, frame: u64, p: (f32, f32)) -> Option<i32> {
    match phone::up_page(frame)? {
        (phone::MAP, page) => {
            let (floor, n) = floors(h, page);
            // With their plates: the game's old - was where "Floor up" is
            // written now, and a click there goes up.
            if inside(floor_box(UP_AT), p) && floor + 1 < n {
                Some(1)
            } else if inside(floor_box(DOWN_AT), p) && floor > 0 {
                Some(-1)
            } else {
                inside(STRIP, p).then_some(0)
            }
        }
        (phone::NOTE, page) => {
            let (at, n) = pages(h, page);
            let by = if p.1 >= PREV_PLATE[1] + PREV_PLATE[3] {
                return None;
            } else if p.0 < 47.0 {
                -1
            } else if p.0 >= 433.0 {
                1
            } else {
                return None;
            };
            Some(if (by > 0 && at + 1 < n) || (by < 0 && at > 0) { by } else { 0 })
        }
        _ => None,
    }
}

/// The pointer on the Map (None: hidden), from input.rs.
static POINTER: Mutex<Option<(f32, f32)>> = Mutex::new(None);

pub fn set_pointer(p: Option<(f32, f32)>) {
    *POINTER.lock().unwrap() = p;
}

/// The box on the Map: round the floor button under the pointer.
pub fn map_box(h: &Host, frame: u64) -> Option<[f32; 4]> {
    let p = (*POINTER.lock().unwrap())?;
    match click(h, frame, p)? {
        1 => Some(floor_box(UP_AT)),
        -1 => Some(floor_box(DOWN_AT)),
        _ => None,
    }
}

/// A triangle of the game's own + / - (hud.rs leaves them out).
pub fn old_floor_button(at: (f32, f32)) -> bool {
    (at.0 - 457.0).abs() < 14.0 && ((at.1 - 134.5).abs() < 14.0 || (at.1 - 185.0).abs() < 14.0)
}

fn plate(ui: &mut Vec<Ui>, r: [f32; 4]) {
    ui.push(Ui::Rect(r, rgba(INK, 0.5)));
    ui.push(Ui::Rect([r[0], r[1] + r[3] - 1.0, r[2], 1.0], rgba(ACCENT_HI, 1.0)));
}

/// The plates' words, 14 high (in English).
const TEXT: f32 = 14.0;

/// A word `size` high, centred on (`x`, `y`).
fn word(ui: &mut Vec<Ui>, t: Word, size: f32, x: f32, y: f32) {
    ui.push(Ui::Label((x - label_width(t.text(), size) / 2.0, y), t.text().into(), size, rgba(WHITE, 1.0)));
}

fn floor_button(ui: &mut Vec<Ui>, scheme: Scheme, at: (f32, f32), cell: (f32, f32), key: (&str, &'static str), lines: [Word; 2]) {
    ui.push(Ui::Icon([at.0 - D / 2.0, at.1 - D / 2.0, D, D], [cell.0 * 64.0, cell.1 * 64.0, 64.0, 64.0], rgba(round::MENU, 1.0)));
    plate(ui, floor_plate(at));
    ui.extend(actions::prompt(scheme, key.0, Pad::Pill(key.1), (at.0, at.1 + 39.0), actions::PROMPT));
    let size = labels::size(TEXT, &[Word::FloorUp, Word::Up, Word::FloorDown, Word::Down].map(|w| (w, 40.0)));
    word(ui, lines[0], size, at.0, at.1 + 54.0);
    word(ui, lines[1], size, at.0, at.1 + 66.0);
}

/// What the port draws on the Map or a note in the frame being presented.
pub fn frame(h: &Host, frame: u64, scheme: Scheme) -> Vec<Ui> {
    let mut ui = Vec::new();
    match phone::up_page(frame) {
        Some((phone::MAP, page)) => {
            let (floor, n) = floors(h, page);
            if floor + 1 < n {
                floor_button(&mut ui, scheme, UP_AT, PLUS, ("+", "RT"), [Word::FloorUp, Word::Up]);
            }
            if floor > 0 && n > 1 {
                floor_button(&mut ui, scheme, DOWN_AT, MINUS, ("-", "LT"), [Word::FloorDown, Word::Down]);
            }
            ui.extend(crate::treasures::line(h));
        }
        Some((phone::NOTE, page)) => {
            let (at, n) = pages(h, page);
            let size = labels::size(TEXT, &[(Word::PreviousNote, 42.0), (Word::Next, 42.0)]);
            for (on, r, arm, t) in [(at > 0, PREV_PLATE, "l", Word::PreviousNote), (at + 1 < n, NEXT_PLATE, "r", Word::Next)] {
                if on {
                    let x = r[0] + r[2] / 2.0;
                    plate(&mut ui, r);
                    ui.extend(actions::arrows(scheme, arm, (x, r[1] + 13.0)));
                    word(&mut ui, t, size, x, r[1] + 28.0);
                }
            }
            if n > 1 {
                let t = format!("{} / {n}", at + 1);
                ui.push(Ui::Label((422.0 - label_width(&t, 16.0), 259.0), t, 16.0, rgba(ACCENT, 1.0)));
            }
        }
        _ => {}
    }
    ui
}

/// Their cells on the HUD's icon sheet.
const PLUS: (f32, f32) = (6.0, 2.0);
const MINUS: (f32, f32) = (4.0, 2.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_moves_as_far_at_any_rate() {
        for steps in [20, 40, 60, 144] {
            let mut left = (1.0, 0.0, 0.0);
            let (mut x, mut y) = (0, 0);
            for k in 1..=steps {
                let d = travel(&mut left, 1.0 + k as f64 / steps as f64, (1.0, -0.5));
                (x, y) = (x + d.0 as i32, y + d.1 as i32);
            }
            assert!((x - 220).abs() <= 1 && (y + 110).abs() <= 1, "{steps} steps: {x} {y}");
        }
        // Let go: the rest of a point doesn't move it later; the first step
        // after opening has no time behind it.
        let mut left = (1.0, 0.9, 0.0);
        assert_eq!(travel(&mut left, 1.01, (0.0, 0.0)), (0, 0));
        assert_eq!(left.1, 0.0);
        assert_eq!(travel(&mut (0.0, 0.0, 0.0), 50.0, (1.0, 1.0)), (0, 0));
    }

    #[test]
    fn the_old_floor_buttons_are_gone() {
        assert!(old_floor_button((457.0, 134.0)) && old_floor_button((457.0, 185.0)));
        assert!(!old_floor_button((457.0, 24.0)) && !old_floor_button((240.0, 134.0)));
        // The plates of the mock.
        assert_eq!(floor_plate(UP_AT), [436.0, 136.0, 42.0, 52.0]);
        assert_eq!(floor_plate(DOWN_AT), [436.0, 240.0, 42.0, 52.0]);
        // The old - is on the new "Floor up"; nothing is on both.
        let (up, down) = (floor_box(UP_AT), floor_box(DOWN_AT));
        assert!(inside(up, (457.0, 134.0)) && inside(up, (457.0, 185.0)) && !inside(down, (457.0, 185.0)));
        assert!(up[1] + up[3] < down[1] && !inside(up, (430.0, 120.0)) && !inside(down, (457.0, 293.0)));
    }
}
