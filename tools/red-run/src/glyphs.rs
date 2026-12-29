//! The pictures of buttons, keys and the mouse in the port's prompts and pages:
//! what a `Bind` (bindings.rs) looks like on the controller in use or on the
//! player's keyboard. (From RE4's port, 2026-12-28; the look is the approved mock's.)
//!
//! What a key is called comes from the keyboard's layout: the key where a US
//! keyboard has W says Z on a French one. RED_KEYS="W=Z,A=Q" gives some of them
//! another letter (tests).

use crate::actions::{self, device, Device, Pad, Scheme, PROMPT};
use crate::bindings::{self, Action, Bind, Dir, Mouse, Set, Sign, Stick};
use crate::gfx::{label_width, Ui};
use crate::palette::{rgba, ACCENT, ACCENT_HI, DIM, FACE, INK, WHITE};
use crate::window::{Button, Scancode as K};

/// A keycap's room: its height, how wide it may be, and how small its name may
/// get for that (a name that is still too wide keeps the smallest letters).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cap {
    pub h: f32,
    pub max: f32,
    pub min: f32,
    /// Around the name, both sides together.
    pub pad: f32,
}

/// In play, on a plate: 20 high, at most 52 wide, the name 10 at the least.
pub const PLATE: Cap = Cap { h: 20.0, max: 52.0, min: 10.0, pad: 7.5 };
/// On a timed circle.
pub const CIRCLE: Cap = Cap { h: 30.0, max: 74.0, min: 10.0, pad: 7.0 };

/// As wide as the page's places take, at the usual size.
const CAP_MAX: f32 = 78.0;
const TEXT_MIN: f32 = 9.0;

impl Cap {
    pub fn high(h: f32) -> Cap {
        Cap { h, max: CAP_MAX * h / PROMPT, min: TEXT_MIN * h / PROMPT, pad: 6.0 * h / PROMPT }
    }

