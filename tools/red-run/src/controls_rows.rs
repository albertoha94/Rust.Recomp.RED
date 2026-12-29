//! The controls pictures with the player's own buttons (bindings.rs; mocks
//! approved by the user, 2026-12-28). As long as every button is where version
//! 1.3.6 had it the picture is that version's, shape for shape; only "(hold)"
//! goes when the aim is a switch, and the keyboard's letters are the player's.
//!
//! A controller: the same drawing, and a row for each button that does
//! something in play, with its own line from the button. No line crosses
//! another or touches a glyph that isn't its own (`faults`, as the generator
//! checks the approved ones). Words too long for the panel are all shortened
//! together; a row there is no room for goes to the list of buttons the drawing
//! doesn't show.
//!
//! Keyboard and mouse: a list, keys left of the middle, what they do right.

use crate::actions::{self, Device};
use crate::bindings::{self, Action, AimMode, Bind, Dir, Group, Set, Stick, Table, ACTIONS};
use crate::controls;
use crate::controls_art::{self as art, Art, Spots};
use crate::gfx::{label_width, Ui};
use crate::glyphs::{self, Glyph};
use crate::labels::{lang, say};
use crate::palette::{rgba, ACCENT, ACCENT_HI, WHITE};
use crate::window::{Button, Scancode as K};
use std::sync::Mutex;

type P = (f32, f32);

const PROMPT: f32 = 13.0;
const HALF: f32 = PROMPT / 2.0;
const STEP: f32 = 19.0;
/// The upper of the shoulders' two rows.
const TOP: f32 = 80.0;
/// Words and glyphs stay between these, and above the last.
const EDGES: (f32, f32) = (44.0, 436.0);
const LOW: f32 = 306.0;
const SIZE: f32 = 12.0;
/// How tall glyphs are that the generator doesn't have.
const TALL: f32 = 14.0;

/// The picture for a device now.
pub fn picture(p: Option<Device>) -> Vec<Ui> {
    /// What it was made for: device, bindings, language, the names on it.
    type Made = (Option<Device>, u32, usize, String);
    static LAST: Mutex<Option<(Made, Vec<Ui>)>> = Mutex::new(None);
    let b = bindings::now();
    let table = b.of(if p.is_some() { Set::Controller } else { Set::Keyboard });
    let names = ACTIONS.map(|a| format!("{:?}{:?}", table.places(a).map(|b| b.map(glyphs::of)), table.places(a).into_iter().flatten().any(|b| actions::reaches(b, Group::Play)))).concat();
    let made = (p, bindings::version(), lang(), names);
    let mut last = LAST.lock().unwrap();
    if let Some((_, ui)) = last.as_ref().filter(|l| l.0 == made) {
        return ui.clone();
    }
    let ui = make(p, table);
    *last = Some((made, ui.clone()));
    ui
}

/// Every button of play is where it always was.
fn as_ever(t: &Table) -> bool {
    let d = Table::new(t.set());
    t.stick() == d.stick() && ACTIONS.into_iter().filter(|a| a.group() == Group::Play).all(|a| t.places(a) == d.places(a))
}

fn make(p: Option<Device>, t: &Table) -> Vec<Ui> {
    match p {
        _ if as_ever(t) => approved(p, t).unwrap_or_else(|| list(t)),
        None => list(t),
        Some(d) => {
            let plan = best(d, t);
            plan.ui(d)
        }
    }
}

/// The approved picture. None: a letter's key has a name too long for its cap.
fn approved(p: Option<Device>, t: &Table) -> Option<Vec<Ui>> {
    let toggle = t.aim_mode() == AimMode::Toggle;
    let letters = |keys: &[K]| {
        let names: Vec<String> = keys.iter().map(|&k| glyphs::key_name(k)).collect();
        names.iter().all(|n| n.chars().count() == 1).then(|| names.concat())
    };
    let mut out = Vec::new();
    for s in controls::picture(p) {
        let words = |now: &str| match s {
            Art::T(_, at, w, size, c, align) => controls::word(now, *at, *w, *size, *c, *align),
            _ => unreachable!(),
        };
        let Art::T(text, ..) = s else {
            out.extend(controls::draw(std::slice::from_ref(s), (0.0, 0.0), 1.0));
            continue;
        };
        out.push(match (*text, p) {
            ("Aim (hold)" | "Aim (hold L2)", _) if toggle => words(say("Aim")),
            ("Q", None) => words(&letters(&[K::Q])?),
            ("W", None) => words(&letters(&[K::W])?),
            ("E", None) => words(&letters(&[K::E])?),
            ("R", None) => words(&letters(&[K::R])?),
            ("A", None) => words(&letters(&[K::A])?),
            ("S", None) => words(&letters(&[K::S])?),
            ("D", None) => words(&letters(&[K::D])?),
            ("F", None) => words(&letters(&[K::F])?),
            ("AD", None) => words(&letters(&[K::A, K::D])?),
            ("WS", None) => words(&letters(&[K::W, K::S])?),
            (text, _) => words(say(text)),
        });
    }
    Some(out)
}

// ---------------------------------------------------------------- controllers

/// A button as the drawings and the rows name it: X and Y are places, A and B
/// what is printed on them.
fn id(b: Bind) -> Option<&'static str> {
    use Button::*;
    Some(match b {
        Bind::LeftTrigger => "LT",
        Bind::RightTrigger => "RT",
        Bind::OtherStick(d) => ["sU", "sD", "sL", "sR"][d as usize],
        Bind::Button(b) => match b {
            LeftShoulder => "LB",
            RightShoulder => "RB",
            Back => "View",
            DPadUp => "dU",
            DPadDown => "dD",
            DPadLeft => "dL",
            DPadRight => "dR",
            A => "A",
            B => "B",
            X => "X",
            Y => "Y",
            LeftStick => "L3",
            RightStick => "R3",
            Touchpad => "touch",
            b => match glyphs::of(Bind::Button(b)) {
                Glyph::Pill(n) => n,
                _ => return None,
            },
        },
        _ => return None,
    })
}

