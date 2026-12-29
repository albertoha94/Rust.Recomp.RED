//! "Recomp settings" in the game's Options, at the title and in the phone
//! (mocks approved 2026-12-21, docs/DESIGN-CONTROLS.md): the entry and the
//! page's drawing and places. settings.rs keeps the values, input.rs gives
//! the page its input and puts the changes to use.
//!
//! Options are the game's own screens: title 0xa8838(O, msg), phone
//! 0xd7888(O, msg); message kind 1 opens one, 2 closes it, 3 comes every
//! step. Both have eight rows in the list O+8, drawn and touched while the
//! bits 0x0808 of a row's +0xc are set; five are. At the title "Get more"
//! (the App Store's link, nothing on a PC) keeps its place but its parts are
//! off, and the port's entry is drawn there (without the row the game would
//! put the others closer). In the phone the rows are made 34 high, not 40, and the entry
//! is the second. Under the page all of them are off, the title's heading
//! too. gfx.rs fades from one picture to the other (`FADE`).

use crate::gfx::{label_width, Ui};
use crate::labels::{say, Word};
use crate::palette::{rgba, ACCENT_HI, INK, WHITE};
use crate::settings::{self, From, Key, KEYS};
use crate::{gamefont, Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

pub const NAME: &str = "Recomp settings";
/// The page fades in and out in this time (s).
pub const FADE: f64 = 0.2;

const TITLE_OPTIONS: u32 = 0xa8838;
const PHONE_OPTIONS: u32 = 0xd7888;
const DRAWN: u32 = 0x0808;
const ROWS: u32 = 8;
const GET_MORE: u32 = 3;

/// The entry's band at the title, and the phone's rows: the first one, and
/// the game's y of it and both heights.
pub const TITLE_ENTRY: [f32; 4] = [48.0, 184.4, 384.0, 40.0];
const PHONE_TOP: f32 = 87.5;
const PHONE_FIRST: i32 = 29;
const PHONE_WAS: i32 = 40;
const PHONE_ROW: i32 = 34;
pub const PHONE_ENTRY: [f32; 4] = [49.5, PHONE_TOP + PHONE_ROW as f32, 381.0, PHONE_ROW as f32];

/// The page was asked for (input.rs); the game's rows are off for it.
static OPEN: AtomicBool = AtomicBool::new(false);
static HIDDEN: AtomicBool = AtomicBool::new(false);
static IN_PHONE: AtomicBool = AtomicBool::new(false);
/// Frame (+1) of the last step of either Options.
static LAST: AtomicU64 = AtomicU64::new(0);
/// Options just opened (its object) and had no step yet: the frame drawn then
/// shows it already.
static OPENING: AtomicU32 = AtomicU32::new(0);
/// The elements that are on when the page isn't up.
static SHOWN: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// The page as input.rs last built it, and its box.
static PAGE: Mutex<(Vec<Ui>, Option<[f32; 4]>)> = Mutex::new((Vec::new(), None));
/// The page behind it is up instead: "Controls" (customize.rs).
static CONTROLS_UP: AtomicBool = AtomicBool::new(false);
/// Which picture PAGE has: Recomp settings 1, Controls 2 and more
/// (customize.rs `picture`).
static PICTURE: AtomicU32 = AtomicU32::new(1);

pub fn hooks() -> [u32; 2] {
    [TITLE_OPTIONS, PHONE_OPTIONS]
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if addr != TITLE_OPTIONS && addr != PHONE_OPTIONS {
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
        1 => {
            OPEN.store(false, Relaxed);
            CONTROLS_UP.store(false, Relaxed);
            HIDDEN.store(false, Relaxed);
            IN_PHONE.store(addr == PHONE_OPTIONS, Relaxed);
        }
        2 => {
            // Closed under the page (the game went elsewhere): kept.
            if OPEN.swap(false, Relaxed) {
                settings::write_now();
            }
            // Its rows as the game had them.
            if HIDDEN.load(Relaxed) {
                arrange(h, object);
            }
            LAST.store(0, Relaxed);
        }
        3 if arrange(h, object) => LAST.store(frame + 1, Relaxed),
        _ => {}
    }
}

/// A half word of the game's memory, by its own address.
fn set_half(h: &Host, a: u32, v: i32) {
    if h.rd16(a) as i16 as i32 != v {
        let (w, shift) = (a & !3, (a & 2) * 8);
        h.wr32(w, h.rd32(w) & !(0xffff << shift) | (v as u32 & 0xffff) << shift);
    }
}

fn children(h: &Host, e: u32) -> Vec<u32> {
    let (list, n) = (h.rd32(e + 0x60), h.rd32(e + 0x64));
    if list == 0 || n > 16 { Vec::new() } else { (0..n).map(|i| h.rd32(list + i * 4)).collect() }
}

fn drawn(h: &Host, e: u32) -> bool {
    h.rd32(e + 0xc) & DRAWN == DRAWN
}

fn turn(h: &Host, e: u32, on: bool) {
    let flags = h.rd32(e + 0xc);
    let want = if on { flags | DRAWN } else { flags & !DRAWN };
    if want != flags {
        h.wr32(e + 0xc, want);
    }
}

/// Options' own rows as the port wants them now. False: they aren't there yet.
fn arrange(h: &Host, object: u32) -> bool {
    let (elements, count) = (h.rd32(object + 12), h.rd32(object + 16));
    if elements < 0x4000_0000 || count != ROWS {
        return false;
    }
    let rows: Vec<u32> = (0..ROWS).map(|i| h.rd32(elements + i * 4)).collect();
    if rows.iter().any(|&r| r < 0x4000_0000) {
        return false;
    }
    let phone = IN_PHONE.load(Relaxed);
    let mut shown = SHOWN.lock().unwrap();
    if !HIDDEN.load(Relaxed) {
        // (The title's heading is beside the rows, in their parent.)
        let all = if phone { rows } else {
            children(h, rows[GET_MORE as usize]).into_iter().for_each(|e| turn(h, e, false));
            children(h, h.rd32(rows[0] + 0x3c))
        };
        *shown = all.into_iter().filter(|&e| drawn(h, e)).collect();
        if phone {
            for (i, &row) in shown.iter().enumerate() {
                let place = if i == 0 { 0 } else { i as i32 + 1 };
                set_half(h, row + 0x26, PHONE_FIRST + place * PHONE_ROW);
                set_half(h, row + 0x3a, PHONE_ROW);
                for part in children(h, row) {
                    if h.rd16(part + 0x26) as i32 == PHONE_WAS / 2 {
                        set_half(h, part + 0x26, PHONE_ROW / 2);
                    }
                    if h.rd16(part + 0x3a) as i32 == PHONE_WAS {
                        set_half(h, part + 0x3a, PHONE_ROW);
                    }
                }
            }
        }
    }
    let open = OPEN.load(Relaxed);
    if HIDDEN.swap(open, Relaxed) != open {
        shown.iter().for_each(|&e| turn(h, e, !open));
    }
    true
}

pub fn open() {
    OPEN.store(true, Relaxed);
}

pub fn close() {
    OPEN.store(false, Relaxed);
    CONTROLS_UP.store(false, Relaxed);
}

/// To "Controls", or back from it.
pub fn set_controls(up: bool) {
    CONTROLS_UP.store(up, Relaxed);
}

/// The page where buttons are chosen is up.
pub fn choosing() -> bool {
    is_open() && CONTROLS_UP.load(Relaxed)
}

/// Which picture is in the frame being presented, for the fades: 0 is the
/// game's Options.
pub fn picture(frame: u64) -> Option<u32> {
    drawn_in(frame).map(|page| if page { PICTURE.load(Relaxed) } else { 0 })
}

/// The page is up (asked for, over Options).
pub fn is_open() -> bool {
    OPEN.load(Relaxed)
}

/// It is the phone's Options.
pub fn in_phone() -> bool {
    IN_PHONE.load(Relaxed)
}

/// Options or the page is in the frame being presented; whether the page.
pub fn drawn_in(frame: u64) -> Option<bool> {
    (LAST.load(Relaxed) > frame).then(|| HIDDEN.load(Relaxed))
}

/// The entry or the page for the frame being presented.
pub fn frame(frame: u64) -> Vec<Ui> {
    match drawn_in(frame) {
        None => Vec::new(),
        Some(true) => PAGE.lock().unwrap().0.clone(),
        Some(false) => {
            let mut ui = Vec::new();
            if in_phone() {
                phone_band(&mut ui, PHONE_ENTRY[1]);
                game(&mut ui, say(NAME), 52.5, PHONE_ENTRY[1] + PHONE_ENTRY[3] / 2.0, TEAL, 1.0);
            } else {
                let [_, y, _, h] = TITLE_ENTRY;
                sides(&mut ui, y, h, 190.0, [0.0, 0.0, 0.0, 0.95]);
                sides(&mut ui, y + h - 0.7, 0.9, 190.0, [1.0, 1.0, 1.0, 0.83]);
                centred(&mut ui, say(NAME), 240.0, y + h / 2.0, GAME_WHITE, 1.0);
            }
            ui
        }
    }
}

/// The page's box, for the frame being presented.
pub fn focus() -> Option<[f32; 4]> {
    PAGE.lock().unwrap().1
}

/// Builds the page: `sel` the row with the box.
pub fn build(view: &View, sel: Option<usize>, pad: bool, phone: bool) {
    *PAGE.lock().unwrap() = (page(view, sel, pad, if phone { &PHONE } else { &TITLE }), sel.map(|r| box_rect(r, phone)));
    PICTURE.store(1, Relaxed);
}

/// The same with "Controls" (customize.rs).
pub fn build_controls(page: &crate::customize::Page, now: f64) {
    *PAGE.lock().unwrap() = (page.ui(now), Some(page.rect()));
    PICTURE.store(2 + page.picture() as u32, Relaxed);
}

// ------------------------------------------------------------- the values

/// The rows: KEYS in their order, then "Controls" and "Reset to defaults",
/// beside each other on the last line.
pub const VOLUME: usize = 4;
pub const CONTROLS: usize = KEYS.len();
pub const RESET: usize = KEYS.len() + 1;
/// One step of the volume.
const VOLUME_STEP: i32 = 5;

/// The settings as the page shows them.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// (Full screen: the window now, whatever it started as.)
    pub values: [i32; KEYS.len()],
    pub given: [Option<(i32, From)>; KEYS.len()],
    pub waits: [bool; KEYS.len()],
    /// Steam's Gaming Mode: always full screen.
    pub gaming: bool,
    /// What Auto gives on this screen.
    pub auto: i32,
    /// The last change couldn't be written.
    pub failed: bool,
}