    /// A key's text size and width.
    fn key(self, name: &str) -> (f32, f32) {
        let mut t = actions::key_text(name, self.h);
        let wide = |t: f32| (label_width(name, t) + self.pad).max(self.h);
        while wide(t) > self.max && t - 0.25 >= self.min {
            t -= 0.25;
        }
        (t, wide(t))
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Glyph {
    /// A keycap with its name.
    Key(String),
    /// An arrow key.
    ArrowKey(Dir),
    /// A round face button, by its printed letter (PS5: its shape).
    Face(&'static str),
    /// View (two overlapping windows), Create, Minus; Menu, Options, Plus.
    View,
    Menu,
    /// A bumper, a trigger, a stick's press, a back button.
    Pill(&'static str),
    /// One arm of the D-pad, pressed.
    Arm(Dir),
    /// The stick that doesn't move Leon ("L", "R"), pushed one way.
    Tilt(&'static str, Dir),
    /// The PS5 touchpad, pressed.
    Touchpad,
    MouseButton(Mouse),
    /// The wheel, turned up or down.
    Wheel(bool),
    /// The mouse, moved.
    MouseMove,
    /// Nothing the port can draw.
    Dash,
}

impl Glyph {
    pub fn key(name: &str) -> Glyph {
        Glyph::Key(name.into())
    }

    pub fn w(&self, h: f32) -> f32 {
        self.w_in(Cap::high(h))
    }

    pub fn w_in(&self, cap: Cap) -> f32 {
        let k = cap.h / PROMPT;
        match self {
            Glyph::Key(name) => cap.key(name).1,
            Glyph::Pill(_) => PILL.0 * k,
            Glyph::Tilt(..) => 25.0 * k,
            Glyph::Touchpad => 21.0 * k,
            Glyph::MouseButton(Mouse::Side1 | Mouse::Side2) => 22.0 * k,
            Glyph::MouseButton(_) => MOUSE_W * k,
            Glyph::Wheel(_) => 20.0 * k,
            Glyph::MouseMove => 24.0 * k,
            Glyph::ArrowKey(_) | Glyph::Face(_) | Glyph::View | Glyph::Menu | Glyph::Arm(_) | Glyph::Dash => cap.h,
        }
    }

    /// Centred on `c`, `h` points high.
    pub fn draw(&self, ui: &mut Vec<Ui>, c: (f32, f32), h: f32) {
        self.draw_in(ui, c, Cap::high(h));
    }

    pub fn draw_in(&self, ui: &mut Vec<Ui>, c: (f32, f32), cap: Cap) {
        let h = cap.h;
        let k = h / PROMPT;
        let w = self.w_in(cap);
        let r = [c.0 - w / 2.0, c.1 - h / 2.0, w, h];
        let hi = rgba(ACCENT_HI, 1.0);
        match self {
            Glyph::Key(name) => actions::keycap_with(ui, name, r, true, cap.key(name).0),
            Glyph::ArrowKey(d) => {
                actions::keycap(ui, "", r, true);
                triangle(ui, (c.0, c.1 - 0.4 * k), *d, 3.3 * k);
            }
            Glyph::Face(letter) => actions::pad_prompt(ui, Pad::Face(letter), c, h),
            Glyph::View => actions::pad_prompt(ui, Pad::View, c, h),
            Glyph::Menu => actions::pad_prompt(ui, Pad::Menu, c, h),
            Glyph::Pill(name) => actions::keycap(ui, name, [c.0 - PILL.0 * k / 2.0, c.1 - PILL.1 * k / 2.0, PILL.0 * k, PILL.1 * k], true),
            Glyph::Arm(d) => arm(ui, c, k, *d),
            Glyph::Tilt(name, d) => {
                let (stick_x, tip) = match d {
                    Dir::Up | Dir::Down => (-3.5, 8.3),
                    Dir::Left => (4.2, -8.4),
                    Dir::Right => (-4.2, 8.4),
                };
                stick(ui, (c.0 + stick_x * k, c.1), k, name);
                triangle(ui, (c.0 + tip * k, c.1), *d, 3.3 * k);
            }
            Glyph::Touchpad => {
                let r = |w: f32, h: f32, dy: f32| [c.0 - w / 2.0 * k, c.1 + (dy - h / 2.0) * k, w * k, h * k];
                ui.push(Ui::RoundRect(r(21.0, 14.0, 0.0), 3.2 * k, hi, rgba(ACCENT, 1.0)));
                ui.push(Ui::RoundRect(r(18.6, 11.4, -0.1), 2.3 * k, rgba(FACE, 1.0), rgba(INK, 1.0)));
                for (r, col) in [(3.6, ACCENT), (2.5, INK), (1.6, ACCENT_HI)] {
                    ui.push(Ui::Circle((c.0, c.1 - 0.1), r * k, rgba(col, 1.0)));
                }
            }
            Glyph::MouseButton(m) => mouse(ui, c, k, Lit::Button(*m)),
            Glyph::Wheel(up) => mouse(ui, c, k, Lit::Wheel(*up)),
            Glyph::MouseMove => mouse(ui, c, k, Lit::Move),
            Glyph::Dash => ui.push(Ui::Rect([c.0 - 4.0 * k, c.1 - 0.5 * k, 8.0 * k, k], rgba(WHITE, 0.35))),
        }
    }
}

const PILL: (f32, f32) = (17.0, 14.0);
const MOUSE_W: f32 = 11.4;

/// A shape that points up, `k` times its size, turned to `d`, around `c`.
fn turned(ui: &mut Vec<Ui>, c: (f32, f32), k: f32, d: Dir, shape: &[(f32, f32)], colour: [f32; 4]) {
    let turn = |&(u, v): &(f32, f32)| match d {
        Dir::Up => (c.0 + u * k, c.1 + v * k),
        Dir::Down => (c.0 - u * k, c.1 - v * k),
        Dir::Right => (c.0 - v * k, c.1 + u * k),
        Dir::Left => (c.0 + v * k, c.1 - u * k),
    };
    ui.push(Ui::Poly(shape.iter().map(turn).collect(), colour, colour));
}

/// A small triangle that points to `d`, `a` from its middle to its tip.
pub fn triangle(ui: &mut Vec<Ui>, c: (f32, f32), d: Dir, a: f32) {
    turned(ui, c, a, d, &[(0.0, -1.0), (0.9, 0.7), (-0.9, 0.7)], rgba(ACCENT_HI, 1.0));
}

/// What of the mouse is lit.
enum Lit {
    Button(Mouse),
    Wheel(bool),
    Move,
}

/// The mouse with one of its buttons or the wheel lit. The side ones stand out
/// at its left, with their number beside it.
fn mouse(ui: &mut Vec<Ui>, c: (f32, f32), k: f32, lit: Lit) {
    let (hi, dim, ink, accent) = (rgba(ACCENT_HI, 1.0), rgba(DIM, 1.0), rgba(INK, 1.0), rgba(ACCENT, 1.0));
    let side = match lit {
        Lit::Button(Mouse::Side1) => Some(4),
        Lit::Button(Mouse::Side2) => Some(5),
        _ => None,
    };
    let shift = match lit {
        Lit::Wheel(_) => -3.4,
        _ if side.is_some() => -2.6,
        _ => 0.0,
    };
    let cx = c.0 + shift * k;
    let (x, y) = (cx - MOUSE_W / 2.0 * k, c.1 - 8.0 * k);
    if let Some(n) = side {
        for (i, top) in [(5, 4.3), (4, 8.4)] {
            let (out, col) = if i == n { (3.8, hi) } else { (1.5, dim) };
            ui.push(Ui::RoundRect([x - out * k, y + top * k, 5.6 * k, 3.7 * k], 1.1 * k, col, col));
        }
    }
    ui.push(Ui::RoundRect([x, y, MOUSE_W * k, 16.0 * k], 5.2 * k, hi, accent));
    ui.push(Ui::RoundRect([x + 1.1 * k, y + 1.1 * k, (MOUSE_W - 2.2) * k, 13.6 * k], 4.3 * k, rgba(FACE, 1.0), ink));
    // The two buttons: each a quarter of an arc, then down to their lower edge.
    for (sign, m) in [(-1.0, Mouse::Left), (1.0, Mouse::Right)] {
        let on = matches!(lit, Lit::Button(b) if b == m);
        let (outer, inner) = (MOUSE_W / 2.0 - 1.9, 0.45);
        let mut p: Vec<(f32, f32)> = (0..=8)
            .map(|i| {
                let a = (90.0 * i as f32 / 8.0_f32).to_radians();
                (cx + sign * (outer - 3.6 + 3.6 * a.cos()) * k, y + (1.9 + 3.6 - 3.6 * a.sin()) * k)
            })
            .collect();
        p.extend([(cx + sign * inner * k, y + 1.9 * k), (cx + sign * inner * k, y + 6.6 * k), (cx + sign * outer * k, y + 6.6 * k)]);
        let col = if on { hi } else { dim };
        ui.push(Ui::Poly(p, col, col));
    }
    if !matches!(lit, Lit::Button(Mouse::Left | Mouse::Right)) {
        let (w, col) = if side.is_some() || matches!(lit, Lit::Move) { (2.1, accent) } else { (3.0, hi) };
        ui.push(Ui::RoundRect([cx - (w / 2.0 + 0.8) * k, y + 1.9 * k, (w + 1.6) * k, 6.2 * k], 1.6 * k, ink, ink));
        ui.push(Ui::RoundRect([cx - w / 2.0 * k, y + 2.5 * k, w * k, 5.0 * k], 1.0 * k, col, col));
    }
    if let Some(n) = side {
        ui.push(Ui::Label((cx + (MOUSE_W / 2.0 + 1.6) * k, c.1), n.to_string(), 13.0 * k, hi));
    }
    if let Lit::Move = lit {
        for (sign, d) in [(-1.0, Dir::Left), (1.0, Dir::Right)] {
            triangle(ui, (cx + sign * (MOUSE_W / 2.0 + 3.6) * k, c.1), d, 2.1 * k);
        }
    }
    if let Lit::Wheel(up) = lit {
        triangle(ui, (cx + (MOUSE_W / 2.0 + 4.6) * k, c.1), if up { Dir::Up } else { Dir::Down }, 2.9 * k);
    }
}

/// A stick's cap with its letter.
pub fn stick(ui: &mut Vec<Ui>, c: (f32, f32), k: f32, name: &str) {
    for (r, col) in [(8.0, ACCENT_HI), (6.55, INK), (5.2, ACCENT), (4.3, INK)] {
        ui.push(Ui::Circle(c, r * k, rgba(col, 1.0)));
    }
    let t = 10.6 * k;
    ui.push(Ui::Label((c.0 - label_width(name, t) / 2.0, c.1), name.into(), t, rgba(ACCENT_HI, 1.0)));
}

/// One arm of the D-pad: a dark edge, a dimmer cross, the pressed arm bigger
/// and pointed (it must be told from the others when small).
fn arm(ui: &mut Vec<Ui>, c: (f32, f32), k: f32, d: Dir) {
    const Q: f32 = 5.3;
    let (ink, dim) = (rgba(INK, 1.0), rgba(DIM, 1.0));
    for (g, col) in [(1.0, ink), (0.0, dim)] {
        let (l, t, rad) = ((16.0 + 2.0 * g) * k, (Q + 2.0 * g) * k, (1.4 + 0.6 * g) * k);
        ui.push(Ui::RoundRect([c.0 - l / 2.0, c.1 - t / 2.0, l, t], rad, col, col));
        ui.push(Ui::RoundRect([c.0 - t / 2.0, c.1 - l / 2.0, t, l], rad, col, col));
    }
    turned(ui, c, 1.2 * k, d, &[(-4.0, -0.8), (-4.0, -5.2), (0.0, -8.3), (4.0, -5.2), (4.0, -0.8)], ink);
    turned(ui, c, 1.2 * k, d, &[(-3.1, -1.6), (-3.1, -4.9), (0.0, -7.1), (3.1, -4.9), (3.1, -1.6)], rgba(ACCENT_HI, 1.0));
}

// ---- What a button is.

/// A stick's press or a back button, by the name printed or used for it.
fn extra(b: Button) -> Option<&'static str> {
    // (SDL's paddles: 1 upper right, 2 upper left, 3 lower right, 4 lower left.)
    Some(match (b, device() == Device::Deck) {
        (Button::LeftStick, _) => "L3",
        (Button::RightStick, _) => "R3",
        (Button::Paddle1, true) => "R4",
        (Button::Paddle2, true) => "L4",
        (Button::Paddle3, true) => "R5",
        (Button::Paddle4, true) => "L5",
        (Button::Paddle1, false) => "P1",
        (Button::Paddle2, false) => "P3",
        (Button::Paddle3, false) => "P2",
        (Button::Paddle4, false) => "P4",
        _ => return None,
    })
}

/// The stick that doesn't move Leon.
pub fn other_stick() -> &'static str {
    if bindings::now().controller.stick() == Stick::Left { "R" } else { "L" }
}

/// The picture of a button, a key, or a part of the mouse.
pub fn of(b: Bind) -> Glyph {
    match b {
        Bind::Button(b) => match bindings::printed(b, device() == Device::Switch) {
            Button::A => Glyph::Face("A"),
            Button::B => Glyph::Face("B"),
            Button::X => Glyph::Face("X"),
            Button::Y => Glyph::Face("Y"),
            Button::Back => Glyph::View,
            Button::Start => Glyph::Menu,
            Button::LeftShoulder => Glyph::Pill(device().pill("LB")),
            Button::RightShoulder => Glyph::Pill(device().pill("RB")),
            Button::DPadUp => Glyph::Arm(Dir::Up),
            Button::DPadDown => Glyph::Arm(Dir::Down),
            Button::DPadLeft => Glyph::Arm(Dir::Left),
            Button::DPadRight => Glyph::Arm(Dir::Right),
            Button::Touchpad => Glyph::Touchpad,
            b => extra(b).map_or(Glyph::Dash, Glyph::Pill),
        },
        Bind::LeftTrigger => Glyph::Pill(device().pill("LT")),
        Bind::RightTrigger => Glyph::Pill(device().pill("RT")),
        Bind::OtherStick(d) => Glyph::Tilt(other_stick(), d),
        Bind::Key(k) => key(k),
        Bind::Sign(Sign::Plus) => Glyph::key("+"),
        Bind::Sign(Sign::Minus) => Glyph::key("-"),
        Bind::Mouse(m) => Glyph::MouseButton(m),
        Bind::WheelUp => Glyph::Wheel(true),
        Bind::WheelDown => Glyph::Wheel(false),
    }
}

/// The scheme's set of buttons.
pub fn set(scheme: Scheme) -> Set {
    match scheme {
        Scheme::Controller => Set::Controller,
        Scheme::Keyboard => Set::Keyboard,
    }
}

/// An action's prompt: its main button, or the second if the controller in use
/// doesn't have that. None: it has none.
pub fn action(scheme: Scheme, a: Action) -> Option<Glyph> {
    bindings::now().of(set(scheme)).prompt(a).map(of)
}

/// The same, drawn `h` points high, centred on `c`. Nothing without a button.
pub fn prompt(scheme: Scheme, a: Action, c: (f32, f32), h: f32) -> Vec<Ui> {
    let mut ui = Vec::new();
    if let Some(g) = action(scheme, a) {
        g.draw(&mut ui, c, h);
    }
    ui
}

/// What takes on the take screen: the player's own button for it, or the fixed
/// Select.
pub fn take(scheme: Scheme) -> Glyph {
    let own = bindings::now().of(set(scheme)).takes().first().copied();
    own.map_or(match scheme {
        Scheme::Controller => Glyph::Face("A"),
        Scheme::Keyboard => key(K::E),
    }, of)
}

/// What uses the item there; what the full case's Items has.
pub fn uses(scheme: Scheme) -> Glyph {
    of(bindings::now().of(set(scheme)).uses()[0])
}

pub fn items(scheme: Scheme) -> Glyph {
    of(bindings::now().of(set(scheme)).items())
}

// ---- Keys.

/// A key's picture: its name on the player's keyboard, or an arrow.
pub fn key(k: K) -> Glyph {
    match k {
        K::Up => Glyph::ArrowKey(Dir::Up),
        K::Down => Glyph::ArrowKey(Dir::Down),
        K::Left => Glyph::ArrowKey(Dir::Left),
        K::Right => Glyph::ArrowKey(Dir::Right),
        k => Glyph::Key(key_name(k)),
    }
}

/// What a key is called on its cap: what the player's keyboard has there, or a
/// name. Only letters the label font has; no two keys that can be chosen are
/// called the same.
pub fn key_name(k: K) -> String {
    let name = if WRITING.contains(&k) {
        // (The whole keyboard is looked at for one key: kept while it's the same.)
        type Kept = (Vec<Option<char>>, Vec<String>);
        static KEPT: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);
        let printed: Vec<Option<char>> = WRITING.iter().map(|&k| test_letter(k).or_else(|| crate::window::printed_on(k))).collect();
        let mut kept = KEPT.lock().unwrap();
        if kept.as_ref().is_none_or(|(p, _)| *p != printed) {
            let names = writing_names(&printed, &has);
            *kept = Some((printed, names));
        }
        WRITING.iter().position(|&w| w == k).and_then(|i| Some(kept.as_ref()?.1[i].clone())).unwrap_or_default()
    } else {
        named(k, mac_keys())
    };
    fit(&name, &has, |n| Cap::high(PROMPT).key(n).1)
}

/// What a US keyboard has there, in plain letters and signs.
pub fn us_name(k: K) -> String {
    let name = k.name();
    if WRITING.contains(&k) && !name.chars().all(|c| c.is_ascii_alphanumeric()) { word(k) } else { named(k, false) }
}

/// The label font (Arial, or Liberation Sans: systext.rs) has it.
fn has(c: char) -> bool {
    matches!(c, '!'..='~' | '\u{a1}'..='\u{ac}' | '\u{ae}'..='\u{17f}' | 'Ș'..='ț' | 'ˆ' | 'ˇ' | '˘'..='˝' | '΄' | 'Ά' | 'Έ'..='Ί' | 'Ό' | 'Ύ'..='Ρ' | 'Σ'..='ώ' | 'Ѐ'..='џ' | '–' | '—' | '‘' | '’' | '“' | '”' | '€') || c == ' '
}

/// An accent alone as SDL may give it for a key that waits for a letter: the
/// sign that stands for itself.
fn alone(c: char) -> char {
    match c {
        '\u{300}' | 'ˋ' => '`',
        '\u{301}' | 'ˊ' | '΄' => '´',
        '\u{302}' | 'ˆ' => '^',
        '\u{303}' | '˜' => '~',
        '\u{304}' | 'ˉ' => '¯',
        '\u{306}' => '˘',
        '\u{307}' => '˙',
        '\u{308}' => '¨',
        '\u{30a}' => '˚',
        '\u{30b}' => '˝',
        '\u{30c}' => 'ˇ',
        '\u{327}' => '¸',
        '\u{328}' => '˛',
        c => c,
    }
}

/// The keys that write something: what is on them is the layout's.
const WRITING: [K; 51] = [
    K::A, K::B, K::C, K::D, K::E, K::F, K::G, K::H, K::I, K::J, K::K, K::L, K::M, K::N, K::O, K::P, K::Q, K::R, K::S, K::T, K::U, K::V, K::W, K::X, K::Y, K::Z,
    K::_1, K::_2, K::_3, K::_4, K::_5, K::_6, K::_7, K::_8, K::_9, K::_0,
    K::Minus, K::Equals, K::LeftBracket, K::RightBracket, K::Backslash, K::NonUsHash, K::Semicolon, K::Apostrophe, K::Grave, K::Comma, K::Period, K::Slash,
    K::NonUsBackslash, K::International1, K::International3,
];

/// The names of `WRITING`, from what the layout prints on them. First the keys
/// whose sign can be shown, then the others: the US one, if no key has that, or a
/// word.
/// (A key that waits for a letter, an accent: SDL gives the accent itself on
/// Windows and macOS, on Linux the US keyboard's sign there.)
fn writing_names(printed: &[Option<char>], has: &dyn Fn(char) -> bool) -> Vec<String> {
    let shown = |c: char| !c.is_whitespace() && !c.is_control() && has(c);
    let mut names: Vec<String> = vec![String::new(); WRITING.len()];
    for i in 0..WRITING.len() {
        let Some(c) = printed.get(i).copied().flatten() else { continue };
        let c = alone(c);
        // The capital, as keycaps have it, or the letter itself if another key
        // has that (Turkish i).
        let mut upper = c.to_uppercase();
        let capital = upper.next().filter(|_| upper.next().is_none());
        let name = capital.into_iter().chain([c]).filter(|&c| shown(c)).map(String::from).find(|n| !names.contains(n));
        names[i] = name.unwrap_or_default();
    }
    for i in 0..WRITING.len() {
        if names[i].is_empty() {
            let us = WRITING[i].name();
            let one = us.chars().count() == 1 && us.chars().all(shown) && !names.iter().any(|n| n == us);
            names[i] = if one { us.into() } else { word(WRITING[i]) };
        }
    }
    names
}

/// A writing key without a sign of its own.
fn word(k: K) -> String {
    match k {
        K::NonUsBackslash => "ISO key",
        K::NonUsHash => "Hash",
        K::International1 => "Int 1",
        K::International3 => "Int 3",
        K::Minus => "Minus",
        K::Equals => "Equals",
        K::LeftBracket => "L Bracket",
        K::RightBracket => "R Bracket",
        K::Backslash => "Backslash",
        K::Semicolon => "Semicolon",
        K::Apostrophe => "Quote",
        K::Grave => "Grave",
        K::Comma => "Comma",
        K::Period => "Period",
        K::Slash => "Slash",
        k => return format!("Key {}", k.name()),
    }
    .into()
}

/// The keyboard is a Mac's: its Backspace says "delete", its Enter "return". (RED_MAC_KEYS=1: tests.)
pub fn mac_keys() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| cfg!(target_os = "macos") || std::env::var_os("RED_MAC_KEYS").is_some())
}

