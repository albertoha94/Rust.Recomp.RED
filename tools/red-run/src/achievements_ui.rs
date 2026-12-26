//! The achievements in the game (mock approved 2026-12-19, popup at the
//! bottom centre): a popup for a new one, an "Achievements" row in Extras
//! and its page. The game has all 36 but shows them nowhere.
//!
//! Extras is the game's own screen: its handler 0xa08c8(O, msg) runs every
//! step. Its rows are the elements of the list O+8 (as in menus.rs); one's
//! y is the half word at +0x26, and it is drawn (text, dark band, line)
//! while the bits 0x0808 of +0xc are set. "About" is moved down a row for
//! the port's, and all four (the heading too) are hidden under the page.
//! Both are drawn as the frame is presented, by what that step did.

use crate::gfx::{label_width, Ui};
use crate::labels::{self, say};
use crate::palette::{rgba, ACCENT_HI, INK, WHITE};
use crate::{achievements, Cpu, Host};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const EXTRAS: u32 = 0xa08c8;
const DRAWN: u32 = 0x0808;
/// A row's height.
const ROW: f32 = 40.0;
/// The row in Extras: its name (screens.rs) and middle.
pub const NAME: &str = "Achievements";
const ROW_Y: f32 = 245.0;

/// The page was asked for (input.rs); what the game's last step did.
static OPEN: AtomicBool = AtomicBool::new(false);
static HIDDEN: AtomicBool = AtomicBool::new(false);
/// Frame (+1) of Extras' last step.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Extras just opened (its object) and has had no step yet: the frame drawn
/// then shows it already.
static OPENING: AtomicU32 = AtomicU32::new(0);
/// The first row in sight, from 0.
static TOP: AtomicI32 = AtomicI32::new(0);

pub const SHOWN: i32 = 5;
const MAX: i32 = achievements::LIST.len() as i32 - SHOWN;

pub fn hooks() -> [u32; 1] {
    [EXTRAS]
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if addr != EXTRAS {
        let o = OPENING.load(Relaxed);
        if o != 0 {
            LAST.store(frame + 1, Relaxed);
            arrange(h, o);
        }
        return;
    }
    let (object, msg) = (c.r[0], c.r[1]);
    let kind = crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]);
    OPENING.store(if kind == 1 { object } else { 0 }, Relaxed);
    match kind {
        1 => OPEN.store(false, Relaxed),
        // Closed within the frame it last stepped in: not drawn in it.
        2 => {
            OPEN.store(false, Relaxed);
            LAST.store(0, Relaxed);
        }
        3 => LAST.store(frame + 1, Relaxed),
        _ => {}
    }
    arrange(h, object);
}

/// Extras' own rows as the port wants them now.
fn arrange(h: &Host, object: u32) {
    let (elements, count) = (h.rd32(object + 12), h.rd32(object + 16));
    if elements == 0 || count != 3 {
        return;
    }
    let row = |i: u32| h.rd32(elements + i * 4);
    let y = |e: u32| h.rd32(e + 0x24) >> 16;
    let (want, about) = (y(row(1)) + 2 * ROW as u32, row(2));
    if y(about) != want {
        h.wr32(about + 0x24, (h.rd32(about + 0x24) & 0xffff) | want << 16);
    }
    let open = OPEN.load(Relaxed);
    if HIDDEN.swap(open, Relaxed) != open {
        let parent = h.rd32(about + 0x3c);
        let (list, n) = (h.rd32(parent + 0x60), h.rd32(parent + 0x64));
        for i in 0..n.min(8) {
            let e = h.rd32(list + i * 4);
            let flags = h.rd32(e + 0xc);
            h.wr32(e + 0xc, if open { flags & !DRAWN } else { flags | DRAWN });
        }
    }
}

// --------------------------------------------------------------- the page

pub fn open() {
    TOP.store(0, Relaxed);
    OPEN.store(true, Relaxed);
}

pub fn close() {
    OPEN.store(false, Relaxed);
}