impl View {
    pub fn now(full: bool, gaming: bool, auto: i32) -> View {
        let mut values = KEYS.map(settings::value);
        values[0] = (full || gaming) as i32;
        View { values, given: KEYS.map(settings::given), waits: KEYS.map(settings::waits), gaming, auto, failed: settings::failed() }
    }

    /// The row can be changed (the box goes there).
    pub fn enabled(&self, row: usize) -> bool {
        match row {
            0 => !self.gaming,
            CONTROLS => true,
            RESET => (0..CONTROLS).any(|r| self.resets(r) && self.values[r] != KEYS[r].default()),
            r => r < CONTROLS && self.given[r].is_none(),
        }
    }

    /// "Reset to defaults" is for this row too: no start option sets it.
    pub fn resets(&self, row: usize) -> bool {
        self.enabled(row) && self.given[row].is_none()
    }

    /// The first row that can be changed.
    pub fn first(&self) -> Option<usize> {
        (0..=RESET).find(|&r| self.enabled(r))
    }

    pub fn several(&self) -> bool {
        (0..=RESET).filter(|&r| self.enabled(r)).count() > 1
    }

    /// The next one above (-1) or below (1); from either of the last line's up
    /// to the row over it, and down to "Controls".
    pub fn next(&self, row: usize, dy: i32) -> Option<usize> {
        if row >= CONTROLS {
            return (0..CONTROLS).rev().find(|&r| dy < 0 && self.enabled(r));
        }
        if dy < 0 { (0..row).rev().find(|&r| self.enabled(r)) } else { (row + 1..=RESET).find(|&r| self.enabled(r)) }
    }