/// RED_KEYS: the layout's letter on a US key.
pub fn test_letter(k: K) -> Option<char> {
    static KEYS: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let list = KEYS.get_or_init(|| std::env::var("RED_KEYS").ok()).as_ref()?;
    // (The "=" key's own entry: "==+".)
    let entry = |e: &'static str| e.char_indices().skip(1).find(|c| c.1 == '=').map(|(i, _)| (&e[..i], &e[i + 1..]));
    list.split(',').filter_map(entry).find(|e| e.0 == k.name())?.1.chars().next()
}

/// A key that writes nothing: SDL's name, or a shorter one.
fn named(k: K, mac: bool) -> String {
    match k {
        K::Return if mac => "return",
        K::Return => "Enter",
        K::Escape => "Esc",
        // (Never "Del": that is the other one's elsewhere.)
        K::Backspace if mac => "delete",
        K::Delete if mac => "fwd delete",
        K::Backspace => "Bksp",
        K::Delete => "Del",
        K::Insert => "Ins",
        K::PageUp => "PgUp",
        K::PageDown => "PgDn",
        K::LShift => "L Shift",
        K::RShift => "R Shift",
        K::LCtrl => "L Ctrl",
        K::RCtrl => "R Ctrl",
        K::ScrollLock => "ScrLk",
        K::NumLockClear => "NumLk",
        K::Application => "Menu",
        K::Menu => "Menu 2",
        k => return long(k.name()),
    }
    .into()
}