/// The page is up (asked for, over Extras).
pub fn is_open() -> bool {
    OPEN.load(Relaxed)
}

pub fn top() -> i32 {
    TOP.load(Relaxed)
}

/// Scrolls to row `n` at the top; whether that moved it.
pub fn scroll_to(n: i32) -> bool {
    let n = n.clamp(0, MAX);
    TOP.swap(n, Relaxed) != n
}

const LIST_TOP: f32 = 94.0;
const LIST_H: f32 = ROW * SHOWN as f32;
const BAR: [f32; 4] = [468.0, LIST_TOP, 5.0, LIST_H];

fn thumb(top: i32) -> (f32, f32) {
    let h = LIST_H * SHOWN as f32 / achievements::LIST.len() as f32;
    (LIST_TOP + (LIST_H - h) * top as f32 / MAX as f32, h)
}

/// A press on the scroll bar: where on the thumb it took hold (from its
/// top), or how far to page (beside the thumb).
pub enum Bar {
    Thumb(f32),
    Page(i32),
}

pub fn bar_at((x, y): (f32, f32)) -> Option<Bar> {
    if !(BAR[0] - 6.0..480.0).contains(&x) || !(BAR[1]..BAR[1] + BAR[3]).contains(&y) {
        return None;
    }
    let (t, h) = thumb(top());
    Some(if y < t {
        Bar::Page(-SHOWN)
    } else if y >= t + h {
        Bar::Page(SHOWN)
    } else {
        Bar::Thumb(y - t)
    })
}

/// The row at the top with the thumb held `grip` from its top at height `y`.
pub fn dragged(y: f32, grip: f32) -> i32 {
    let h = thumb(0).1;
    ((y - grip - LIST_TOP) / (LIST_H - h) * MAX as f32).round() as i32
}

const TITLE: [f32; 3] = [0.886, 0.878, 0.282];
const TEXT: [f32; 3] = [0.77, 0.81, 0.80];
const GREY: [f32; 3] = [0.55, 0.58, 0.58];
const GOLD: [f32; 3] = [0.91, 0.81, 0.275];
const RING_OFF: [f32; 3] = [0.38, 0.42, 0.42];
/// The game's own letters, white and greyed.
const GAME_WHITE: [f32; 3] = [0.81, 0.81, 0.81];
const GAME_GREY: [f32; 3] = [0.40, 0.40, 0.40];

/// The game's band behind a row and the white line under it: strongest in the
/// middle, gone 190 points to each side (measured on "About").
fn band(ui: &mut Vec<Ui>, y: f32, h: f32) {
    sides(ui, y, h, [0.0, 0.0, 0.0, 0.95]);
}

fn line(ui: &mut Vec<Ui>, y: f32) {
    sides(ui, y - 0.7, 0.9, [1.0, 1.0, 1.0, 0.83]);
}

fn sides(ui: &mut Vec<Ui>, y: f32, h: f32, c: [f32; 4]) {
    let none = [c[0], c[1], c[2], 0.0];
    ui.push(Ui::Across([50.0, y, 190.0, h], none, c));
    ui.push(Ui::Across([240.0, y, 190.0, h], c, none));
}

fn star(c: (f32, f32), r: f32) -> Vec<(f32, f32)> {
    (0..10)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
            let q = if i % 2 == 0 { r } else { r * 0.42 };
            (c.0 + q * a.cos(), c.1 + q * a.sin())
        })
        .collect()
}

fn medal(ui: &mut Vec<Ui>, c: (f32, f32), r: f32, on: bool) {
    let ring = rgba(if on { ACCENT_HI } else { RING_OFF }, 1.0);
    ui.push(Ui::Circle(c, r, rgba(INK, 0.75)));
    ui.push(Ui::Ring(c, r - 0.7, r + 0.7, ring, ring));
    if on {
        let gold = rgba(GOLD, 1.0);
        ui.push(Ui::Poly(star(c, r * 0.64), gold, gold));
    } else {
        ui.push(Ui::Poly(star(c, r * 0.68), ring, ring));
        ui.push(Ui::Poly(star(c, r * 0.46), rgba(INK, 1.0), rgba(INK, 1.0)));
    }
}