    /// The other one of the last line's two, to the left (-1) or right (1).
    pub fn beside(&self, row: usize, dx: i32) -> Option<usize> {
        match row {
            CONTROLS if dx > 0 => Some(RESET),
            RESET if dx < 0 => Some(CONTROLS),
            _ => None,
        }
        .filter(|&r| self.enabled(r))
    }

    /// The row's value `n` steps to the right (left: negative), up to its
    /// ends. The switch: On on the left, Off on the right.
    pub fn stepped(&self, row: usize, n: i32) -> i32 {
        let v = self.values[row];
        if row == VOLUME {
            // (From 63: 65 or 60.)
            let at = if n > 0 { v.div_euclid(VOLUME_STEP) } else { (v + VOLUME_STEP - 1).div_euclid(VOLUME_STEP) };
            return ((at + n) * VOLUME_STEP).clamp(0, 100);
        }
        let all = KEYS[row].values();
        let at = all.iter().position(|&x| x == v).unwrap_or(0) as i32;
        all[(at + n).clamp(0, all.len() as i32 - 1) as usize]
    }
}

// ------------------------------------------------------------- the places

/// Where things are, at the title and in the phone (landscape points).
struct Style {
    phone: bool,
    /// The first row's middle, from one to the next, a row's x and width.
    first: f32,
    step: f32,
    row: (f32, f32),
    /// The names' left end, the values' middle.
    name: f32,
    value: f32,
    /// The arrows' touch areas, the switch, the slider's track (100 long),
    /// the right end of its "%", all x.
    arrows: [f32; 2],
    switch: f32,
    track: f32,
    percent: f32,
    /// The line at the bottom: x and middle.
    line: (f32, f32),
    ink: [f32; 3],
}

static TITLE: Style = Style { phone: false, first: 112.0, step: 32.0, row: (54.2, 371.8), name: 62.0, value: 338.0, arrows: [250.0, 398.0], switch: 282.0, track: 250.0, percent: 424.0, line: (62.0, 302.0), ink: GAME_WHITE };
static PHONE: Style = Style { phone: true, first: 84.5, step: 34.0, row: (49.5, 381.0), name: 50.5, value: 344.0, arrows: [256.0, 404.0], switch: 288.0, track: 256.0, percent: 428.0, line: (57.0, 290.0), ink: TEAL };

