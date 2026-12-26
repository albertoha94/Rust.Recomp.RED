//! Mouse Speed, the port's own row in Settings (layout A, approved
//! 2026-12-19), at the title and in the phone.
//!
//! Both are the same page of the game: 0xd1b28(O, msg), message kind 1 opens
//! it, 2 closes it, 3 comes every step. O+0x34 is the first slider's binding,
//! whose +4 is its row; the row's parent has the six rows (children +0x60,
//! count +0x64). Each is moved up or down to leave a place after Brightness
//! and made a little lower: an element's y is the half word at +0x26, its
//! height the one at +0x3a, and a row's parts are centred in it or at its
//! foot. The port draws its own row there, with the game's letters and knob.
//!
//! The speed is the port's: the game has none for a mouse. Kept in
//! `port-settings.txt` in the home folder; Restore to Default (0x8e85c with
//! 1) puts it back in the middle. The mouse also follows Invert Y-Axis
//! (aim.rs), the byte +0x214 of the save manager.

use crate::gfx::Ui;
use crate::palette::rgba;
use crate::{Cpu, Host};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::OnceLock;

pub const NAME: &str = "Mouse Speed";

const PAGE: u32 = 0xd1b28;
const DEFAULTS: u32 = 0x8e85c;
const PHONE_PAGE: u32 = 0x12e10c;
const SAVE_MANAGER: u32 = 0x238d18;
const INVERT: u32 = 0x214;

// -------------------------------------------------------------- the speed

const MAX: i32 = 10;
const MIDDLE: i32 = 5;
/// A level faster or slower.
const STEP: f32 = 1.2;

static LEVEL: AtomicI32 = AtomicI32::new(MIDDLE);
static FILE: OnceLock<PathBuf> = OnceLock::new();

/// How many times the mouse's usual speed.
pub fn factor() -> f32 {
    times(LEVEL.load(Relaxed))
}

fn times(level: i32) -> f32 {
    STEP.powi(level - MIDDLE)
}

/// The game's Invert Y-Axis is on.
pub fn inverted(h: &Host) -> bool {
    let s = h.rd32(SAVE_MANAGER);
    s != 0 && h.rd8(s + INVERT) != 0
}

fn read(text: &str) -> Option<i32> {
    let v = text.lines().find_map(|l| l.strip_prefix("mouse_speed="))?;
    v.trim().parse().ok().filter(|v| (0..=MAX).contains(v))
}

/// The speed kept in the home folder.
pub fn load(home: &std::path::Path) {
    let file = home.join("port-settings.txt");
    if let Some(v) = std::fs::read_to_string(&file).ok().and_then(|t| read(&t)) {
        LEVEL.store(v, Relaxed);
    }
    let _ = FILE.set(file);
}

fn set(level: i32) {
    let level = level.clamp(0, MAX);
    let was = LEVEL.swap(level, Relaxed);
    if was == level {
        return;
    }
    crate::input::log_line(&format!("mouse speed: {was} -> {level}"));
    if let Some(f) = FILE.get() {
        if let Err(e) = std::fs::write(f, format!("mouse_speed={level}\n")) {
            println!("settings: {}: {e}", f.display());
        }
    }
}

pub fn can_move(by: i32) -> bool {
    (0..=MAX).contains(&(LEVEL.load(Relaxed) + by))
}

pub fn move_by(by: i32) {
    set(LEVEL.load(Relaxed) + by);
}

// --------------------------------------------------------------- the page

/// Where the rows of a page are.
pub struct Layout {
    /// The first row's y in the game (in the rows' parent), and on screen.
    first: i32,
    top: i32,
    /// A row's height in the game, and all the rows' together there.
    was: i32,
    whole: i32,
    /// A row's height now.
    now: i32,
    /// The slider's left end, and the words'.
    track: f32,
    words: f32,
}

pub static TITLE: Layout = Layout { first: 2, top: 96, was: 37, whole: 222, now: 32, track: 267.0, words: 62.8 };
pub static PHONE: Layout = Layout { first: 9, top: 68, was: 40, whole: 240, now: 34, track: 281.0, words: 50.2 };

const ROWS: i32 = 7;
/// The port's row among the seven.
const MINE: i32 = 3;
/// The game's knob and its slider's length.
const KNOB: f32 = 30.0;
const TRACK: f32 = 150.0;