fn game(ui: &mut Vec<Ui>, text: &str, x: f32, cy: f32, c: [f32; 3]) {
    ui.push(crate::gamefont::line((x, cy), text, 1.0, rgba(c, 1.0)));
}

fn right(ui: &mut Vec<Ui>, text: &str, x: f32, cy: f32, size: f32, c: [f32; 3]) {
    ui.push(Ui::Label((x - label_width(text, size), cy), text.into(), size, rgba(c, 1.0)));
}

fn page(ui: &mut Vec<Ui>, got: u64, top: i32) {
    band(ui, 64.0, LIST_TOP - 64.0);
    let title = say("ACHIEVEMENTS");
    let points_word = say("points");
    game(ui, title, 240.0 - crate::gamefont::width(title) / 2.0, 77.0, TITLE);
    right(ui, &format!("{} / {}", got.count_ones(), achievements::LIST.len()), 418.0, 78.0, 17.0, WHITE);
    line(ui, LIST_TOP);
    for i in 0..SHOWN {
        let n = (top + i) as usize;
        let (_, name, points, _) = achievements::LIST[n];
        let on = got >> (n + 1) & 1 != 0;
        let (big, small) = if on { (GAME_WHITE, TEXT) } else { (GAME_GREY, GREY) };
        let y = LIST_TOP + ROW * i as f32;
        let cy = y + ROW / 2.0;
        band(ui, y, ROW);
        medal(ui, (76.0, cy), 11.5, on);
        game(ui, name, 98.0, cy - 7.5, big);
        let what = labels::achievement(n);
        let size = labels::line_size(13.5, what, 408.0 - label_width(points_word, 12.0) - 98.0);
        ui.push(Ui::Label((98.0, cy + 11.0), what.into(), size, rgba(small, 1.0)));
        let p = points.to_string();
        game(ui, &p, 416.0 - crate::gamefont::width(&p), cy - 7.5, big);
        right(ui, points_word, 416.0, cy + 11.0, 12.0, small);
        line(ui, y + ROW);
    }
    let edge = [1.0, 1.0, 1.0, 0.55];
    for r in [[BAR[0], BAR[1], 0.6, BAR[3]], [BAR[0] + 4.4, BAR[1], 0.6, BAR[3]], [BAR[0], BAR[1], 5.0, 0.6], [BAR[0], BAR[1] + BAR[3] - 0.6, 5.0, 0.6]] {
        ui.push(Ui::Rect(r, edge));
    }
    let (t, h) = thumb(top);
    ui.push(Ui::Rect([BAR[0], t, 5.0, h], [0.84, 0.855, 0.863, 1.0]));
}

/// The page is in the frame being presented.
pub fn page_drawn(frame: u64) -> bool {
    HIDDEN.load(Relaxed) && LAST.load(Relaxed) > frame
}

/// The row in Extras, or the page, for the frame being presented: only if
/// Extras ran in it.
pub fn frame(frame: u64) -> Vec<Ui> {
    let mut ui = Vec::new();
    if LAST.load(Relaxed) <= frame {
        return ui;
    }
    if page_drawn(frame) {
        page(&mut ui, achievements::got(), top());
    } else {
        band(&mut ui, ROW_Y - 20.0, ROW);
        let name = say(NAME);
        game(&mut ui, name, 240.0 - crate::gamefont::width(name) / 2.0, ROW_Y, GAME_WHITE);
        line(&mut ui, ROW_Y + 20.0);
    }
    ui
}

// -------------------------------------------------------------- the popup

const FADE_IN: f32 = 0.3;
const STAY: f32 = 4.0;
const FADE_OUT: f32 = 0.5;
/// Interrupted: gone this fast; shown again in full unless it was up this long.
const GIVE_WAY: f32 = 0.2;
const READ: f32 = 2.5;
/// Between two, and from the moment its place is free.
const PAUSE: f32 = 0.3;
/// This many waiting are told in one.
const MANY: usize = 4;