const ARROW: f32 = 28.0;
const SWITCH: (f32, f32) = (112.0, 24.0);
const TRACK: f32 = 100.0;
const KNOB: f32 = 28.4;
/// Raised for the small text under it.
const UP: f32 = 5.0;
const UNDER: f32 = 10.0;

/// The last line's buttons: "Controls" takes this much of it, with a gap to the
/// other; their height.
const CONTROLS_W: f32 = 140.0;
const BUTTON_GAP: f32 = 4.0;
const BUTTON_H: f32 = 25.0;

impl Style {
    fn middle(&self, row: usize) -> f32 {
        self.first + self.step * row.min(CONTROLS) as f32
    }

    /// One of the last line's two buttons.
    fn button(&self, row: usize) -> [f32; 4] {
        let (x0, x1) = if self.phone { (50.0, 430.0) } else { (54.2, 426.0) };
        let part = x0 + CONTROLS_W;
        let (a, b) = if row == CONTROLS { (x0 + 3.0, part - BUTTON_GAP / 2.0) } else { (part + BUTTON_GAP / 2.0, x1 - 3.0) };
        [a, self.middle(row) - BUTTON_H / 2.0, b - a, BUTTON_H]
    }

    /// Room for a row's name, up to what is right of it.
    fn name_room(&self, row: usize) -> f32 {
        match row {
            0 => self.switch - self.name - 10.0,
            VOLUME => self.track - self.name - 10.0,
            // (The laser's beam is between.)
            _ if KEYS[row] == Key::Laser => self.arrows[0] - self.name - 52.0,
            _ => self.arrows[0] - self.name - 6.0,
        }
    }

    /// The knob's middle at volume `v`.
    fn knob(&self, v: f32) -> f32 {
        self.track + 14.0 + 0.72 * v
    }
}

fn style(phone: bool) -> &'static Style {
    if phone { &PHONE } else { &TITLE }
}

/// Where the box goes around a row.
pub fn box_rect(row: usize, phone: bool) -> [f32; 4] {
    if row >= CONTROLS {
        return style(phone).button(row);
    }
    let cy = style(phone).middle(row);
    if phone { [50.0, cy - 16.0, 380.0, 32.0] } else { [54.2, cy - 16.5, 371.8, 33.0] }
}

/// What a press on a row is for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part {
    /// An arrow: -1 left, 1 right.
    Arrow(i32),
    /// A side of the switch: its value.
    Side(i32),
    Track,
    /// One of the last line's buttons.
    Button,
}

/// The row at a point of the screen, whether it can be changed or not.
pub fn row_at(p: (f32, f32), phone: bool) -> Option<usize> {
    let s = style(phone);
    let i = ((p.1 - s.first) / s.step + 0.5).floor();
    let row = ((s.row.0..s.row.0 + s.row.1).contains(&p.0) && (0.0..=CONTROLS as f32).contains(&i)).then_some(i as usize)?;
    Some(if row == CONTROLS && p.0 >= s.button(RESET)[0] - BUTTON_GAP / 2.0 { RESET } else { row })
}

/// What is there to press at a point of row `row`.
pub fn part_at(row: usize, (x, _): (f32, f32), phone: bool) -> Option<Part> {
    let s = style(phone);
    let on = |x0: f32, w: f32| (x0..x0 + w).contains(&x);
    match row {
        CONTROLS | RESET => Some(Part::Button),
        VOLUME => on(s.track - 4.0, TRACK + 8.0).then_some(Part::Track),
        0 => on(s.switch, SWITCH.0).then(|| Part::Side((x < s.switch + SWITCH.0 / 2.0) as i32)),
        _ if on(s.arrows[0], ARROW) => Some(Part::Arrow(-1)),
        _ if on(s.arrows[1], ARROW) => Some(Part::Arrow(1)),
        _ => None,
    }
}

/// The volume with the knob's middle at `x`.
pub fn volume_at(x: f32, phone: bool) -> i32 {
    ((x - style(phone).knob(0.0)) / 0.72).round().clamp(0.0, 100.0) as i32
}

// -------------------------------------------------------------- the words
// (In English here: `say` gives the language's as they are drawn.)

fn name(row: usize) -> &'static str {
    match KEYS.get(row) {
        Some(Key::FullScreen) => "Full screen",
        Some(Key::Graphics) => "Graphics",
        Some(Key::Sharpness) => "Sharpness",
        Some(Key::Laser) => "Laser color",
        Some(Key::Volume) => "Overall volume",
        None if row == CONTROLS => "Controls",
        None => "Reset to defaults",
    }
}

