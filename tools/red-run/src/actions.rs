//! The actions rail: what the keys or the controller do on this screen, as a
//! vertical rail in the left gutter (RE:D's 3:2 screens keep x 0-48 free
//! between their corner icons on every menu, the radio and the phone), prompt
//! over label, top-down in the order Move, Page, Select, Back / Quit (story,
//! cutscene, radio: Next, Skip). For the control scheme in use (the device
//! that sent the last input) and the controller kind in use (Xbox, PS5,
//! Switch, Steam Deck: `device`). Drawn in the port's palette (palette.rs).
//!
//! Approved mock: build/review-2026-12-12/mocks page 1 (round 2, 2026-12-12):
//! x 4, width max(42, widest prompt + 6, widest label + 8), height 5 + 35 n,
//! bottom 316 (the radio, which keeps its skip icon bottom left: 266).
//!
//! The prompts (keycaps, discs, pills, arrow keys, D-pad) are also used by
//! gameplay's prompt under the help icon (input.rs).

use crate::bindings::{Action, Bind, Group};
use crate::gfx::{label_width, Ui};
use crate::glyphs::{self, Cap, Glyph};
use crate::labels::{self, Word};
use crate::palette::{rgba, ACCENT, ACCENT_HI, DEEP, DIM, FACE, INK, WHITE};
use crate::window::{Button, Scancode as K};
use std::sync::atomic::{AtomicU8, Ordering};

/// Which device the prompts are drawn for.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Scheme {
    #[default]
    Keyboard,
    Controller,
}

/// The kind of controller in use: its glyphs and controls picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Device {
    #[default]
    Xbox,
    /// PlayStation (DualSense, DualShock): shapes, Create / Options, L1 R1 L2 R2.
    Ps5,
    /// Nintendo Switch (2) Pro: letters (SDL reports the printed letter),
    /// Minus / Plus, L R ZL ZR. The phone is the printed X (top).
    Switch,
    /// Steam Deck: Xbox letters, L1 R1 L2 R2, View / Menu.
    Deck,
}

static DEVICE: AtomicU8 = AtomicU8::new(0);

impl Device {
    /// The device a controller is, from its SDL name and USB ids.
    pub fn of(name: &str, vendor: Option<u16>, product: Option<u16>) -> Device {
        Device::of_on(name, vendor, product, on_deck())
    }

    /// The same, knowing whether this machine is a Steam Deck: there the
    /// Deck's own controls are Valve's controller (28de:1205) or Steam's
    /// virtual pad (vendor 28de too, an Xbox 360 pad to SDL).
    fn of_on(name: &str, vendor: Option<u16>, product: Option<u16>, on_deck: bool) -> Device {
        let n = name.to_ascii_lowercase();
        match (vendor, product) {
            (Some(0x054C), _) => Device::Ps5,
            (Some(0x057E), _) => Device::Switch,
            (Some(0x28DE), p) if p == Some(0x1205) || on_deck => Device::Deck,
            _ if n.contains("steam deck") => Device::Deck,
            _ if n.contains("dualsense") || n.contains("ps5") || n.contains("ps4") || n.contains("playstation") => Device::Ps5,
            _ if n.contains("nintendo") || n.contains("switch") => Device::Switch,
            _ => Device::Xbox,
        }
    }

    /// Its name for an Xbox bumper or trigger.
    pub fn pill(self, xbox: &'static str) -> &'static str {
        match (self, xbox) {
            (Device::Ps5 | Device::Deck, "LB") => "L1",
            (Device::Ps5 | Device::Deck, "RB") => "R1",
            (Device::Ps5 | Device::Deck, "LT") => "L2",
            (Device::Ps5 | Device::Deck, "RT") => "R2",
            (Device::Switch, "LB") => "L",
            (Device::Switch, "RB") => "R",
            (Device::Switch, "LT") => "ZL",
            (Device::Switch, "RT") => "ZR",
            _ => xbox,
        }
    }
}

/// Steam's Gaming Mode: its own compositor has the screen, and every game
/// fills it. RED_GAMING_MODE=1 says so (tests).
pub fn gaming_mode() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let is = |name: &str, want: &str| std::env::var(name).is_ok_and(|v| v.split(':').any(|p| p.eq_ignore_ascii_case(want)));
        is("RED_GAMING_MODE", "1") || cfg!(target_os = "linux") && is("XDG_CURRENT_DESKTOP", "gamescope")
    })
}