/// SDL's longer names, and those with signs the font lacks.
fn long(name: &str) -> String {
    if let Some(pad) = name.strip_prefix("Keypad ") {
        let pad = match pad {
            "<" => "Less",
            ">" => "More",
            "^" => "Power",
            "{" => "Open",
            "}" => "Close",
            "|" => "Or",
            "||" => "Or 2",
            "= (AS400)" => "= 2",
            "Backspace" => "Bksp",
            "MemStore" => "MS",
            "MemRecall" => "MR",
            "MemClear" => "MC",
            "MemAdd" => "M+",
            "MemSubtract" => "M-",
            "MemMultiply" => "M*",
            "MemDivide" => "M/",
            "ClearEntry" => "CE",
            "Hexadecimal" => "Hex",
            "Decimal" => "Dec",
            "Binary" => "Bin",
            "Octal" => "Oct",
            p => p,
        };
        return format!("Num {pad}");
    }
    for (long, short) in [("International ", "Int "), ("Language ", "Lang "), ("AC ", "Web ")] {
        if let Some(n) = name.strip_prefix(long) {
            let n = match n {
                "Properties" => "Info",
                "Bookmarks" => "Marks",
                "Forward" => "Fwd",
                n => n,
            };
            return format!("{short}{n}");
        }
    }
    match name {
        "Clear / Again" => "Clear 2",
        "ThousandsSeparator" => "Thousands",
        "DecimalSeparator" => "Decimal",
        "CurrencyUnit" => "Currency",
        "CurrencySubUnit" => "Cents",
        "ChannelUp" => "Chan Up",
        "ChannelDown" => "Chan Down",
        n => n,
    }
    .into()
}