/// A value as its row shows it.
fn text(row: usize, v: i32, auto: i32) -> String {
    match KEYS[row] {
        Key::FullScreen => if v != 0 { Word::On } else { Word::Off }.text().into(),
        Key::Graphics => say(if v == 1 { "Original" } else { "Upscaled" }).into(),
        Key::Sharpness if v == 0 => format!("Auto ({auto}x)"),
        Key::Sharpness => format!("{v}x"),
        Key::Laser => {
            let name = crate::laser::COLOURS[v as usize].0;
            say(&(name[..1].to_uppercase() + &name[1..])).into()
        }
        Key::Volume => format!("{v} %"),
    }
}

/// The text under a row's name: where its value comes from.
fn source(view: &View, row: usize) -> Option<String> {
    if row == 0 && view.gaming {
        return Some(say("Always on in Gaming Mode").into());
    }
    let (v, from) = view.given[row]?;
    let what = match (row, v) {
        (0, 0) => "Starts in a window: set",
        (0, _) => "Starts in full screen: set",
        _ => "Set",
    };
    Some(format!("{} {}", say(what), say(from.text())))
}

/// The line at the bottom, for the row with the box.
fn line(view: &View, sel: Option<usize>, pad: bool) -> &'static str {
    if view.failed {
        return "Couldn't save. These settings last until you close the game.";
    }
    match sel {
        Some(0) if pad => "Fill the screen, or play in a window.",
        Some(0) if cfg!(target_os = "macos") => "Option+Return or the green button switch too.",
        Some(0) => "Alt+Enter switches too.",
        Some(1) => "Upscaled: sharper menus, text and HUD made on your PC. Original: as on the iPhone.",
        Some(2) => "Auto fits your screen. Lower it if the game is slow.",
        Some(3) => "The beam and the dot when you aim.",
        Some(VOLUME) => "Music, effects and the movie together.",
        Some(CONTROLS) => "Choose your own buttons and keys.",
        Some(RESET) => "Puts every setting on this page back.",
        _ => "",
    }
}

/// The same in the language: Reset says that it leaves the buttons alone.
fn full_line(view: &View, sel: Option<usize>, pad: bool) -> String {
    let t = say(line(view, sel, pad));
    if sel == Some(RESET) && !view.failed { format!("{t} {}", say("Buttons are reset on the Controls page.")) } else { t.into() }
}

// ------------------------------------------------------------ the drawing

pub const GAME_WHITE: [f32; 3] = [0.81, 0.81, 0.81];
pub const TEAL: [f32; 3] = [0.455, 0.69, 0.69];
pub const YELLOW: [f32; 3] = [0.81, 0.81, 0.255];
/// The opacity of what can't be chosen: an arrow at the last value, the
/// switch's other side, Reset with nothing to reset; a row set from outside.
const ARROW_OFF: f32 = 0.28;
const SIDE_OFF: f32 = 0.35;
const RESET_OFF: f32 = 0.35;
const NAME_OFF: f32 = 0.45;
const VALUE_OFF: f32 = 0.55;

fn game(ui: &mut Vec<Ui>, text: &str, x: f32, cy: f32, c: [f32; 3], a: f32) {
    ui.push(gamefont::line((x, cy), text, 1.0, rgba(c, a)));
}

pub fn centred(ui: &mut Vec<Ui>, text: &str, cx: f32, cy: f32, c: [f32; 3], a: f32) {
    game(ui, text, cx - gamefont::width(text) / 2.0, cy, c, a);
}

/// The game's band or line: strongest in the middle, gone `reach` to each side.
pub fn sides(ui: &mut Vec<Ui>, y: f32, h: f32, reach: f32, c: [f32; 4]) {
    let none = [c[0], c[1], c[2], 0.0];
    ui.push(Ui::Across([240.0 - reach, y, reach, h], none, c));
    ui.push(Ui::Across([240.0, y, reach, h], c, none));
}

/// The line under a row, bell-shaped as the game's.
pub fn bell(ui: &mut Vec<Ui>, y: f32, h: f32, a: f32) {
    const REACH: f32 = 180.0;
    let bell = |d: f32| [1.0, 1.0, 1.0, a * (-d * d / (2.0 * 60.0 * 60.0)).exp()];
    let part = REACH / 9.0;
    for i in 0..18 {
        let x = i as f32 * part - REACH;
        ui.push(Ui::Across([240.0 + x, y, part, h], bell(x), bell(x + part)));
    }
}

/// A phone row's frame.
fn phone_band(ui: &mut Vec<Ui>, y: f32) {
    let ([x, _, w, h], c) = (PHONE_ENTRY, rgba(TEAL, 0.62));
    for r in [[x, y, w, 0.5], [x, y + h - 1.0, w, 0.5], [x, y, 0.5, h], [x + w - 0.5, y, 0.5, h]] {
        ui.push(Ui::Rect(r, c));
    }
}