impl Layout {
    /// Row `i`'s top, from the first one's.
    const fn offset(&self, i: i32) -> i32 {
        (i * self.whole * 2 + ROWS) / (ROWS * 2)
    }

    pub const fn is_phone(&self) -> bool {
        self.was == 40
    }

    /// Row `i`'s box on screen (screens.rs).
    pub const fn boxed(&self, i: i32, x: f32, w: f32) -> [f32; 4] {
        [x, (self.top + self.offset(i) + 1) as f32, w, (self.now - 2) as f32]
    }

    /// Row `i`'s middle.
    pub const fn middle(&self, i: i32) -> f32 {
        (self.top + self.offset(i)) as f32 + self.now as f32 / 2.0
    }

    /// The middle of the knob at `level`.
    fn knob(&self, level: i32) -> f32 {
        self.track + KNOB / 2.0 + (TRACK - KNOB) * level as f32 / MAX as f32
    }

    fn level(&self, x: f32) -> i32 {
        ((x - self.track - KNOB / 2.0) / (TRACK - KNOB) * MAX as f32).round().clamp(0.0, MAX as f32) as i32
    }
}

/// Frame (+1) of the page's last step; whether it is the phone's.
static LAST: AtomicU64 = AtomicU64::new(0);
static IN_PHONE: AtomicBool = AtomicBool::new(false);
/// The page just opened and has had no step yet: the next frame shows it.
static OPENING: AtomicU32 = AtomicU32::new(0);

pub fn hooks() -> [u32; 2] {
    [PAGE, DEFAULTS]
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if addr == DEFAULTS && c.r[0] != 0 {
        set(MIDDLE);
    }
    if addr != PAGE {
        let o = OPENING.load(Relaxed);
        if o != 0 && arrange(h, o) {
            LAST.store(frame + 1, Relaxed);
        }
        return;
    }
    let (object, msg) = (c.r[0], c.r[1]);
    let kind = crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]);
    OPENING.store(if kind == 1 { object } else { 0 }, Relaxed);
    match kind {
        2 => LAST.store(0, Relaxed),
        3 if arrange(h, object) => LAST.store(frame + 1, Relaxed),
        _ => {}
    }
}

/// A half word of the game's memory, by its own address.
fn half(h: &Host, a: u32) -> i32 {
    h.rd16(a) as i16 as i32
}

fn set_half(h: &Host, a: u32, v: i32) {
    if half(h, a) != v {
        let (w, shift) = (a & !3, (a & 2) * 8);
        h.wr32(w, h.rd32(w) & !(0xffff << shift) | (v as u32 & 0xffff) << shift);
    }
}

fn children(h: &Host, e: u32) -> Vec<u32> {
    let (list, n) = (h.rd32(e + 0x60), h.rd32(e + 0x64));
    if list == 0 || n > 16 { Vec::new() } else { (0..n).map(|i| h.rd32(list + i * 4)).collect() }
}

/// Puts the game's six rows in their places. False if they aren't there yet.
fn arrange(h: &Host, page: u32) -> bool {
    let phone = h.rd32(page) == PHONE_PAGE;
    IN_PHONE.store(phone, Relaxed);
    let l = if phone { &PHONE } else { &TITLE };
    let heap = |a: u32| a >= 0x4000_0000 && a & 3 == 0;
    let binding = h.rd32(page + 0x34);
    let first = if heap(binding) { h.rd32(binding + 4) } else { 0 };
    let parent = if heap(first) { h.rd32(first + 0x3c) } else { 0 };
    let rows = if heap(parent) { children(h, parent) } else { Vec::new() };
    if rows.len() != 6 || rows[0] != first {
        return false;
    }
    for (i, &row) in rows.iter().enumerate() {
        let i = i as i32;
        set_half(h, row + 0x26, l.first + l.offset(if i < MINE { i } else { i + 1 }));
        set_half(h, row + 0x3a, l.now);
        for part in children(h, row) {
            let y = half(h, part + 0x26);
            if y == (l.was + 1) / 2 {
                set_half(h, part + 0x26, l.now / 2);
            } else if y == l.was {
                set_half(h, part + 0x26, l.now);
            }
            if half(h, part + 0x3a) == l.was {
                set_half(h, part + 0x3a, l.now);
            }
        }
    }
    true
}

fn layout() -> &'static Layout {
    if IN_PHONE.load(Relaxed) { &PHONE } else { &TITLE }
}