#[derive(Clone, PartialEq, Debug)]
struct Item {
    name: String,
    points: u32,
    /// Told in one: how many (`name` is for the log then).
    many: Option<usize>,
}

struct Popups {
    waiting: VecDeque<Item>,
    /// The one up, and for how long it was.
    now: Option<(Item, f32)>,
    alpha: f32,
    pause: f32,
    last: f64,
}

/// Whether its place is free, for the frame being presented.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Free,
    /// Something in gameplay is there now: a quick fade.
    Taken,
    /// Another screen: gone at once.
    Away,
}

static POPUPS: Mutex<Popups> = Mutex::new(Popups::new());

impl Popups {
    const fn new() -> Popups {
        Popups { waiting: VecDeque::new(), now: None, alpha: 0.0, pause: 0.0, last: 0.0 }
    }

    /// RecompLauncher shows the notices (launcher.rs `quiet`): nothing is up
    /// or waits. What was to come here goes to the launcher as an event too.
    fn hush(&mut self) {
        self.waiting.clear();
        self.now = None;
        (self.alpha, self.pause) = (0.0, 0.0);
    }

    /// A frame `dt` seconds after the last: what to show and how visible.
    fn step(&mut self, dt: f32, place: Place) -> Option<(Item, f32)> {
        let free = place == Place::Free;
        if let Some((_, age)) = self.now.as_mut() {
            if free && *age < STAY {
                *age += dt;
                self.alpha = (self.alpha + dt / FADE_IN).min(1.0);
            } else {
                self.alpha -= match place {
                    Place::Free => dt / FADE_OUT,
                    Place::Taken => dt / GIVE_WAY,
                    Place::Away => 1.0,
                };
            }
            if self.alpha <= 0.0 {
                self.alpha = 0.0;
                self.pause = 0.0;
                if let Some((item, _)) = self.now.take().filter(|n| n.1 < READ) {
                    self.waiting.push_front(item);
                }
            }
        } else {
            self.pause = if free { self.pause + dt } else { 0.0 };
            if self.pause >= PAUSE && !self.waiting.is_empty() {
                let item = if self.waiting.len() >= MANY {
                    let all: Vec<Item> = self.waiting.drain(..).collect();
                    Item { name: format!("{} achievements", all.len()), points: all.iter().map(|i| i.points).sum(), many: Some(all.len()) }
                } else {
                    self.waiting.pop_front()?
                };
                self.now = Some((item, 0.0));
            }
        }
        self.now.as_ref().filter(|_| self.alpha > 0.0).map(|n| (n.0.clone(), self.alpha))
    }
}

/// A new one, by its id.
pub fn earned(id: usize) {
    let (_, name, points, _) = achievements::LIST[id - 1];
    POPUPS.lock().unwrap().waiting.push_back(Item { name: name.into(), points, many: None });
}

const Y: f32 = 280.0;
const H: f32 = 34.0;

fn plate(i: &Item) -> Vec<Ui> {
    let what = say(if i.many.is_some() { "Unlocked" } else { "Achievement unlocked" });
    let name = i.many.map_or(i.name.clone(), |n| format!("{n} {}", say("achievements")));
    let points = format!("+{}", i.points);
    let w = (label_width(&name, 17.0).max(label_width(what, 13.0)) + 36.0 + 16.0 + label_width(&points, 17.0)).max(170.0);
    let x = 240.0 - w / 2.0;
    let mut ui = vec![Ui::Rect([x, Y, w, H], rgba(INK, 0.72)), Ui::Rect([x, Y + H - 1.0, w, 1.0], rgba(ACCENT_HI, 1.0))];
    medal(&mut ui, (x + 18.0, Y + 16.5), 11.5, true);
    ui.push(Ui::Label((x + 36.0, Y + 10.0), what.into(), 13.0, rgba(ACCENT_HI, 1.0)));
    ui.push(Ui::Label((x + 36.0, Y + 23.0), name, 17.0, rgba(WHITE, 1.0)));
    right(&mut ui, &points, x + w - 8.0, Y + 16.5, 17.0, GOLD);
    ui
}