fn arrow(ui: &mut Vec<Ui>, x: f32, cy: f32, way: f32, c: [f32; 4]) {
    let cx = x + ARROW / 2.0;
    ui.push(Ui::Ring((cx, cy), 8.2, 9.5, c, c));
    ui.push(Ui::Poly([(-2.6, -4.4), (-2.6, 4.4), (3.8, 0.0)].iter().map(|&(a, b)| (cx + a * way, cy + b)).collect(), c, c));
}

fn switch(ui: &mut Vec<Ui>, s: &Style, cy: f32, on: bool, a: f32) {
    let ((w, h), x) = (SWITCH, s.switch);
    let (y, half) = (cy - h / 2.0, w / 2.0);
    let edge = rgba(s.ink, 0.62 * a);
    for r in [[x, y, w, 0.7], [x, y + h - 0.7, w, 0.7], [x, y, 0.7, h], [x + w - 0.7, y, 0.7, h], [x + half - 0.3, y + 2.0, 0.6, h - 4.0]] {
        ui.push(Ui::Rect(r, edge));
    }
    let lit = if on { x + 1.1 } else { x + half + 0.7 };
    let fill = if s.phone { rgba(TEAL, 0.28 * a) } else { rgba([1.0; 3], 0.16 * a) };
    ui.push(Ui::Rect([lit, y + 1.1, half - 1.8, h - 2.2], fill));
    centred(ui, Word::On.text(), x + half / 2.0, cy, s.ink, if on { a } else { SIDE_OFF * a });
    centred(ui, Word::Off.text(), x + half * 1.5, cy, s.ink, if on { SIDE_OFF * a } else { a });
}

fn slider(ui: &mut Vec<Ui>, s: &Style, cy: f32, v: i32, a: f32) {
    ui.push(Ui::Rect([s.track, cy - 1.1, TRACK, 2.2], rgba(s.ink, 0.4 * a)));
    ui.push(Ui::Rect([s.track, cy - 0.55, TRACK, 1.1], rgba(s.ink, a)));
    ui.push(Ui::Knob([s.knob(v as f32) - KNOB / 2.0, cy - KNOB / 2.0, KNOB, KNOB], s.phone, a));
    let t = format!("{v} %");
    game(ui, &t, s.percent - gamefont::width(&t), cy, s.ink, a);
}

/// The laser in a colour: the beam, from faint to full, and its dot.
fn beam(ui: &mut Vec<Ui>, x: f32, cy: f32, c: [f32; 3], a: f32) {
    const LEN: f32 = 37.5;
    // (The game's red, a little lighter: a thin line.)
    let c = c.map(|v| v.max(0.16));
    ui.push(Ui::Across([x, cy - 0.85, LEN, 1.7], rgba(c, 0.8 * a), rgba(c, a)));
    let dot = (x + LEN, cy);
    ui.push(Ui::Ring(dot, 0.0, 5.4, rgba(c, 0.85 * a), rgba(c, 0.0)));
    ui.push(Ui::Circle(dot, 2.6, rgba(c, a)));
    ui.push(Ui::Circle(dot, 1.2, rgba([1.0; 3], 0.9 * a)));
}

/// One of the last line's two buttons.
fn button(ui: &mut Vec<Ui>, s: &Style, row: usize, on: bool) {
    let r = s.button(row);
    let [x, y, w, h] = r;
    ui.push(Ui::Rect(r, if s.phone { rgba(INK, 0.5) } else { rgba([0.149, 0.173, 0.176], 0.5) }));
    for e in [[x, y, w, 0.7], [x, y + h - 0.7, w, 0.7], [x, y + 0.7, 0.7, h - 1.4], [x + w - 0.7, y + 0.7, 0.7, h - 1.4]] {
        ui.push(Ui::Rect(e, rgba(s.ink, 0.62)));
    }
    let (text, k) = (say(name(row)), button_size(row, w));
    ui.push(gamefont::line((x + w / 2.0 - gamefont::width(text) * k / 2.0, y + h / 2.0), text, k, rgba(s.ink, if on { 1.0 } else { RESET_OFF })));
}

fn button_size(row: usize, w: f32) -> f32 {
    if gamefont::width(say(name(row))) <= w - 10.0 { 1.0 } else { 0.87 }
}