/// A name with only what the font has, as much of it as a cap takes. (For names
/// none of the above knows.)
fn fit(name: &str, has: &dyn Fn(char) -> bool, wide: impl Fn(&str) -> f32) -> String {
    let mut name: String = name.chars().filter(|&c| has(c)).collect();
    while name.chars().count() > 1 && wide(&name) > CAP_MAX {
        name.pop();
    }
    match name.trim_end() {
        "" => "Key".into(),
        n => n.into(),
    }
}

/// Both places of an action as its row in the keyboard's list has them: "Shift"
/// for the two of them.
pub fn both(places: [Option<Bind>; 2]) -> Vec<Glyph> {
    let shifts = [Some(Bind::Key(K::LShift)), Some(Bind::Key(K::RShift))];
    if places == shifts || places == [shifts[1], shifts[0]] {
        return vec![Glyph::key("Shift")];
    }
    places.into_iter().flatten().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_names() {
        assert_eq!((key_name(K::LShift).as_str(), key_name(K::Kp5).as_str(), key_name(K::PageDown).as_str()), ("L Shift", "Num 5", "PgDn"));
        assert_eq!(key_name(K::KpEnter), "Num Enter");
        assert_eq!((key_name(K::W).as_str(), key_name(K::F1).as_str(), key_name(K::Tab).as_str()), ("W", "F1", "Tab"));
        assert_eq!(key(K::Left), Glyph::ArrowKey(Dir::Left));
    }

    /// The keys in the order of a layout's rows below: under Esc, then the letters'
    /// three rows, then the one beside the left Shift.
    const ROWS: [&[K]; 5] = [
        &[K::Grave, K::_1, K::_2, K::_3, K::_4, K::_5, K::_6, K::_7, K::_8, K::_9, K::_0, K::Minus, K::Equals],
        &[K::Q, K::W, K::E, K::R, K::T, K::Y, K::U, K::I, K::O, K::P, K::LeftBracket, K::RightBracket, K::Backslash],
        &[K::A, K::S, K::D, K::F, K::G, K::H, K::J, K::K, K::L, K::Semicolon, K::Apostrophe],
        &[K::Z, K::X, K::C, K::V, K::B, K::N, K::M, K::Comma, K::Period, K::Slash],
        &[K::NonUsBackslash],
    ];

    fn printed(rows: [&str; 5]) -> Vec<Option<char>> {
        let mut v = vec![None; WRITING.len()];
        for (keys, row) in ROWS.iter().zip(rows) {
            for (k, c) in keys.iter().zip(row.chars()) {
                v[WRITING.iter().position(|w| w == k).unwrap()] = Some(c).filter(|&c| c != '\0');
            }
        }
        v
    }

    const LATIN_AMERICAN: [&str; 5] = ["|1234567890'¿", "qwertyuiop´+}", "asdfghjklñ{", "zxcvbnm,.-", "<"];

    fn name_in(rows: [&str; 5], k: K) -> String {
        writing_names(&printed(rows), &has)[WRITING.iter().position(|&w| w == k).unwrap()].clone()
    }

    /// Every key that can be chosen, on many layouts: its cap has a name, all of
    /// it in the font, it fits, and no other key has the same.
    #[test]
    fn every_key_can_be_read() {
        let layouts: [(&str, [&str; 5]); 21] = [
            ("US", ["`1234567890-=", "qwertyuiop[]\\", "asdfghjkl;'", "zxcvbnm,./", "\\"]),
            ("UK", ["`1234567890-=", "qwertyuiop[]#", "asdfghjkl;'", "zxcvbnm,./", "\\"]),
            ("UK, Mac", ["§1234567890-=", "qwertyuiop[]\\", "asdfghjkl;'", "zxcvbnm,./", "`"]),
            ("Latin American", LATIN_AMERICAN),
            // (Dead keys: Linux.)
            ("Latin American, Linux", ["|1234567890'¿", "qwertyuiop[+}", "asdfghjklñ{", "zxcvbnm,.-", "<"]),
            ("Spanish", ["º1234567890'¡", "qwertyuiop`+ç", "asdfghjklñ´", "zxcvbnm,.-", "<"]),
            ("French", ["²&é\"'(-è_çà)=", "azertyuiop^$*", "qsdfghjklmù", "wxcvbn,;:!", "<"]),
            ("French, digits", ["²1234567890)=", "azertyuiop\u{302}$*", "qsdfghjklmù", "wxcvbn,;:!", "<"]),
            ("French, Mac", ["@&é\"'(§è!çà)-", "azertyuiop^$`", "qsdfghjklmù", "wxcvbn,;:=", "<"]),
            ("BEPO", ["$\"«»()@+-/*=%", "bépoè^vdljzwê", "auie,ctsrnm", "àyx.k'qghf", "ç"]),
            ("German", ["^1234567890ß´", "qwertzuiopü+#", "asdfghjklöä", "yxcvbnm,.-", "<"]),
            ("Swiss", ["§1234567890'^", "qwertzuiopü¨$", "asdfghjklöä", "yxcvbnm,.-", "<"]),
            ("Portuguese", ["\\1234567890'«", "qwertyuiop+´~", "asdfghjklçº", "zxcvbnm,.-", "<"]),
            ("Russian", ["ё1234567890-=", "йцукенгшщзхъ\\", "фывапролджэ", "ячсмитьбю.", "/"]),
            ("Czech", [";+ěščřžýáíé=´", "qwertzuiopú)¨", "asdfghjklů§", "yxcvbnm,.-", "\\"]),
            ("Hungarian", ["0123456789öüó", "qwertzuiopőúű", "asdfghjkléá", "yxcvbnm,.-", "í"]),
            ("Turkish", ["\"1234567890*-", "qwertyuıopğü,", "asdfghjklşi", "zxcvbnmöç.", "<"]),
            ("Polish 214", ["˛1234567890+'", "qwertzuiopżśó", "asdfghjklłą", "yxcvbnm,.-", "<"]),
            ("Greek", [";1234567890-=", ";ςερτυθιοπ[]\\", "ασδφγηξκλ΄'", "ζχψωβνμ,./", "<"]),
            ("nothing", ["", "", "", "", ""]),
            ("unknown", ["\u{fffd}\u{fffd}\u{fffd}", "ろろろ\t \u{8}", "", "", ""]),
        ];
        let table = bindings::Table::new(Set::Keyboard);
        let keys: Vec<K> = (0..512).filter_map(K::from_i32).filter(|&k| table.check(Action::Knife, Bind::Key(k)).is_ok() || matches!(k, K::W | K::NonUsHash)).collect();
        assert!(keys.len() > 180);
        for (layout, rows) in layouts {
            let writing = writing_names(&printed(rows), &has);
            for mac in [false, true] {
                let mut seen: std::collections::HashMap<String, K> = std::collections::HashMap::new();
                for &k in &keys {
                    let full = WRITING.iter().position(|&w| w == k).map_or_else(|| named(k, mac), |i| writing[i].clone());
                    let wide = |n: &str| Cap::high(PROMPT).key(n).1;
                    let n = fit(&full, &has, wide);
                    assert_eq!(n, full, "{layout}: {k:?} is cut");
                    assert!(!n.trim().is_empty() && n.chars().all(has), "{layout}: {k:?} {n:?}");
                    assert!(wide(&n) <= CAP_MAX, "{layout}: {k:?} {n:?}");
                    if let Some(o) = seen.insert(n.clone(), k) {
                        panic!("{layout}: {o:?} and {k:?} are both {n:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn letters_and_signs_of_a_layout() {
        let la = |k| name_in(LATIN_AMERICAN, k);
        // The Mac tester's: the accent, the braces, the key beside Shift.
        assert_eq!([K::LeftBracket, K::Backslash, K::Apostrophe, K::NonUsBackslash, K::Minus, K::Semicolon].map(la), ["´", "}", "{", "<", "'", "Ñ"]);
        // Two keys with the same sign, a sign nobody can show, a US sign another key has.
        let us = ["`1234567890-=", "qwertyuiop[]\\", "asdfghjkl;'", "zxcvbnm,./", "\\"];
        assert_eq!([K::Backslash, K::NonUsBackslash].map(|k| name_in(us, k)), ["\\", "ISO key"]);
        assert_eq!(name_in(["ろ1234567890-`", "", "", "", ""], K::Grave), "Grave");
        // Turkish: both i.
        let tr = ["", "qwertyuıop", "asdfghjklşi", "", ""];
        assert_eq!([K::I, K::Apostrophe, K::Semicolon].map(|k| name_in(tr, k)), ["I", "i", "Ş"]);
        // (No capital of its own as one letter.)
        assert_eq!(name_in(["^1234567890ß", "", "", "", ""], K::Minus), "ß");
    }

    #[test]
    fn a_macs_own_key_names() {
        assert_eq!((named(K::Return, true), named(K::Return, false)), ("return".into(), "Enter".into()));
        assert_eq!((named(K::Backspace, true), named(K::Delete, true)), ("delete".into(), "fwd delete".into()));
        assert_eq!((named(K::Backspace, false), named(K::Delete, false)), ("Bksp".into(), "Del".into()));
    }

    #[test]
    fn two_shifts_are_one() {
        assert_eq!(both([Some(Bind::Key(K::RShift)), Some(Bind::Key(K::LShift))]), [Glyph::key("Shift")]);
        assert_eq!(both([Some(Bind::Key(K::LShift)), None]), [Glyph::key("L Shift")]);
        assert_eq!(both([None, None]), []);
    }

    /// With nothing changed every prompt is drawn as in version 1.3.6.
    #[test]
    fn default_prompts_as_ever() {
        let same = |a: Vec<Ui>, b: Vec<Ui>| assert_eq!(format!("{:?}", a.iter().map(shape).collect::<Vec<_>>()), format!("{:?}", b.iter().map(shape).collect::<Vec<_>>()));
        for (a, key, pad) in [
            (Action::Interact, "E", Pad::Face("A")),
            (Action::Reload, "R", Pad::Face("X")),
            (Action::Phone, "Tab", Pad::Face("Y")),
            (Action::Picture, "F1", Pad::View),
            (Action::PrevPage, "Q", Pad::Pill("LB")),
            (Action::NextPage, "E", Pad::Pill("RB")),
            (Action::FloorUp, "+", Pad::Pill("RT")),
            (Action::FloorDown, "-", Pad::Pill("LT")),
        ] {
            for h in [14.0, 16.0, 20.0] {
                for scheme in [Scheme::Keyboard, Scheme::Controller] {
                    // (The pills had one size only.)
                    if matches!(pad, Pad::Pill(_)) && scheme == Scheme::Controller && h != 16.0 {
                        continue;
                    }
                    same(prompt(scheme, a, (100.0, 50.0), h), actions::prompt(scheme, key, pad, (100.0, 50.0), h));
                }
            }
        }
    }

    fn shape(u: &Ui) -> String {
        match u {
            Ui::Rect(r, c) => format!("{r:?} {c:?}"),
            Ui::RoundRect(r, a, b, c) => format!("{r:?} {a} {b:?} {c:?}"),
            Ui::Circle(c, r, k) => format!("{c:?} {r} {k:?}"),
            Ui::Label(p, t, s, c) => format!("{p:?} {t} {s} {c:?}"),
            Ui::Frame(r, c, w) => format!("{r:?} {c:?} {w}"),
            Ui::Poly(p, a, b) => format!("{p:?} {a:?} {b:?}"),
            _ => "?".into(),
        }
    }
}