/// The popup for the frame being presented.
pub fn popup(now: f64, place: Place) -> Vec<Ui> {
    let mut p = POPUPS.lock().unwrap();
    let dt = if p.last == 0.0 { 0.0 } else { (now - p.last).clamp(0.0, 0.1) };
    p.last = now;
    let before = p.alpha > 0.0;
    if crate::launcher::quiet() {
        p.hush();
    }
    let shown = p.step(dt as f32, place);
    if shown.is_some() != before && std::env::var_os("RED_INPUTLOG").is_some() {
        println!("popup: {}, frame {}", shown.as_ref().map_or("gone", |s| &s.0.name), crate::frames());
    }
    let Some((item, a)) = shown else { return Vec::new() };
    plate(&item).into_iter().map(|u| u.faded(a)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(n: usize) -> Popups {
        let mut p = Popups::new();
        p.waiting = (0..n).map(|i| Item { name: format!("{i}"), points: 10, many: None }).collect();
        p
    }

    /// The names shown over `secs` and for how long in full, the place as
    /// `place` says.
    fn run(p: &mut Popups, secs: f32, place: impl Fn(f32) -> Place) -> Vec<(String, f32)> {
        let mut out: Vec<(String, f32)> = Vec::new();
        for k in 0..(secs * 60.0) as i32 {
            if let Some((i, a)) = p.step(1.0 / 60.0, place(k as f32 / 60.0)) {
                if out.last().is_none_or(|l| l.0 != i.name) {
                    out.push((i.name, 0.0));
                }
                if a >= 1.0 {
                    out.last_mut().unwrap().1 += 1.0 / 60.0;
                }
            }
        }
        out
    }

    #[test]
    fn one_after_another() {
        let seen = run(&mut with(3), 20.0, |_| Place::Free);
        assert_eq!(seen.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["0", "1", "2"]);
        assert!(seen.iter().all(|s| (3.5..4.1).contains(&s.1)), "{seen:?}");
        assert_eq!(run(&mut with(5), 20.0, |_| Place::Free)[0].0, "5 achievements");
    }

    #[test]
    fn the_launchers_notice_replaces_it() {
        let mut p = with(2);
        assert_eq!(run(&mut p, 1.0, |_| Place::Free).len(), 1);
        p.hush();
        assert!(run(&mut p, 20.0, |_| Place::Free).is_empty());
        // The launcher gone: a new one shows.
        p.waiting.push_back(Item { name: "later".into(), points: 10, many: None });
        assert_eq!(run(&mut p, 6.0, |_| Place::Free)[0].0, "later");
    }

    #[test]
    fn it_waits_and_shows_again() {
        // Away at first: nothing until its place is free.
        let mut p = with(1);
        assert!(run(&mut p, 5.0, |_| Place::Away).is_empty());
        // Cut short after 1 s: again in full.
        let seen = run(&mut p, 12.0, |t| if (1.3..3.0).contains(&t) { Place::Taken } else { Place::Free });
        assert!(seen[0].1 > 4.0, "{seen:?}");
        assert!(p.now.is_none() && p.waiting.is_empty());
        // After 3 s of it: read, not again.
        let mut p = with(1);
        run(&mut p, 5.0, |t| if t > 3.3 { Place::Taken } else { Place::Free });
        assert!(p.now.is_none() && p.waiting.is_empty());
    }

    #[test]
    fn the_scroll_bar_goes_to_both_ends() {
        assert_eq!(dragged(LIST_TOP, 0.0), 0);
        assert_eq!(dragged(LIST_TOP + LIST_H - thumb(0).1 + 3.0, 3.0), MAX);
        for n in 0..=MAX {
            assert_eq!(dragged(thumb(n).0 + 2.0, 2.0), n);
        }
    }
}