fn draw_row(ui: &mut Vec<Ui>, view: &View, row: usize, s: &Style) {
    let (cy, on) = (s.middle(row), view.enabled(row));
    if s.phone {
        phone_band(ui, cy - s.step / 2.0);
    } else {
        sides(ui, cy - 16.0, 32.0, 190.0, [0.0, 0.0, 0.0, 0.95]);
        bell(ui, cy + 15.4, 1.1, 0.8);
    }
    if row == CONTROLS {
        return [CONTROLS, RESET].into_iter().for_each(|r| button(ui, s, r, view.enabled(r)));
    }
    let name = say(name(row));
    let sub = source(view, row);
    let name_y = if sub.is_some() { cy - UP } else { cy };
    let (name_a, a) = if on { (1.0, 1.0) } else { (NAME_OFF, VALUE_OFF) };
    let k = gamefont::fit(name, s.name_room(row));
    ui.push(gamefont::line((s.name, name_y), name, k, rgba(s.ink, name_a)));
    if let Some(t) = sub {
        ui.push(Ui::Label((s.name + 1.0, cy + UNDER), t, 10.0, rgba(WHITE, if on { 1.0 } else { 0.7 })));
    }
    let v = view.values[row];
    if KEYS[row] == Key::Laser {
        beam(ui, s.name + gamefont::width(name) * k + 9.0, name_y + 1.0, crate::laser::COLOURS[v as usize].1, name_a);
    }
    match row {
        0 => return switch(ui, s, cy, v != 0, a),
        VOLUME => return slider(ui, s, cy, v, a),
        _ => {}
    }
    let y = if view.waits[row] { cy - UP } else { cy };
    centred(ui, &text(row, v, view.auto), s.value, y, s.ink, a);
    if view.waits[row] {
        let t = say("after a restart");
        ui.push(Ui::Label((s.value - label_width(t, 10.0) / 2.0, cy + UNDER), t.into(), 10.0, rgba(ACCENT_HI, 1.0)));
    }
    if on {
        let all = KEYS[row].values();
        for (x, way, end) in [(s.arrows[0], -1.0, all.first()), (s.arrows[1], 1.0, all.last())] {
            arrow(ui, x, y, way, rgba(s.ink, if end == Some(&v) { ARROW_OFF } else { 1.0 }));
        }
    }
}