/// A press on the port's slider (or a drag of its knob) at `x`.
pub fn drag_to(x: f32) {
    set(layout().level(x));
}

/// Whether a press at (x, y) is on the port's row, and on its slider.
pub fn at((x, y): (f32, f32)) -> Option<bool> {
    let l = layout();
    let [bx, by, bw, bh] = l.boxed(MINE, 50.0, 380.0);
    ((bx..bx + bw).contains(&x) && (by - 1.0..by + bh + 1.0).contains(&y)).then(|| (l.track - 6.0..l.track + TRACK + 6.0).contains(&x))
}

const WHITE: [f32; 3] = [0.81, 0.81, 0.81];
const TEAL: [f32; 3] = [0.455, 0.69, 0.69];
const TEAL_TRACK: [f32; 3] = [0.43, 0.75, 0.77];

/// The port's row, for the frame being presented: only if the page ran in it.
pub fn frame(frame: u64) -> Vec<Ui> {
    let mut ui = Vec::new();
    if LAST.load(Relaxed) <= frame {
        return ui;
    }
    let phone = IN_PHONE.load(Relaxed);
    let l = layout();
    let (y, cy, high) = ((l.top + l.offset(MINE)) as f32, l.middle(MINE), l.now as f32);
    if phone {
        let edge = rgba(TEAL, 0.75);
        for r in [[50.0, y, 381.0, 0.35], [50.0, y + high - 0.35, 381.0, 0.35], [50.0, y, 0.35, high], [430.65, y, 0.35, high]] {
            ui.push(Ui::Rect(r, edge));
        }
    } else {
        // The band and the line under it, as the game's other rows.
        let mut sides = |y: f32, h: f32, c: [f32; 4]| {
            let none = [c[0], c[1], c[2], 0.0];
            ui.push(Ui::Across([62.5, y, 177.5, h], none, c));
            ui.push(Ui::Across([240.0, y, 177.5, h], c, none));
        };
        sides(y, high, [0.0, 0.0, 0.0, 0.95]);
        sides(y + high, 0.9, [1.0, 1.0, 1.0, 0.83]);
    }
    ui.push(crate::gamefont::line((l.words, cy), crate::labels::say(NAME), 1.0, rgba(if phone { TEAL } else { WHITE }, 1.0)));
    // Soft at its edges, as the game's.
    let c = if phone { TEAL_TRACK } else { WHITE };
    ui.push(Ui::Rect([l.track, cy - 1.1, TRACK, 2.2], rgba(c, 0.4)));
    ui.push(Ui::Rect([l.track, cy - 0.55, TRACK, 1.1], rgba(c, 1.0)));
    ui.push(Ui::Knob([l.knob(LEVEL.load(Relaxed)) - KNOB / 2.0, cy - KNOB / 2.0, KNOB, KNOB], phone, 1.0));
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_is_the_usual_speed() {
        assert_eq!(times(MIDDLE), 1.0);
        assert!((times(0) - 0.4).abs() < 0.01 && (times(MAX) - 2.49).abs() < 0.01);
    }

    #[test]
    fn the_knob_is_under_the_mouse() {
        for l in [&TITLE, &PHONE] {
            for v in 0..=MAX {
                assert_eq!(l.level(l.knob(v)), v);
            }
            assert_eq!((l.level(0.0), l.level(480.0)), (0, MAX));
        }
    }

    #[test]
    fn a_kept_speed_is_read() {
        assert_eq!(read("mouse_speed=8\n"), Some(8));
        assert_eq!(read("other=1\r\nmouse_speed= 0\r\n"), Some(0));
        assert_eq!((read("mouse_speed=11"), read("mouse_speed=x"), read("")), (None, None, None));
    }

    #[test]
    fn the_rows_fill_the_page() {
        for (l, s) in [(&TITLE, &crate::screens::SETTINGS), (&PHONE, &crate::screens::PHONE_SETTINGS)] {
            assert_eq!(s.buttons.len() as i32, ROWS);
            assert_eq!(s.buttons[MINE as usize].name, NAME);
            assert_eq!(l.offset(ROWS), l.whole);
            for w in s.buttons.windows(2) {
                let gap = w[1].rect[1] - w[0].rect[1] - w[0].rect[3];
                assert!((1.0..=3.0).contains(&gap), "{} {gap}", w[1].name);
            }
        }
    }
}