/// This machine is a Steam Deck: Steam says so (its Gaming Mode sets
/// SteamDeck=1), or its board is the Deck's (LCD: Jupiter, OLED: Galileo).
pub fn on_deck() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(target_os = "linux")
            && (std::env::var("SteamDeck").is_ok_and(|v| v == "1")
                || std::fs::read_to_string("/sys/devices/virtual/dmi/id/product_name")
                    .is_ok_and(|n| matches!(n.trim(), "Jupiter" | "Galileo")))
    })
}

/// RED_DEVICE=xbox / ps5 / switch / deck: the controller that is shown,
/// whatever is connected (test runs without that controller).
pub fn forced_device() -> Option<Device> {
    static FORCED: std::sync::OnceLock<Option<Device>> = std::sync::OnceLock::new();
    *FORCED.get_or_init(|| match std::env::var("RED_DEVICE").ok()?.to_ascii_lowercase().as_str() {
        "xbox" => Some(Device::Xbox),
        "ps5" => Some(Device::Ps5),
        "switch" => Some(Device::Switch),
        "deck" => Some(Device::Deck),
        _ => None,
    })
}

/// The controller in use.
pub fn device() -> Device {
    if let Some(d) = forced_device() {
        return d;
    }
    match DEVICE.load(Ordering::Relaxed) {
        1 => Device::Ps5,
        2 => Device::Switch,
        3 => Device::Deck,
        _ => Device::Xbox,
    }
}

/// The buttons only some controllers have, of the one that sent the last input
/// (a bit each, `extra`).
#[cfg(not(test))]
static EXTRAS: AtomicU8 = AtomicU8::new(0);
// (Each test has its own.)
#[cfg(test)]
thread_local!(static EXTRAS: AtomicU8 = const { AtomicU8::new(0) });

/// `EXTRAS`' bit for a button. None: every controller has it.
fn extra(b: Button) -> Option<u8> {
    Some(match b {
        Button::Paddle1 => 1,
        Button::Paddle2 => 2,
        Button::Paddle3 => 4,
        Button::Paddle4 => 8,
        Button::Touchpad => 16,
        _ => return None,
    })
}

/// The extra buttons a controller has.
pub fn extras(has: impl Fn(Button) -> bool) -> u8 {
    [Button::Paddle1, Button::Paddle2, Button::Paddle3, Button::Paddle4, Button::Touchpad].into_iter().filter(|&b| has(b)).filter_map(extra).sum()
}

fn extras_now() -> u8 {
    #[cfg(not(test))]
    return EXTRAS.load(Ordering::Relaxed);
    #[cfg(test)]
    EXTRAS.with(|e| e.load(Ordering::Relaxed))
}

pub fn set_extras(bits: u8) {
    #[cfg(not(test))]
    EXTRAS.store(bits, Ordering::Relaxed);
    #[cfg(test)]
    EXTRAS.with(|e| e.store(bits, Ordering::Relaxed));
}

/// The controller in use can press `b`, and it counts in this group: not a
/// paddle on a controller without them, nor R3 in menus behind Steam's pad (the
/// trackpad's click). Keys and the mouse: always.
pub fn reaches(b: Bind, group: Group) -> bool {
    let Bind::Button(b) = b else { return true };
    let bits = match forced_device() {
        Some(Device::Deck) => 15,
        Some(Device::Ps5) => 16,
        Some(_) => 0,
        None => extras_now(),
    };
    extra(b).is_none_or(|x| bits & x != 0) && !(b == Button::RightStick && group == Group::Menus && crate::trackpad::by_mouse())
}

/// A controller of this kind sent input.
pub fn set_device(d: Device) {
    let old = DEVICE.swap(d as u8, Ordering::Relaxed);
    if old != d as u8 {
        println!("controller: {d:?}");
    }
}

/// The key shown for "yes, this one" (the user, 2026-12-18): E, except where
/// Q and E turn pages, where it is Enter. What is shown is what works:
/// input.rs takes its keys from this too (Enter and Space always do it, E only
/// where it is shown).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Confirm {
    E,
    Enter,
}

/// Enter, by the name on the keyboard: a Mac's says "return".
fn enter() -> &'static [&'static str] {
    if glyphs::mac_keys() { &["return"] } else { &["Enter"] }
}

impl Confirm {
    pub fn key(self) -> &'static str {
        match self {
            Confirm::E => "E",
            Confirm::Enter => enter()[0],
        }
    }
}