fn page(view: &View, sel: Option<usize>, pad: bool, s: &Style) -> Vec<Ui> {
    let mut ui = Vec::new();
    if !s.phone {
        sides(&mut ui, 64.6, 23.7, 190.0, [0.0, 0.0, 0.0, 0.95]);
        centred(&mut ui, say("RECOMP SETTINGS"), 240.0, 76.4, YELLOW, 1.0);
    }
    for row in 0..=CONTROLS {
        draw_row(&mut ui, view, row, s);
    }
    crate::customize::text_line(&mut ui, s.line, &full_line(view, sel, pad));
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View { values: KEYS.map(Key::default), given: Default::default(), waits: [false; KEYS.len()], gaming: false, auto: 4, failed: false }
    }

    #[test]
    fn the_box_skips_what_cant_be_changed() {
        let mut v = view();
        // All at their defaults: Reset has nothing to do.
        assert_eq!((v.first(), v.next(0, -1), v.next(VOLUME, 1)), (Some(0), None, Some(CONTROLS)));
        assert_eq!((v.beside(CONTROLS, 1), v.next(CONTROLS, -1), v.next(CONTROLS, 1)), (None, Some(VOLUME), None));
        v.values[3] = 1;
        assert_eq!((v.next(VOLUME, 1), v.beside(CONTROLS, 1), v.beside(RESET, -1), v.beside(RESET, 1)), (Some(CONTROLS), Some(RESET), Some(CONTROLS), None));
        assert_eq!((v.next(RESET, -1), v.next(RESET, 1)), (Some(VOLUME), None));
        // Set from outside: skipped, and Reset isn't for it.
        v.given[3] = Some((1, From::Start));
        assert_eq!((v.next(2, 1), v.enabled(RESET)), (Some(VOLUME), false));
        // Full screen set from outside: still a row; not in Gaming Mode.
        v.given[0] = Some((1, From::Launcher));
        assert_eq!(v.first(), Some(0));
        v.gaming = true;
        assert_eq!(v.first(), Some(1));
        v.given = [Some((1, From::Start)); KEYS.len()];
        assert!(v.first() == Some(CONTROLS) && !v.several() && v.next(CONTROLS, -1).is_none());
    }

    #[test]
    fn values_step_to_their_ends() {
        let mut v = view();
        assert_eq!((v.stepped(0, -1), v.stepped(0, 1)), (1, 0));
        assert_eq!((v.stepped(2, -1), v.stepped(2, 1)), (0, 1));
        v.values[2] = 8;
        assert_eq!(v.stepped(2, 1), 8);
        v.values[VOLUME] = 63;
        assert_eq!((v.stepped(VOLUME, 1), v.stepped(VOLUME, -1), v.stepped(VOLUME, 20)), (65, 60, 100));
    }

    #[test]
    fn presses_find_their_part() {
        for phone in [false, true] {
            let s = style(phone);
            let at = |row: usize, x: f32| {
                let p = (x, s.middle(row));
                row_at(p, phone).and_then(|r| part_at(r, p, phone))
            };
            for r in 0..=RESET {
                let [x, y, w, h] = box_rect(r, phone);
                assert_eq!(row_at((x + w / 2.0, y + h / 2.0), phone), Some(r));
            }
            assert_eq!((at(1, s.arrows[0] + 14.0), at(2, s.arrows[1] + 14.0)), (Some(Part::Arrow(-1)), Some(Part::Arrow(1))));
            assert_eq!((at(0, s.switch + 20.0), at(0, s.switch + 90.0)), (Some(Part::Side(1)), Some(Part::Side(0))));
            assert_eq!((at(1, 80.0), at(RESET, 80.0), at(VOLUME, s.track + 50.0)), (None, Some(Part::Button), Some(Part::Track)));
            assert!(row_at((20.0, s.middle(2)), phone).is_none() && row_at((240.0, 40.0), phone).is_none() && row_at((240.0, 310.0), phone).is_none());
            for v in 0..=100 {
                assert_eq!(volume_at(s.knob(v as f32), phone), v);
            }
        }
    }

    /// Everything stays in its place in every language: the values between the
    /// arrows, the texts on their row or line.
    #[test]
    fn the_words_fit() {
        for l in 0..5 {
            crate::labels::set_lang(l);
            for s in [&TITLE, &PHONE] {
                for (row, key) in KEYS.iter().enumerate().filter(|k| k.0 != VOLUME && k.0 != 0) {
                    for v in key.values() {
                        let w = gamefont::width(&text(row, v, 8));
                        assert!(w <= s.arrows[1] - s.arrows[0] - ARROW, "{} {w}", text(row, v, 8));
                    }
                }
                for row in 0..CONTROLS {
                    let name = say(name(row));
                    let (w, room) = (gamefont::width(name), s.name_room(row));
                    let k = gamefont::fit(name, room);
                    // Only the Spanish volume at the title is smaller.
                    assert_eq!(k == 1.0, s.phone || name != "Volumen general", "{name}");
                    assert!(w * k <= room, "{name}");
                }
                for w in [Word::On, Word::Off] {
                    assert!(gamefont::width(w.text()) <= SWITCH.0 / 2.0 - 4.0, "{}", w.text());
                }
                for row in [CONTROLS, RESET] {
                    let w = s.button(row)[2];
                    assert!(gamefont::width(say(name(row))) * button_size(row, w) <= w - 10.0, "{}", say(name(row)));
                }
                assert!(s.percent - gamefont::width("100 %") > s.knob(100.0) + KNOB / 2.0 - 1.0);
                let mut v = view();
                for failed in [false, true] {
                    v.failed = failed;
                    for pad in [false, true] {
                        for sel in 0..=RESET {
                            let t = line(&v, Some(sel), pad);
                            assert!(l == 0 || t != say(t), "{t}");
                            assert!(crate::customize::text_lines(&full_line(&v, Some(sel), pad)) <= if sel == RESET { 2 } else { 1 }, "{}", say(t));
                        }
                    }
                }
                assert!(line(&v, Some(1), false).starts_with("Couldn't save"));
                // The small text under a name; under a value.
                for from in [From::Launcher, From::OptionsTxt, From::Start] {
                    for (row, value) in [(0, 0), (0, 1), (2, 3)] {
                        v.given = Default::default();
                        v.given[row] = Some((value, from));
                        let t = source(&v, row).unwrap();
                        let room = if row == 0 { s.switch - s.name - 4.0 } else { s.value - s.name - 60.0 };
                        assert!(label_width(&t, 10.0) <= room, "{t}");
                    }
                }
                assert!(label_width(say("after a restart"), 10.0) <= 100.0);
            }
            assert!(gamefont::width(say("RECOMP SETTINGS")) <= 300.0 && gamefont::width(say(NAME)) <= 216.0);
        }
        // Every letter is in the menu font.
        for l in 0..5 {
            crate::labels::set_lang(l);
            let rows = (0..=RESET).map(name).chain(["RECOMP SETTINGS", NAME, "Original", "Upscaled", "Red", "Blue", "Green", "Yellow", "Mouse Speed", "Achievements", "ACHIEVEMENTS"]);
            for t in rows.map(say).chain([Word::On.text(), Word::Off.text()]) {
                assert!(t.chars().all(|c| c == ' ' || gamefont::width(&c.to_string()) > 0.0), "{t}");
            }
        }
    }

    #[test]
    fn a_row_says_who_set_it() {
        let mut v = view();
        assert!(source(&v, 0).is_none());
        v.given[0] = Some((0, From::Launcher));
        v.given[2] = Some((3, From::OptionsTxt));
        assert_eq!(source(&v, 0).as_deref(), Some("Starts in a window: set in RecompLauncher"));
        assert_eq!(source(&v, 2).as_deref(), Some("Set in options.txt"));
        v.gaming = true;
        assert_eq!(source(&v, 0).as_deref(), Some("Always on in Gaming Mode"));
    }
}