const ARMS: [&str; 4] = ["dU", "dD", "dL", "dR"];
const TILTS: [&str; 4] = ["sU", "sD", "sL", "sR"];

/// A row: its button (empty: words only), the words in English and as shown.
#[derive(Clone, Debug)]
struct Row {
    id: &'static str,
    words: String,
    at: P,
    left: bool,
}

/// A button's line, from its row to the drawing. `end`: it ends on the
/// drawing, with a dot.
#[derive(Clone, Debug)]
struct Line {
    of: &'static str,
    points: Vec<P>,
    end: bool,
    /// The drawing's button (and the glyphs) it may touch.
    own: Vec<&'static str>,
}

struct Plan {
    spots: &'static Spots,
    rows: Vec<Row>,
    lines: Vec<Line>,
    /// The drawing's round buttons: name, centre, radius.
    buttons: Vec<(&'static str, P, f32)>,
}

fn words(a: Action, t: &Table) -> &'static str {
    match a {
        Action::Aim if t.aim_mode() == AimMode::Toggle => "Aim",
        Action::Aim => "Aim (hold)",
        Action::Fire => "While aiming - Fire/Slash",
        Action::Interact => "Interact",
        Action::Knife => "Use knife",
        Action::Reload => "Reload",
        Action::Phone => "Phone",
        Action::TurnAround => "Turn around",
        Action::StepForward => "Aiming - Step forward",
        Action::DodgeLeft => "Aiming - Dodge left",
        Action::DodgeRight => "Aiming - Dodge right",
        Action::Picture => "Controls",
        _ => "Move / aim",
    }
}