/// One entry of the rail.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    /// Arrow keys / D-pad; the arms that move the box lit ("ud", "lr", "udlr").
    Move(&'static str),
    /// Up / down where there is no box: the achievements page.
    Scroll,
    /// Left / right on a slider.
    Adjust,
    /// The phone's pages: the player's keys, Q E or LB RB by default.
    Page,
    Select(Confirm),
    /// The log (Q and E turn the phone's pages): opens the note.
    Read,
    Back,
    /// A note: back to the log.
    Close,
    /// Instead of Back on the title menu: the "Quit game?" dialog.
    Quit,
    Skip,
    /// The unlock notices.
    Continue,
    /// The keypad's digits (keyboard only).
    Type,
    /// The Controls page, whose keys never change: another button for the
    /// place, none, the usual one; its tabs.
    Set,
    Clear,
    Default,
    Tabs,
    /// While it waits for a button (true: a controller's): what gives up.
    Cancel(bool),
}

impl Act {
    fn word(self) -> Word {
        match self {
            Act::Move(_) => Word::Move,
            Act::Scroll => Word::Scroll,
            Act::Adjust => Word::Adjust,
            Act::Page | Act::Tabs => Word::Page,
            Act::Select(_) => Word::Select,
            Act::Read => Word::Read,
            Act::Back | Act::Cancel(_) => Word::Back,
            Act::Close => Word::Close,
            Act::Quit => Word::Quit,
            Act::Skip => Word::Skip,
            Act::Continue => Word::Continue,
            Act::Type => Word::Type,
            Act::Set => Word::Set,
            Act::Clear => Word::Clear,
            Act::Default => Word::Default,
        }
    }

    fn label(self) -> &'static str {
        self.word().text()
    }

    fn prompt(self, scheme: Scheme) -> Prompt {
        match (scheme, self) {
            (_, Act::Page) => Prompt::Pages([Action::PrevPage, Action::NextPage].into_iter().filter_map(|a| glyphs::action(scheme, a)).collect()),
            (_, Act::Cancel(pad)) => Prompt::Pages([Glyph::key("Esc")].into_iter().chain(pad.then_some(Glyph::Menu)).collect()),
            (Scheme::Keyboard, Act::Tabs) => Prompt::Pages([K::Q, K::E].map(glyphs::key).into()),
            (Scheme::Controller, Act::Tabs) => Prompt::Pages([Button::LeftShoulder, Button::RightShoulder].map(|b| glyphs::of(Bind::Button(b))).into()),
            (Scheme::Keyboard, Act::Set) => Prompt::Keys(enter()),
            // (A Mac's "delete" is where others have Backspace.)
            (Scheme::Keyboard, Act::Clear) => Prompt::Pages(vec![glyphs::key(if glyphs::mac_keys() { K::Backspace } else { K::Delete })]),
            (Scheme::Keyboard, Act::Default) => Prompt::Pages(vec![glyphs::key(K::R)]),
            (Scheme::Controller, Act::Set) => Prompt::Pad(Pad::Face("A")),
            // (By their places, as in play.)
            (Scheme::Controller, Act::Clear) => Prompt::Pages(vec![glyphs::of(Bind::Button(Button::X))]),
            (Scheme::Controller, Act::Default) => Prompt::Pages(vec![glyphs::of(Bind::Button(Button::Y))]),
            (Scheme::Keyboard, Act::Move(lit)) => Prompt::Arrows(lit),
            (Scheme::Keyboard, Act::Scroll) => Prompt::Arrows("ud"),
            (Scheme::Keyboard, Act::Adjust) => Prompt::Arrows("lr"),
            (Scheme::Keyboard, Act::Type) => Prompt::Keys(&["0-9"]),
            (Scheme::Keyboard, Act::Select(Confirm::Enter) | Act::Read) => Prompt::Keys(enter()),
            (Scheme::Keyboard, Act::Select(Confirm::E) | Act::Continue) => Prompt::Keys(&["E"]),
            (Scheme::Keyboard, Act::Back | Act::Close | Act::Quit | Act::Skip) => Prompt::Keys(&["Esc"]),
            (Scheme::Controller, Act::Move(lit)) => Prompt::Pad(Pad::DPad(lit)),
            (Scheme::Controller, Act::Scroll) => Prompt::Pad(Pad::DPad("ud")),
            (Scheme::Controller, Act::Adjust) => Prompt::Pad(Pad::DPad("lr")),
            (Scheme::Controller, Act::Select(_) | Act::Read | Act::Continue | Act::Type) => Prompt::Pad(Pad::Face("A")),
            (Scheme::Controller, Act::Back | Act::Close | Act::Quit | Act::Skip) => Prompt::Pad(Pad::Face("B")),
        }
    }
}