fn shorter(words: &'static str) -> &'static str {
    match words {
        "While aiming - Fire/Slash" => "Fire / slash",
        "Aiming - Step forward" => "Step forward",
        "Aiming - Dodge left" => "Dodge left",
        "Aiming - Dodge right" => "Dodge right",
        "Aiming - Dodge" => "Dodge",
        "Aiming - Step fwd / back" => "Step fwd / back",
        w => w,
    }
}

/// What each button does: name and words, in the order of the rows.
fn does(d: Device, t: &Table) -> Vec<(&'static str, &'static str)> {
    let mut all = Vec::new();
    for a in ACTIONS.into_iter().filter(|a| a.group() == Group::Play && a.is_on(Set::Controller)) {
        for (place, b) in t.places(a).into_iter().enumerate() {
            // (Start always opens the phone: not on the picture, as ever.)
            let Some(b) = b.filter(|&b| !a.locked(place) && actions::reaches(b, Group::Play)) else { continue };
            if let Some(i) = id(b) {
                all.push((i, words(a, t)));
            }
        }
    }
    all.push((if t.stick() == Stick::Left { "LS" } else { "RS" }, "Move / aim"));
    // The D-pad's three rows while it does what it always did.
    let at = |i: &str| all.iter().find(|r| r.0 == i).map(|r| r.1);
    if ARMS.map(at) == [Action::StepForward, Action::TurnAround, Action::DodgeLeft, Action::DodgeRight].map(|a| Some(words(a, t))) {
        all.retain(|r| !ARMS.contains(&r.0));
        all.extend([("turn", "Turn around"), ("dodges", "Aiming - Dodge"), ("steps", "Aiming - Step fwd / back")]);
    }
    let order = ["LT", "LB", "RT", "RB", "View", "A", "B", "X", "Y", "LS", "RS", "turn", "dodges", "steps", "dU", "dD", "dL", "dR", "sU", "sD", "sL", "sR", "touch", "L3", "R3", "L4", "L5", "R4", "R5", "P1", "P2", "P3", "P4"];
    all.sort_by_key(|r| order.iter().position(|o| *o == r.0));
    // The right trackpad aims while Aim is on.
    if d == Device::Deck && t.prompt(Action::Aim).is_some() {
        all.push(("TP", if t.aim_mode() == AimMode::Toggle { "Aim" } else { "Aim (hold {})" }));
    }
    all
}

/// The button Aim is on, as words.
fn aim_name(t: &Table) -> String {
    t.prompt(Action::Aim).map_or(String::new(), |b| crate::tutorial::button_words(b))
}

/// The plan with the fewest faults: all the words, then all of them short, then
/// with rows moved to the list.
fn best(d: Device, t: &Table) -> Plan {
    let all = does(d, t);
    let aim = aim_name(t);
    let make = |short: bool, aside: &[&str]| {
        let rows: Vec<(&'static str, String)> = all.iter().map(|&(i, w)| (i, say(if short { shorter(w) } else { w }).replace("{}", &aim))).collect();
        plan(d, &rows, aside)
    };
    let full = make(false, &[]);
    if full.faults().is_empty() {
        return full;
    }
    let mut aside: Vec<&'static str> = Vec::new();
    let mut now = make(true, &[]);
    loop {
        let faults = now.faults();
        if faults.is_empty() {
            return now;
        }
        let tried = faults.iter().flat_map(|f| f.1).filter(|i| !i.is_empty() && !aside.contains(i) && now.lines.iter().any(|l| l.of == *i)).map(|i| {
            let more: Vec<&str> = aside.iter().copied().chain([i]).collect();
            let p = make(true, &more);
            (p.faults().len(), i, p)
        });
        match tried.min_by_key(|t| t.0) {
            Some((n, i, p)) if n < faults.len() => {
                aside.push(i);
                now = p;
            }
            _ => return now,
        }
    }
}

/// Half a row's glyph.
fn half(id: &str) -> f32 {
    match id {
        "" => 0.0,
        "LT" | "LB" | "RT" | "RB" | "L3" | "R3" | "L4" | "L5" | "R4" | "R5" | "P1" | "P2" | "P3" | "P4" => 10.0,
        "dU" | "dD" | "dL" | "dR" => Glyph::Arm(Dir::Up).w(TALL) / 2.0,
        "sU" | "sD" | "sL" | "sR" => Glyph::Tilt("R", Dir::Up).w(TALL) / 2.0,
        "touch" => Glyph::Touchpad.w(TALL) / 2.0,
        "A" | "B" | "X" | "Y" | "View" | "TP" => HALF,
        _ => HALF + 0.5,
    }
}

impl Row {
    /// Where the words are: left end and width.
    fn words_at(&self) -> (f32, f32) {
        let w = label_width(&self.words, SIZE);
        let h = half(self.id);
        (if self.left { self.at.0 - h - 4.0 - w } else { self.at.0 + h + 4.0 }, w)
    }
}

impl Plan {
    fn row(&mut self, id: &'static str, words: &str, x: f32, y: f32, left: bool) {
        self.rows.push(Row { id, words: words.into(), at: (x, y), left });
    }

    fn line(&mut self, of: &'static str, points: &[P], own: &[&'static str]) {
        self.lines.push(Line { of, points: points.to_vec(), end: true, own: own.iter().copied().chain([of]).collect() });
    }

    /// The list of buttons the drawing doesn't show, or that had no room beside
    /// it: from `y` down, `x` the glyphs' left edge.
    fn list(&mut self, all: &[(&'static str, String)], x: f32, y: f32, step: f32, most: usize) {
        for (i, (g, w)) in fit(all, most).into_iter().enumerate() {
            // (Words alone start where the glyphs do.)
            let x = if g.is_empty() { x - 4.0 } else { x + half(g) };
            self.row(g, &w, x, y + i as f32 * step, false);
        }
    }

    /// What is wrong with it, and the rows it is about.
    fn faults(&self) -> Vec<(String, [&'static str; 2])> {
        let mut bad = Vec::new();
        let (dx, dy) = self.spots.move_by;
        for (i, r) in self.rows.iter().enumerate() {
            let (x, w) = r.words_at();
            let (gx, h) = (r.at.0, half(r.id));
            if x + dx < EDGES.0 || x + w + dx > EDGES.1 || gx - h + dx < EDGES.0 - 2.0 || gx + h + dx > EDGES.1 + 2.0 || r.at.1 + dy > LOW || r.at.1 + dy < 60.0 {
                bad.push((format!("outside: {}", r.words), [r.id; 2]));
            }
            for q in &self.rows[..i] {
                let (x2, w2) = q.words_at();
                let (gx2, h2) = (q.at.0, half(q.id));
                let near = (r.at.1 - q.at.1).abs();
                let on = |a: (f32, f32), b: (f32, f32), room: f32| a.0 < b.1 + room && b.0 < a.1 + room;
                let (a, b, g, k) = ((x, x + w), (x2, x2 + w2), (gx - h, gx + h), (gx2 - h2, gx2 + h2));
                if near < 8.0 && on(a, b, 3.0) || near < 11.0 && (on(a, k, 1.0) || on(b, g, 1.0)) || near < 12.0 && h > 0.0 && h2 > 0.0 && on(g, k, 1.0) {
                    bad.push((format!("over each other: {} {}", r.words, q.words), [r.id, q.id]));
                }
            }
            for l in &self.lines {
                for s in l.points.windows(2) {
                    let ((x0, x1), (y0, y1)) = (order(s[0].0, s[1].0), order(s[0].1, s[1].1));
                    if x0 < x + w + 1.0 && x1 > x - 1.0 && y0 < r.at.1 + 4.4 && y1 > r.at.1 - 4.4 {
                        bad.push((format!("{}'s line through {}", l.of, r.words), [l.of, r.id]));
                    }
                }
            }
        }
        let glyphs = self.rows.iter().filter(|r| !r.id.is_empty()).map(|r| (r.id, r.at, half(r.id)));
        let round: Vec<(&'static str, P, f32)> = glyphs.chain(self.buttons.iter().copied()).collect();
        for (i, l) in self.lines.iter().enumerate() {
            for &(n, c, r) in &round {
                if !l.own.contains(&n) && l.points.windows(2).any(|s| far(c, s[0], s[1]) < r + 0.9) {
                    bad.push((format!("{}'s line touches {n}", l.of), [l.of, if n.starts_with("on ") { l.of } else { n }]));
                }
            }
            for m in self.lines[..i].iter().filter(|m| m.of != l.of) {
                if l.points.windows(2).any(|a| m.points.windows(2).any(|b| meet(a, b))) {
                    bad.push((format!("{}'s and {}'s lines cross", l.of, m.of), [l.of, m.of]));
                }
            }
        }
        bad
    }

    fn ui(&self, d: Device) -> Vec<Ui> {
        let by = self.spots.move_by;
        let mut ui = controls::draw(&controls::picture(Some(d))[..self.spots.drawn], (0.0, 0.0), 1.0);
        const T: f32 = 0.7;
        for l in &self.lines {
            for s in l.points.windows(2) {
                let ((x0, x1), (y0, y1)) = (order(s[0].0, s[1].0), order(s[0].1, s[1].1));
                let across = y1 - y0 < 0.01;
                let r = if across { [x0 - T / 2.0, y0 - T / 2.0, x1 - x0 + T, T] } else { [x0 - T / 2.0, y0 - T / 2.0, T, y1 - y0 + T] };
                ui.push(Ui::Rect([r[0] + by.0, r[1] + by.1, r[2], r[3]], rgba(ACCENT, 0.95)));
            }
            if let Some(e) = l.points.last().filter(|_| l.end) {
                ui.push(Ui::Circle((e.0 + by.0, e.1 + by.1), 1.3, rgba(ACCENT_HI, 1.0)));
            }
        }
        for r in &self.rows {
            let c = (r.at.0 + by.0, r.at.1 + by.1);
            glyph(&mut ui, d, r.id, c);
            ui.push(Ui::Label((r.words_at().0 + by.0, c.1), r.words.clone(), SIZE, if r.id.is_empty() { rgba(ACCENT_HI, 1.0) } else { rgba(WHITE, 1.0) }));
        }
        ui
    }
}

fn order(a: f32, b: f32) -> (f32, f32) {
    (a.min(b), a.max(b))
}

/// How far `p` is from the piece of line `a` to `b`.
fn far(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let q = dx * dx + dy * dy;
    let k = if q > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / q).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - k * dx).hypot(p.1 - a.1 - k * dy)
}

/// Two straight pieces cross or touch.
fn meet(a: &[P], b: &[P]) -> bool {
    const E: f32 = 0.6;
    let ((ax0, ax1), (ay0, ay1)) = (order(a[0].0, a[1].0), order(a[0].1, a[1].1));
    let ((bx0, bx1), (by0, by1)) = (order(b[0].0, b[1].0), order(b[0].1, b[1].1));
    ax0 < bx1 + E && bx0 < ax1 + E && ay0 < by1 + E && by0 < ay1 + E
}

/// The rows, or one less and the line that says there is more.
fn fit(all: &[(&'static str, String)], most: usize) -> Vec<(&'static str, String)> {
    let mut v = all.to_vec();
    if v.len() > most {
        v.truncate(most.saturating_sub(1));
        v.push(("", say("More: Recomp settings").into()));
    }
    v
}

fn glyph(ui: &mut Vec<Ui>, d: Device, id: &str, c: P) {
    if id.is_empty() {
        return;
    }
    let way = |of: &[&str; 4]| of.iter().position(|a| *a == id).map(|i| [Dir::Up, Dir::Down, Dir::Left, Dir::Right][i]);
    let own = if let Some(w) = way(&ARMS) {
        Some(Glyph::Arm(w))
    } else if let Some(w) = way(&TILTS) {
        Some(Glyph::Tilt(glyphs::other_stick(), w))
    } else {
        (id == "touch").then_some(Glyph::Touchpad)
    };
    if let Some(g) = own {
        return g.draw(ui, c, TALL);
    }
    // In play X and Y are places: a Switch controller has Y at the left.
    let id = match id {
        "X" if d == Device::Switch => "Y",
        "Y" if d == Device::Switch => "X",
        i => i,
    };
    let of = [Device::Xbox, Device::Ps5, Device::Switch, Device::Deck].iter().position(|&x| x == d).map_or("", |i| ["xbox ", "ps5 ", "switch ", "deck "][i]);
    if let Some((_, shapes)) = art::ROW_GLYPHS.iter().find(|g| g.0 == id || g.0.strip_prefix(of) == Some(id)) {
        ui.extend(controls::draw(shapes, c, 1.0));
    }
}

fn plan(d: Device, rows: &[(&'static str, String)], aside: &[&str]) -> Plan {
    match d {
        Device::Xbox => pad(d, &art::XBOX_SPOTS, rows, aside),
        Device::Ps5 => pad(d, &art::PS5_SPOTS, rows, aside),
        Device::Switch => pad(d, &art::SWITCH_SPOTS, rows, aside),
        Device::Deck => deck(&art::DECK_SPOTS, rows, aside),
    }
}

/// Xbox, PS5, Switch.
fn pad(d: Device, s: &'static Spots, rows: &[(&'static str, String)], aside: &[&str]) -> Plan {
    let at = |i: &str| rows.iter().find(|r| r.0 == i && !aside.contains(&i)).map(|r| r.1.as_str());
    let [top, right, bottom, left] = s.face;
    let r = s.face_r;
    let buttons = vec![("on top", top, r), ("on right", right, r), ("on bottom", bottom, r), ("on left", left, r), ("on stick", s.rs, s.rs_r)];
    let mut p = Plan { spots: s, rows: Vec::new(), lines: Vec::new(), buttons };
    let (sw, ps5) = (d == Device::Switch, d == Device::Ps5);
    let by = |x: f32, p: f32, n: f32| if sw { n } else if ps5 { p } else { x };
    // The shoulders: the trigger's line leaves its pill towards the middle, the
    // bumper's goes straight down.
    let bx = (s.lt.0.min(s.lb.0) - 9.0).max(140.0);
    let gx = (s.rt.0.max(s.rb.0) + 9.0).min(340.0);
    let rt_top = (480.0 - s.lt_top.0, s.lt_top.1);
    if let Some(w) = at("LT") {
        p.row("LT", w, bx, TOP, true);
        p.line("LT", &[(bx + 10.0, TOP), (s.lt_top.0, TOP), s.lt_top], &[]);
    }
    if let Some(w) = at("LB") {
        p.row("LB", w, bx, TOP + STEP, true);
        p.line("LB", &[(bx, TOP + STEP + 6.0), (bx, s.lb.1), s.lb], &[]);
    }
    if let Some(w) = at("RB") {
        if let Some(w) = at("RT") {
            p.row("RT", w, gx, TOP, false);
            p.line("RT", &[(gx - 10.0, TOP), (rt_top.0, TOP), rt_top], &[]);
        }
        p.row("RB", w, gx, TOP + STEP, false);
        p.line("RB", &[(gx, TOP + STEP + 6.0), (gx, s.rb.1), s.rb], &[]);
    } else if let Some(w) = at("RT") {
        let g = (s.rt.0 + 9.0).min(310.0);
        p.row("RT", w, g, TOP, false);
        p.line("RT", &[(g, TOP + 6.0), (g, s.rt.1), s.rt], &[]);
    }
    if let Some(w) = at("View") {
        let y = if at("RB").is_some() { TOP - 17.5 } else { TOP + STEP };
        p.row("View", w, s.view.0, y, false);
        p.line("View", &[(s.view.0, y + HALF), s.view], &[]);
    }
    let below = s.bot + 15.0;
    if let Some(w) = at("LS") {
        if s.ls_side {
            p.row("LS", w, bx, s.ls.1, true);
            p.line("LS", &[(bx + HALF + 0.5, s.ls.1), s.ls], &[]);
        } else {
            p.row("LS", w, s.ls.0, below, false);
            p.line("LS", &[(s.ls.0, below - HALF - 0.5), s.ls], &[]);
        }
    }
    // The face buttons: each its own line, none crossing.
    let act = if sw { right } else { bottom };
    let mut gf = top.0 + r + by(38.0, 39.0, 44.0);
    let lx = left.0 + by(1.8, 1.0, 1.6);
    let pl = (lx, left.1 + (r * r - (lx - left.0).powi(2)).sqrt());
    if at("B").is_none() {
        // As approved.
        let gl = gf - HALF - 0.5;
        let ya = act.1;
        let yp = if sw { ya - 17.5 } else { top.1 };
        if let Some(w) = at("Y") {
            p.row("Y", w, gf, yp, false);
            if sw {
                p.line("Y", &[(gl, yp), (top.0, yp), (top.0, top.1 - r)], &["on top"]);
            } else {
                p.line("Y", &[(gl, yp), (top.0 + r, yp)], &["on top"]);
            }
        }
        if let Some(w) = at("A") {
            p.row("A", w, gf, ya, false);
            p.line("A", &[(gl, ya), (act.0 + r, ya)], &[if sw { "on right" } else { "on bottom" }]);
        }
        if let Some(w) = at("X") {
            let yr = ya + if sw { 17.5 } else { STEP };
            p.row("X", w, gf, yr, false);
            if ps5 {
                let (yl, xj) = (bottom.1 + r + 3.0, gl - 4.0);
                p.line("X", &[(gl, yr), (xj, yr), (xj, yl), (lx, yl), pl], &["on left"]);
            } else {
                p.line("X", &[(gl, yr), (lx, yr), pl], &["on left"]);
            }
        }
    } else {
        // Four rows: top, right, bottom, left (its line passes under the bottom
        // button).
        const Q: f32 = 16.0;
        gf += by(7.0, 4.0, 4.0);
        let gl = gf - HALF - 0.5;
        let y0 = right.1;
        let (yt, yb, yl) = (y0 - Q, y0 + Q, y0 + 2.0 * Q);
        if let Some(w) = at("Y") {
            p.row("Y", w, gf, yt, false);
            let ty = yt.min(top.1 - r - 3.0);
            if ty < yt - 0.1 {
                p.line("Y", &[(gl, yt), (gl - 3.0, yt), (gl - 3.0, ty), (top.0, ty), (top.0, top.1 - r)], &["on top"]);
            } else {
                p.line("Y", &[(gl, yt), (top.0, yt), (top.0, top.1 - r)], &["on top"]);
            }
        }
        let (rn, bn) = if sw { ("A", "B") } else { ("B", "A") };
        if let Some(w) = at(rn) {
            p.row(rn, w, gf, y0, false);
            p.line(rn, &[(gl, y0), (right.0 + r, y0)], &["on right"]);
        }
        let (under, bx) = (bottom.1 + r + 3.2, bottom.0 + 1.5);
        if let Some(w) = at(bn) {
            p.row(bn, w, gf, yb, false);
            if under > yb + 0.1 {
                p.line(bn, &[(gl, yb), (gl - 3.0, yb), (gl - 3.0, under), (bx, under), (bx, bottom.1 + r)], &["on bottom"]);
            } else {
                p.line(bn, &[(gl, yb), (bx, yb), (bx, bottom.1 + r)], &["on bottom"]);
            }
        }
        if let Some(w) = at("X") {
            let yl = yl.max(under + 3.4);
            p.row("X", w, gf, yl, false);
            if ps5 {
                p.line("X", &[(gl, yl), (gl - 3.0, yl), (gl - 3.0, under + 3.2), (lx, under + 3.2), pl], &["on left"]);
            } else {
                p.line("X", &[(gl, yl), (lx, yl), pl], &["on left"]);
            }
        }
    }
    // The D-pad: its rows in one group, one line.
    let pads: Vec<(&'static str, &str)> = ["turn", "dodges", "steps", "dU", "dD", "dL", "dR"].into_iter().filter_map(|i| Some((i, at(i)?))).collect();
    if !pads.is_empty() {
        let gd = if ps5 { 163.0 } else { 166.0 };
        let edge = gd + HALF + 5.0;
        let step = if pads.len() < 4 { STEP } else { 16.0 };
        let own: Vec<&'static str> = pads.iter().map(|r| r.0).collect();
        for (i, (g, w)) in pads.iter().enumerate() {
            let y = below + i as f32 * step;
            p.row(g, w, gd, y, true);
            p.line("dpad", &[(gd + half(g), y), (edge, y)], &own);
            p.lines.last_mut().unwrap().end = false;
        }
        p.line("dpad", &[(edge, below), (edge, below + (pads.len() - 1) as f32 * step)], &own);
        p.lines.last_mut().unwrap().end = false;
        let to: &[P] = &if !s.dp_below {
            vec![(edge, below), (edge, s.dp.1), s.dp]
        } else if s.dp.0 > edge + 1.0 {
            vec![(edge, below), (s.dp.0, below), s.dp]
        } else {
            vec![(edge, below), (edge, below - 8.0), (s.dp.0, below - 8.0), s.dp]
        };
        p.line("dpad", to, &own);
    }
    // Under the drawing: the right stick, then what the drawing has no part for.
    let mut y = below;
    let mut x = if s.ls_side { s.rs.0 } else { s.ls.0 };
    if !s.ls_side && at("LS").is_some() {
        y += STEP;
    }
    if let Some(w) = at("RS") {
        x = s.rs.0;
        p.row("RS", w, x, below, false);
        p.line("RS", &[(x, below - HALF - 0.5), (x, s.rs.1 + s.rs_r)], &["on stick"]);
        y = below + STEP;
    }
    let more = rest(rows, aside);
    let room = LOW - s.move_by.1 - y;
    let step = [if more.len() > 2 { 16.0 } else { STEP }, 14.6].into_iter().find(|&t| more.len().saturating_sub(1) as f32 * t <= room).unwrap_or(14.6);
    p.list(&more, x - HALF, y, step, (room / step) as usize + 1);
    p
}

/// The rows without a place at the drawing.
fn rest(rows: &[(&'static str, String)], aside: &[&str]) -> Vec<(&'static str, String)> {
    let shown = ["LT", "LB", "RT", "RB", "View", "A", "B", "X", "Y", "LS", "RS", "TP", "turn", "dodges", "steps", "dU", "dD", "dL", "dR"];
    rows.iter().filter(|r| !shown.contains(&r.0) || aside.contains(&r.0)).cloned().collect()
}

/// Steam Deck: rows above and below the drawing, which is as wide as the panel;
/// the buttons the front doesn't show are a list on its screen.
fn deck(s: &'static Spots, rows: &[(&'static str, String)], aside: &[&str]) -> Plan {
    let at = |i: &str| rows.iter().find(|r| r.0 == i && !aside.contains(&i)).map(|r| r.1.as_str());
    let buttons = ["on top", "on right", "on bottom", "on left"].into_iter().zip(s.face).map(|(n, c)| (n, c, s.face_r)).collect();
    let mut p = Plan { spots: s, rows: Vec::new(), lines: Vec::new(), buttons };
    if let Some(w) = at("LB") {
        p.row("LB", w, 54.0, 70.0, false);
        p.line("LB", &[(54.0, 76.0), (54.0, s.lb.1), s.lb], &[]);
    }
    if let Some(w) = at("LT") {
        p.row("LT", w, s.lt.0, 89.0, false);
        p.line("LT", &[(s.lt.0, 95.0), s.lt], &[]);
    }
    if let Some(w) = at("View") {
        let (x, turn) = s.lt_top;
        p.row("View", w, x, 70.0, false);
        p.line("View", &[(x, 70.0 + HALF), (x, turn), (s.view.0, turn), s.view], &[]);
    }
    let mut hy = 89.0;
    if let Some(w) = at("RB") {
        const X: f32 = 418.0;
        p.row("RB", w, X, 70.0, true);
        p.line("RB", &[(X, 76.0), (X, s.rb.1), s.rb], &[]);
        if let Some(w) = at("RT") {
            p.row("RT", w, s.rt.0, 89.0, true);
            p.line("RT", &[(s.rt.0, 95.0), s.rt], &[]);
            hy = 108.0;
        }
    } else if let Some(w) = at("RT") {
        p.row("RT", w, s.rt.0, 70.0, true);
        p.line("RT", &[(s.rt.0, 76.0), s.rt], &[]);
    }
    let [y_, b_, a_, x_] = s.face;
    if let Some(w) = at("Y") {
        let (x, turn) = (372.0, 137.3);
        p.row("Y", w, x, hy, true);
        p.line("Y", &[(x, hy + HALF + 0.5), (x, turn), (y_.0, turn), (y_.0, y_.1 - s.face_r)], &["on top"]);
    }
    let below = 238.0;
    if let Some(w) = at("LS") {
        p.row("LS", w, s.ls.0, below, false);
        p.line("LS", &[(s.ls.0, below - HALF - 0.5), s.ls], &[]);
    }
    if let Some(w) = at("TP") {
        p.row("TP", w, s.rs.0, below, true);
        p.line("TP", &[(s.rs.0, below - HALF), s.rs], &[]);
    }
    let mut y = below + STEP;
    for (i, c, on) in [("X", x_, "on left"), ("A", a_, "on bottom"), ("B", b_, "on right")] {
        if let Some(w) = at(i) {
            p.row(i, w, c.0, y, true);
            // (3.4 where the button's own size is 3.1.)
            p.line(i, &[(c.0, y - HALF - 0.5), (c.0, c.1 + s.face_r / 3.1 * 3.4)], &[on]);
            y += STEP;
        }
    }
    let pads: Vec<(&'static str, &str)> = ["turn", "dodges", "steps", "dU", "dD", "dL", "dR"].into_iter().filter_map(|i| Some((i, at(i)?))).collect();
    if !pads.is_empty() {
        let edge = s.dp.0 - HALF - 5.0;
        let many = pads.len() > 3;
        let (step, y1) = if many { (15.0, below + STEP - 2.0) } else { (STEP, below + STEP) };
        let own: Vec<&'static str> = pads.iter().map(|r| r.0).collect();
        for (i, (g, w)) in pads.iter().enumerate() {
            let y = y1 + i as f32 * step;
            p.row(g, w, s.dp.0, y, false);
            p.line("dpad", &[(edge, y), (s.dp.0 - half(g), y)], &own);
            p.lines.last_mut().unwrap().end = false;
        }
        if pads.len() > 1 {
            p.line("dpad", &[(edge, y1), (edge, y1 + (pads.len() - 1) as f32 * step)], &own);
            p.lines.last_mut().unwrap().end = false;
        }
        p.line("dpad", &[(s.dp.0, y1 - half(pads[0].0) - 0.5), s.dp], &own);
    }
    let mut more = rest(rows, aside);
    // (The right stick has no row of its own here.)
    if let Some(w) = at("RS") {
        more.insert(0, ("RS", w.into()));
    }
    let more = fit(&more, 5);
    let n = more.len();
    let w = more.iter().map(|(g, w)| label_width(w, SIZE) + if g.is_empty() { 0.0 } else { 2.0 * half(g) + 4.0 }).fold(0.0, f32::max);
    let step = if n < 5 { 16.0 } else { 15.0 };
    p.list(&more, 240.0 - w / 2.0, s.bot - (n.max(1) - 1) as f32 / 2.0 * step, step, n);
    p
}

// ---------------------------------------------------------------- the keyboard's list

/// A piece of a row of keys.
#[derive(Clone, PartialEq, Debug)]
enum Piece {
    Glyph(Glyph),
    Sign(&'static str),
    None,
}

impl Piece {
    fn w(&self) -> f32 {
        match self {
            Piece::Glyph(g) => g.w(TALL),
            Piece::Sign(s) => label_width(s, SIZE),
            Piece::None => 8.0,
        }
    }
}

fn gap(a: &Piece, b: &Piece) -> f32 {
    if matches!((a, b), (Piece::Sign(_), _) | (_, Piece::Sign(_))) { 3.2 } else { 2.2 }
}

fn width(row: &[Piece]) -> f32 {
    row.iter().map(Piece::w).sum::<f32>() + row.windows(2).map(|p| gap(&p[0], &p[1])).sum::<f32>()
}

/// Both places, with a stroke between them.
fn either(all: Vec<Vec<Piece>>) -> Vec<Piece> {
    let mut v: Vec<Piece> = Vec::new();
    for a in all.into_iter().filter(|a| !a.is_empty()) {
        if !v.is_empty() {
            v.push(Piece::Sign("/"));
        }
        v.extend(a);
    }
    if v.is_empty() { vec![Piece::None] } else { v }
}

/// The list's rows: keys, and what they do.
fn key_rows(t: &Table) -> Vec<(Vec<Piece>, &'static str)> {
    use Action::*;
    let one = |g: Glyph| vec![Piece::Glyph(g)];
    let of = |b: Bind| one(glyphs::of(b));
    let keys = |a: Action| either(glyphs::both(t.places(a)).into_iter().filter(|g| *g != Glyph::Dash).map(one).collect());
    let moves = [MoveForward, MoveLeft, MoveBack, MoveRight].map(|a| t.places(a).into_iter().flatten().collect::<Vec<_>>());
    let nth = |i: usize| moves.iter().filter_map(|m| m.get(i)).flat_map(|&b| of(b)).collect::<Vec<_>>();
    // With Shift: the move keys' main ones, then the action's own.
    let hold = glyphs::both(t.places(StepHold)).into_iter().next().filter(|g| *g != Glyph::Dash);
    let step = |with: &[Action], own: &[Action]| {
        let with: Vec<Piece> = with.iter().filter_map(|&a| t.shown(a)).flat_map(of).collect();
        let first = match &hold {
            Some(h) if !with.is_empty() => [one(h.clone()), vec![Piece::Sign("+")], with].concat(),
            _ => Vec::new(),
        };
        either([vec![first], own.iter().flat_map(|&a| t.places(a)).flatten().map(of).collect()].concat())
    };
    vec![
        (either(vec![nth(0), nth(1)]), "Move / aim"),
        (keys(Aim), words(Aim, t)),
        (one(Glyph::MouseMove), "While aiming - Aim"),
        (keys(Fire), "Fire / slash"),
        (keys(Interact), "Interact"),
        (keys(Knife), "Use knife"),
        (keys(Reload), "Reload"),
        (keys(Phone), "Phone"),
        (keys(Picture), "Controls"),
        (step(&[MoveBack], &[TurnAround]), "Turn around"),
        (step(&[MoveLeft, MoveRight], &[DodgeLeft, DodgeRight]), "Aiming - Dodge"),
        (step(&[MoveForward, MoveBack], &[StepForward]), "Aiming - Step"),
    ]
}

const WIDEST: f32 = 380.0;
const BETWEEN: f32 = 14.0;
const NAMES: f32 = 13.0;

fn list(t: &Table) -> Vec<Ui> {
    let mut rows = key_rows(t);
    let names = rows.iter().map(|r| label_width(say(r.1), NAMES)).fold(0.0, f32::max);
    let room = WIDEST - BETWEEN - names;
    for (r, _) in &mut rows {
        // Too many long names: the last choice goes (the page has them all).
        while width(r) > room {
            match r.iter().rposition(|p| *p == Piece::Sign("/")) {
                Some(i) => r.truncate(i),
                None => break,
            }
        }
    }
    let keys = rows.iter().map(|r| width(&r.0)).fold(0.0, f32::max);
    let x0 = 240.0 - (keys + BETWEEN + names) / 2.0;
    let middle = x0 + keys;
    let y0 = 62.0 + (306.0 - 62.0) / 2.0 - STEP * 5.5;
    // The panel and its title.
    let panel = controls::picture(None);
    let end = panel.iter().position(|s| matches!(s, Art::T(..))).map_or(0, |i| i + 1);
    let mut ui = controls::draw(&panel[..end], (0.0, 0.0), 1.0);
    for (i, (r, name)) in rows.iter().enumerate() {
        let y = y0 + STEP * i as f32;
        if i > 0 {
            ui.push(Ui::Rect([x0 - 6.0, y - 9.7, keys + BETWEEN + names + 12.0, 0.5], [0.455, 0.69, 0.69, 0.28]));
        }
        let mut x = middle - width(r);
        for (j, piece) in r.iter().enumerate() {
            if j > 0 {
                x += gap(&r[j - 1], piece);
            }
            match piece {
                Piece::Glyph(g) => g.draw(&mut ui, (x + g.w(TALL) / 2.0, y), TALL),
                Piece::Sign(s) => ui.push(Ui::Label((x, y), s.to_string(), SIZE, [0.62, 0.74, 0.74, 1.0])),
                Piece::None => ui.push(Ui::Rect([x, y - 0.6, 8.0, 1.2], [0.5, 0.58, 0.58, 1.0])),
            }
            x += piece.w();
        }
        ui.push(Ui::Label((middle + BETWEEN, y), say(name).to_string(), NAMES, rgba(WHITE, 1.0)));
    }
    ui
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::set_lang;
    use std::collections::BTreeMap;

    const DEVICES: [Device; 4] = [Device::Xbox, Device::Ps5, Device::Switch, Device::Deck];

    /// With nothing changed the rows made here are the approved ones, a hair's
    /// breadth apart: the same places for the same words.
    #[test]
    fn default_rows_are_the_approved_ones() {
        for l in 0..5 {
            set_lang(l);
            for d in DEVICES {
                let t = Table::new(Set::Controller);
                let labels = |ui: Vec<Ui>| {
                    let mut v: Vec<(String, P)> = ui.into_iter().filter_map(|u| if let Ui::Label(p, t, ..) = u { Some((t, p)) } else { None }).collect();
                    v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.1.total_cmp(&b.1.1)));
                    v
                };
                let plan = best(d, &t);
                assert!(plan.faults().is_empty(), "{d:?} {l} {:?}", plan.faults());
                let (new, old) = (labels(plan.ui(d)), labels(approved(Some(d), &t).unwrap()));
                assert_eq!(new.len(), old.len(), "{d:?}");
                for (a, b) in new.iter().zip(&old) {
                    let same = a.0 == b.0 && (a.1.0 - b.1.0).abs() < 0.2;
                    // (The trackpad names the trigger of the controller in use.)
                    let same = same || d == Device::Deck && b.0.contains("L2");
                    assert!(same && (a.1.1 - b.1.1).abs() < 0.05, "{d:?} {l} {a:?} {b:?}");
                }
            }
        }
    }

    /// Any set of buttons, in every language: words on the panel and off each
    /// other, no line through anything, and every button that does something is
    /// there (or the line that says there is more).
    #[test]
    fn any_bindings_fit() {
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        use Button::*;
        let mut all: Vec<Bind> = [A, B, X, Y, Back, LeftStick, RightStick, LeftShoulder, RightShoulder, DPadUp, DPadDown, DPadLeft, DPadRight, Paddle1, Paddle2, Paddle3, Paddle4, Touchpad].map(Bind::Button).into();
        all.extend([Bind::LeftTrigger, Bind::RightTrigger]);
        all.extend([Dir::Up, Dir::Down, Dir::Left, Dir::Right].map(Bind::OtherStick));
        let mut found: BTreeMap<String, (usize, String)> = BTreeMap::new();
        actions::set_extras(31);
        for round in 0..4000 {
            let mut t = Table::new(Set::Controller);
            if next(3) == 0 {
                t.choose_stick(Stick::Right);
            }
            if next(2) == 0 {
                t.choose_aim_mode(AimMode::Toggle);
            }
            for _ in 0..next(if round % 2 == 0 { 4 } else { 40 }) {
                let a = ACTIONS[next(ACTIONS.len())];
                if a.group() != Group::Play || !a.is_on(Set::Controller) {
                    continue;
                }
                if next(6) == 0 {
                    t.clear(a, next(2));
                } else {
                    let _ = t.put(a, next(2), all[next(all.len())]);
                }
            }
            set_lang(round % 5);
            for d in DEVICES {
                let p = best(d, &t);
                for (f, _) in p.faults() {
                    let e = found.entry(format!("{d:?} {}", f.split_once(':').map_or(f.as_str(), |f| f.0))).or_insert((0, format!("{} {f} {:?}", round % 5, does(d, &t))));
                    e.0 += 1;
                }
                let full = p.rows.iter().any(|r| r.id.is_empty());
                for (i, w) in does(d, &t).into_iter().filter(|_| !full) {
                    assert!(p.rows.iter().any(|r| r.id == i), "{d:?} {i} {w}");
                }
            }
        }
        assert!(found.is_empty(), "{}", found.iter().map(|(k, v)| format!("{k} x{}: {}", v.0, v.1)).collect::<Vec<_>>().join("\n\n"));
    }

    /// The keyboard's list stays in the panel with any keys, in every language.
    #[test]
    fn any_keys_fit() {
        let mut seed = 3u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) as usize % n
        };
        let mut all: Vec<Bind> = (0..512).filter_map(K::from_i32).map(Bind::Key).collect();
        all.extend([bindings::Mouse::Middle, bindings::Mouse::Side1, bindings::Mouse::Side2].map(Bind::Mouse));
        for round in 0..2000 {
            let mut t = Table::new(Set::Keyboard);
            for _ in 0..next(60) {
                let _ = t.put(ACTIONS[next(ACTIONS.len())], next(2), all[next(all.len())]);
            }
            set_lang(round % 5);
            for u in list(&t) {
                match u {
                    Ui::Label((x, y), t, s, _) => assert!(x >= 44.0 && x + label_width(&t, s) <= 436.0 && y < 306.0, "{t}"),
                    Ui::RoundRect([x, _, w, _], ..) => assert!(x >= 44.0 && x + w <= 436.0),
                    Ui::Frame(..) => panic!("can't fade"),
                    _ => {}
                }
            }
        }
    }
}