/// A controller button.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pad {
    /// A face button by its SDL name, which is the printed letter on Xbox,
    /// Steam Deck and Switch pads (SDL's button labels; a Switch's A is
    /// east); PS5 pads draw the shape in that slot (A = cross).
    Face(&'static str),
    /// View (Create, Minus).
    View,
    /// Menu (Options, Plus): no screen names it yet.
    #[allow(dead_code)]
    Menu,
    /// One bumper or trigger by its Xbox name (the prompts take the player's own
    /// from glyphs.rs).
    #[allow(dead_code)]
    Pill(&'static str),
    /// The D-pad with these arms lit.
    DPad(&'static str),
}

/// What a rail entry shows.
#[derive(Clone)]
enum Prompt {
    Keys(&'static [&'static str]),
    Arrows(&'static str),
    Pad(Pad),
    /// The player's buttons for the pages.
    Pages(Vec<Glyph>),
}

/// Prompt height (points), pill size, arrow mini-key size.
pub const PROMPT: f32 = 16.0;
const PILL: (f32, f32) = (17.0, 14.0);
const MINI: f32 = 8.2;
/// The rail: x, minimum width, inner margin, entry height and gap, label size.
const RAIL_X: f32 = 4.0;
const RAIL_W: f32 = 42.0;
const RAIL_PAD: f32 = 5.0;
const ENTRY: f32 = 30.0;
const ENTRY_GAP: f32 = 5.0;
const TEXT: f32 = 16.0;
/// How wide a word makes the rail at most in the other languages: beside a
/// list; alone on its screen (the Credits, the notices after them).
const RAIL_MAX: f32 = 44.0;
const RAIL_MAX_ALONE: f32 = 64.0;
/// The rail's bottom on most screens (4 from the bottom).
pub const BOTTOM: f32 = 316.0;

/// A key's text size on a keycap `h` high: one letter 12, longer 11 (at 16).
pub fn key_text(k: &str, h: f32) -> f32 {
    (if k.chars().count() == 1 { 12.0 } else { 11.0 }) * h / PROMPT
}

pub fn key_w(k: &str, h: f32) -> f32 {
    (label_width(k, key_text(k, h)) + 6.0 * h / PROMPT).max(h)
}

/// The two page keys: beside each other, or one above the other when they are
/// long (one more line of the rail).
const PAGES_MAX: f32 = 40.0;
const STACKED: f32 = 17.0;

fn pages_gap(g: &[Glyph]) -> f32 {
    if g.iter().any(|g| matches!(g, Glyph::Key(_))) { 3.0 } else { 2.0 }
}

fn pages_cap() -> Cap {
    Cap { max: PAGES_MAX, ..Cap::high(PROMPT) }
}

fn pages_beside(g: &[Glyph]) -> f32 {
    g.iter().map(|g| g.w_in(pages_cap())).sum::<f32>() + (g.len() as f32 - 1.0) * pages_gap(g)
}

/// They stand one above the other.
fn stacked(p: &Prompt) -> bool {
    matches!(p, Prompt::Pages(g) if g.len() == 2 && pages_beside(g) > PAGES_MAX)
}

/// How much higher the rail is for that.
fn more(p: &Prompt) -> f32 {
    if stacked(p) { STACKED } else { 0.0 }
}

fn prompt_w(p: &Prompt) -> f32 {
    match p {
        Prompt::Pages(g) if stacked(p) => g.iter().map(|g| g.w_in(pages_cap())).fold(0.0, f32::max),
        Prompt::Pages(g) => pages_beside(g).max(0.0),
        Prompt::Keys(keys) => keys.iter().map(|k| key_w(k, PROMPT)).sum::<f32>() + (keys.len() as f32 - 1.0) * 3.0,
        Prompt::Arrows(_) => 3.0 * MINI + 1.4,
        Prompt::Pad(Pad::Pill(_)) => PILL.0,
        Prompt::Pad(_) => PROMPT,
    }
}

/// How wide a word may make the rail (none in English, but on the Controls page),
/// and the size of its words.
fn rail_text(acts: &[Act]) -> (f32, f32) {
    if labels::english() {
        return (if acts.contains(&Act::Tabs) { RAIL_MAX } else { f32::MAX }, TEXT);
    }
    let max = if matches!(acts, [Act::Skip | Act::Continue]) { RAIL_MAX_ALONE } else { RAIL_MAX };
    // (The Controls page: one size, whatever the line with the box can do.)
    let all: &[Act] = if acts.contains(&Act::Tabs) { &[Act::Move(""), Act::Adjust, Act::Set, Act::Clear, Act::Default, Act::Tabs, Act::Select(Confirm::Enter), Act::Back] } else { acts };
    let words: Vec<_> = all.iter().map(|a| (a.word(), max - 4.0)).collect();
    (max, labels::size(TEXT, &words))
}

/// The rail's rectangle for these entries, its bottom at `bottom`.
pub fn rail_rect(scheme: Scheme, acts: &[Act], bottom: f32) -> Option<[f32; 4]> {
    if acts.is_empty() {
        return None;
    }
    let n = acts.len() as f32;
    let h = 2.0 * RAIL_PAD + n * ENTRY + (n - 1.0) * ENTRY_GAP + acts.iter().map(|a| more(&a.prompt(scheme))).sum::<f32>();
    let (max, size) = rail_text(acts);
    let w = acts.iter().map(|a| (prompt_w(&a.prompt(scheme)) + 6.0).max((label_width(a.label(), size) + 8.0).min(max))).fold(if acts.contains(&Act::Tabs) { RAIL_MAX } else { RAIL_W }, f32::max);
    Some([RAIL_X, bottom - h, w, h])
}

/// The rail to draw.
pub fn rail(scheme: Scheme, acts: &[Act], bottom: f32) -> Vec<Ui> {
    rail_at(scheme, acts, RAIL_X, bottom)
}

/// The same, its left edge at `x` (over a round button: round.rs).
pub fn rail_at(scheme: Scheme, acts: &[Act], x: f32, bottom: f32) -> Vec<Ui> {
    let Some(mut r) = rail_rect(scheme, acts, bottom) else { return Vec::new() };
    r[0] = x;
    let size = rail_text(acts).1;
    let mut ui = vec![Ui::Rect(r, rgba(INK, 0.5)), Ui::Rect([r[0], r[1] + r[3] - 1.0, r[2], 1.0], rgba(ACCENT_HI, 1.0))];
    let cx = r[0] + r[2] / 2.0;
    let mut extra = 0.0;
    for (i, a) in acts.iter().enumerate() {
        let p = a.prompt(scheme);
        let top = r[1] + RAIL_PAD + i as f32 * (ENTRY + ENTRY_GAP) + extra;
        extra += more(&p);
        draw_prompt(&mut ui, &p, (cx, top + 8.0));
        let top = top + more(&p);
        let lw = label_width(a.label(), size);
        ui.push(Ui::Label((cx - lw / 2.0, top + 23.0), a.label().into(), size, rgba(WHITE, 1.0)));
    }
    ui
}

/// The row: the same entries side by side, each key with its word to its
/// right, in one slim plate on the screen's bottom edge (cutscenes: mock A,
/// approved 2026-12-20, the stacked rail covered the subtitle's start; made
/// slimmer as A2 the same day, as two-line subtitles reach down to 293).
const ROW_H: f32 = 20.0;
const ROW_KEY: f32 = 14.0;
const ROW_TEXT: f32 = 14.0;
const ROW_PAD: f32 = 6.0;
const ROW_KEY_GAP: f32 = 4.0;
const ROW_GAP: f32 = 10.0;
/// The row's bottom: the screen's last point.
pub const ROW_BOTTOM: f32 = 319.0;

/// A prompt's width at key height `h` (keys and face buttons only scale).
fn prompt_w_at(p: &Prompt, h: f32) -> f32 {
    match p {
        Prompt::Keys(keys) => keys.iter().map(|k| key_w(k, h)).sum::<f32>() + (keys.len() as f32 - 1.0) * 3.0 * h / PROMPT,
        _ => prompt_w(p) * h / PROMPT,
    }
}

/// The row's rectangle, its left edge at the rail's and its bottom at `bottom`.
pub fn row_rect(scheme: Scheme, acts: &[Act], bottom: f32) -> Option<[f32; 4]> {
    if acts.is_empty() {
        return None;
    }
    let w = acts.iter().map(|a| prompt_w_at(&a.prompt(scheme), ROW_KEY) + ROW_KEY_GAP + label_width(a.label(), ROW_TEXT)).sum::<f32>()
        + (acts.len() as f32 - 1.0) * ROW_GAP
        + 2.0 * ROW_PAD;
    Some([RAIL_X, bottom - ROW_H, w, ROW_H])
}

/// The row to draw.
pub fn row(scheme: Scheme, acts: &[Act], bottom: f32) -> Vec<Ui> {
    let Some(r) = row_rect(scheme, acts, bottom) else { return Vec::new() };
    let mut ui = vec![Ui::Rect(r, rgba(INK, 0.5)), Ui::Rect([r[0], r[1] + r[3] - 1.0, r[2], 1.0], rgba(ACCENT_HI, 1.0))];
    let cy = r[1] + ROW_H / 2.0;
    let mut x = r[0] + ROW_PAD;
    for a in acts {
        let p = a.prompt(scheme);
        let pw = prompt_w_at(&p, ROW_KEY);
        match &p {
            Prompt::Keys(keys) => {
                let mut kx = x;
                for k in *keys {
                    let kw = key_w(k, ROW_KEY);
                    keycap(&mut ui, k, [kx, cy - ROW_KEY / 2.0, kw, ROW_KEY], true);
                    kx += kw + 3.0 * ROW_KEY / PROMPT;
                }
            }
            Prompt::Pad(pad) => pad_prompt(&mut ui, *pad, (x + pw / 2.0, cy), ROW_KEY),
            Prompt::Arrows(_) | Prompt::Pages(_) => draw_prompt(&mut ui, &p, (x + pw / 2.0, cy)),
        }
        x += pw + ROW_KEY_GAP;
        ui.push(Ui::Label((x, cy), a.label().into(), ROW_TEXT, rgba(WHITE, 1.0)));
        x += label_width(a.label(), ROW_TEXT) + ROW_GAP;
    }
    ui
}

/// The arrow keys or the D-pad, centred on `c`, with the arms `lit` in use.
pub fn arrows(scheme: Scheme, lit: &'static str, c: (f32, f32)) -> Vec<Ui> {
    let mut ui = Vec::new();
    draw_prompt(&mut ui, &if scheme == Scheme::Controller { Prompt::Pad(Pad::DPad(lit)) } else { Prompt::Arrows(lit) }, c);
    ui
}

fn draw_prompt(ui: &mut Vec<Ui>, p: &Prompt, c: (f32, f32)) {
    let w = prompt_w(p);
    let mut x = c.0 - w / 2.0;
    match p {
        Prompt::Keys(keys) => {
            for k in *keys {
                let kw = key_w(k, PROMPT);
                keycap(ui, k, [x, c.1 - PROMPT / 2.0, kw, PROMPT], true);
                x += kw + 3.0;
            }
        }
        Prompt::Arrows(lit) => arrow_keys(ui, (x, c.1 - 8.1), lit),
        Prompt::Pad(p) => pad_prompt(ui, *p, c, PROMPT),
        Prompt::Pages(g) if stacked(p) => {
            for (i, g) in g.iter().enumerate() {
                g.draw_in(ui, (c.0, c.1 + i as f32 * STACKED), pages_cap());
            }
        }
        Prompt::Pages(g) => {
            for g_ in g {
                let w = g_.w_in(pages_cap());
                g_.draw_in(ui, (x + w / 2.0, c.1), pages_cap());
                x += w + pages_gap(g);
            }
        }
    }
}

/// A key: a keycap with its name, `h` points high; `lit` = in the accent,
/// else dim (an arrow key that does nothing here).
pub fn keycap(ui: &mut Vec<Ui>, name: &str, r: [f32; 4], lit: bool) {
    keycap_with(ui, name, r, lit, key_text(name, r[3]));
}

/// The same with its name `t` points high.
pub fn keycap_with(ui: &mut Vec<Ui>, name: &str, r: [f32; 4], lit: bool, t: f32) {
    let h = r[3];
    let rad = 2.5 * h / 13.0;
    if lit {
        ui.push(Ui::RoundRect(r, rad, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
    } else {
        ui.push(Ui::RoundRect(r, rad, rgba(DIM, 1.0), rgba(DIM, 1.0)));
    }
    let i = 1.1 * h / PROMPT;
    ui.push(Ui::RoundRect([r[0] + i, r[1] + i, r[2] - 2.0 * i, r[3] - 2.4 * i], rad * 0.72, rgba(FACE, 1.0), rgba(INK, 1.0)));
    if name == "-" {
        // A minus as wide as the "+" (the font's "-" is a hyphen).
        let (w, t) = (4.4 * h / PROMPT, 1.2 * h / PROMPT);
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + h / 2.0 - 0.4);
        ui.push(Ui::Rect([x - w / 2.0, y - t / 2.0, w, t], rgba(if lit { ACCENT_HI } else { DIM }, 1.0)));
    } else if !name.is_empty() {
        let w = label_width(name, t);
        ui.push(Ui::Label((r[0] + (r[2] - w) / 2.0, r[1] + h / 2.0 - 0.4), name.into(), t, rgba(if lit { ACCENT_HI } else { DIM }, 1.0)));
    }
}

/// Four arrow keys (up on top; left, down, right below), top left at `at`,
/// `lit` the ones in use (u d l r).
fn arrow_keys(ui: &mut Vec<Ui>, at: (f32, f32), lit: &str) {
    let gap = 0.7;
    let keys = [('u', at.0 + MINI + gap, at.1), ('l', at.0, at.1 + MINI), ('d', at.0 + MINI + gap, at.1 + MINI), ('r', at.0 + 2.0 * (MINI + gap), at.1 + MINI)];
    for (k, kx, ky) in keys {
        let on = lit.contains(k);
        keycap(ui, "", [kx, ky, MINI, MINI - 0.2], on);
        let c = rgba(if on { ACCENT_HI } else { DIM }, 1.0);
        let m = (kx + MINI / 2.0, ky + MINI / 2.0 - 0.3);
        let a = 1.9;
        let pts: [(f32, f32); 3] = match k {
            'u' => [(0.0, -a), (a, a * 0.7), (-a, a * 0.7)],
            'd' => [(0.0, a), (a, -a * 0.7), (-a, -a * 0.7)],
            'l' => [(-a, 0.0), (a * 0.7, -a), (a * 0.7, a)],
            _ => [(a, 0.0), (-a * 0.7, -a), (-a * 0.7, a)],
        };
        ui.push(Ui::Poly(pts.iter().map(|p| (m.0 + p.0, m.1 + p.1)).collect(), c, c));
    }
}

/// A controller button `d` points across, centred on `c`, as the controller
/// in use prints it (PS5 shapes, Create / Options, Minus / Plus).
pub fn pad_prompt(ui: &mut Vec<Ui>, p: Pad, c: (f32, f32), d: f32) {
    use crate::controls_art as art;
    let dev = device();
    match p {
        Pad::Pill(name) => {
            keycap(ui, dev.pill(name), [c.0 - PILL.0 / 2.0, c.1 - PILL.1 / 2.0, PILL.0, PILL.1], true);
            return;
        }
        Pad::DPad(lit) => {
            dpad(ui, c, d, lit);
            return;
        }
        _ => {}
    }
    // The generated glyphs were drawn 13 points across.
    let own = match (dev, p) {
        (Device::Ps5, Pad::Face("A")) => Some(art::GLYPH_PS5_A),
        (Device::Ps5, Pad::Face("B")) => Some(art::GLYPH_PS5_B),
        (Device::Ps5, Pad::Face("X")) => Some(art::GLYPH_PS5_X),
        (Device::Ps5, Pad::Face("Y")) => Some(art::GLYPH_PS5_Y),
        (Device::Ps5, Pad::View) => Some(art::GLYPH_PS5_VIEW),
        (Device::Ps5, Pad::Menu) => Some(art::GLYPH_PS5_MENU),
        (Device::Switch, Pad::View) => Some(art::GLYPH_SWITCH_VIEW),
        (Device::Switch, Pad::Menu) => Some(art::GLYPH_SWITCH_MENU),
        _ => None,
    };
    if let Some(shapes) = own {
        ui.extend(crate::controls::draw(shapes, c, d / 13.0));
        return;
    }
    let r = d / 2.0;
    let hi = rgba(ACCENT_HI, 1.0);
    ui.push(Ui::Circle(c, r, hi));
    ui.push(Ui::Circle(c, r - 1.4 * d / PROMPT, rgba(INK, 1.0)));
    let k = d / PROMPT;
    match p {
        Pad::Face(letter) => {
            let t = 13.0 * k;
            let w = label_width(letter, t);
            ui.push(Ui::Label((c.0 - w / 2.0, c.1), letter.into(), t, hi));
        }
        Pad::View => {
            for (dx, dy) in [(-1.5, -1.3), (1.5, 1.3)] {
                let f = [c.0 + (dx - 2.4) * k, c.1 + (dy - 1.9) * k, 4.8 * k, 3.8 * k];
                ui.push(Ui::Rect(f, rgba(INK, 1.0)));
                ui.push(Ui::Frame(f, ACCENT_HI, 0.9 * k));
            }
        }
        Pad::Menu => {
            for dy in [-1.9, 0.0, 1.9] {
                ui.push(Ui::Rect([c.0 - 2.8 * k, c.1 + (dy - 0.45) * k, 5.6 * k, 0.9 * k], hi));
            }
        }
        _ => {}
    }
}

/// The D-pad, `d` across, the arms in `lit` bright.
fn dpad(ui: &mut Vec<Ui>, c: (f32, f32), d: f32, lit: &str) {
    dpad_dim(ui, c, d, lit, 1.0);
}

/// The same with the other arms at `dim` opacity (the timed circles' key:
/// 80 %, mock 2026-12-17).
pub fn dpad_dim(ui: &mut Vec<Ui>, c: (f32, f32), d: f32, lit: &str, dim: f32) {
    let t = d * 0.36;
    let h = d / 2.0;
    ui.push(Ui::Circle(c, h + 0.6, rgba(INK, 0.9)));
    for (k, r) in [
        ('u', [c.0 - t / 2.0, c.1 - h, t, h]),
        ('d', [c.0 - t / 2.0, c.1, t, h]),
        ('l', [c.0 - h, c.1 - t / 2.0, h, t]),
        ('r', [c.0, c.1 - t / 2.0, h, t]),
    ] {
        let col = if lit.contains(k) { rgba(ACCENT_HI, 1.0) } else { rgba(DIM, dim) };
        ui.push(Ui::RoundRect(r, 0.8, col, col));
    }
    ui.push(Ui::Rect([c.0 - t / 2.0, c.1 - t / 2.0, t, t], rgba(DEEP, 1.0)));
}

/// One key or controller button `h` points high, centred on `c` (gameplay's
/// prompt under the help icon, the round buttons).
pub fn prompt(scheme: Scheme, key: &str, pad: Pad, c: (f32, f32), h: f32) -> Vec<Ui> {
    let mut ui = Vec::new();
    match scheme {
        Scheme::Controller => pad_prompt(&mut ui, pad, c, h),
        Scheme::Keyboard => {
            let w = key_w(key, h);
            keycap(&mut ui, key, [c.0 - w / 2.0, c.1 - h / 2.0, w, h], true);
        }
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_under_the_subtitle() {
        // Mock A2: 20 high on the bottom edge, so its top (299) stays under
        // a two-line subtitle's lowest pixels (293).
        for scheme in [Scheme::Keyboard, Scheme::Controller] {
            let r = row_rect(scheme, &[Act::Skip], ROW_BOTTOM).unwrap();
            assert_eq!((r[1], r[3]), (299.0, 20.0));
            assert!(r[2] < 60.0);
        }
    }

    #[test]
    fn rail_sizes() {
        // 3 entries: 5 + 35 * 3 = 110 high, bottom 316, 42 wide at least.
        let r = rail_rect(Scheme::Controller, &[Act::Move("ud"), Act::Select(Confirm::E), Act::Quit], BOTTOM).unwrap();
        assert_eq!(r[3], 110.0);
        assert_eq!(r[1] + r[3], BOTTOM);
        assert!(r[2] >= 42.0);
        assert_eq!(rail_rect(Scheme::Keyboard, &[Act::Continue, Act::Skip], 266.0).unwrap()[3], 75.0);
        assert!(rail_rect(Scheme::Keyboard, &[], BOTTOM).is_none());
    }

    /// E where Enter was, 16 x 16 (mock 2026-12-18); Enter where Q / E page.
    #[test]
    fn e_unless_it_turns_pages() {
        let keys = |a: Act| match a.prompt(Scheme::Keyboard) {
            Prompt::Keys(k) => k,
            _ => &[],
        };
        for a in [Act::Select(Confirm::E), Act::Continue] {
            assert_eq!(keys(a), ["E"]);
            assert_eq!(prompt_w(&a.prompt(Scheme::Keyboard)), 16.0);
        }
        for a in [Act::Select(Confirm::Enter), Act::Read] {
            assert_eq!(keys(a), enter());
        }
    }
}
