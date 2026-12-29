//! "Controls" (spec docs/design/customize-controls-2026-12-28.md, part 4; mocks
//! approved by the user, 2026-12-28): the page behind Recomp settings where
//! every action gets another button or key. A tab for the controllers and one
//! for keyboard and mouse; each row has a main and a second place. What a
//! change does to the others is bindings.rs's; this file has what a press on
//! the page is for, its places and its drawing. input.rs gives it its input,
//! settings_ui.rs shows it. (The logic is from RE4's port.)
//!
//! The page's own controls are fixed, whatever the player has changed, and
//! Esc and Start always open the phone in play: any set of buttons can be
//! undone from here.

use crate::actions::{device, Act, Confirm, Device, Scheme};
use crate::bindings::{self, Action, AimMode, Bind, Dir, Group, Moved, Refused, Row, Set, Stick, Table};
use crate::gfx::{label_width, Ui};
use crate::glyphs::{self, Glyph};
use crate::labels::{say, size_if, Word};
use crate::palette::{rgba, ACCENT, ACCENT_HI, BODY, INK, WHITE};
use crate::settings_ui::{bell, centred, sides, GAME_WHITE, TEAL, YELLOW};
use crate::window::{Button, Scancode as K};

/// "Press a button": how long it waits (s), and when a trigger or a stick counts
/// as let go and as pressed.
const WAIT: f64 = 5.0;
const TRIGGER_LET_GO: f32 = 0.25;
const TRIGGER_PRESSED: f32 = 0.5;
const STICK_LET_GO: f32 = 0.4;
const STICK_PRESSED: f32 = 0.6;
/// A press that cancels doesn't count for so long after the one that began the
/// wait, unless everything was let go.
const DEAF: f64 = 0.5;

const TABS: [(Set, &str); 2] = [(Set::Controller, "Controller"), (Set::Keyboard, "Keyboard and mouse")];

/// A line of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Entry {
    Row(Row),
    /// "In menus": the box passes it.
    Heading,
    /// "Reset these buttons".
    Reset,
}

fn entries(set: Set) -> Vec<Entry> {
    let mut v: Vec<Entry> = bindings::rows(set).into_iter().map(Entry::Row).collect();
    if let Some(i) = v.iter().position(|e| matches!(e, Entry::Row(Row::Places(a)) if a.group() == Group::Menus)) {
        v.insert(i, Entry::Heading);
    }
    v.push(Entry::Reset);
    v
}

/// What there is to press at a point.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    /// A place: line, column.
    Cell(usize, usize),
    /// Its "x".
    Clear(usize, usize),
    /// A choice: to its left (-1), its right (1), the other one (0).
    Choice(usize, i32),
    /// The round arrow.
    Restore(usize),
    Tab(Set),
    Reset(usize),
}

/// "Press a button" is on.
#[derive(Clone, Copy, Debug)]
struct Wait {
    action: Action,
    place: usize,
    until: f64,
    /// Everything was let go since: the next press counts.
    ready: bool,
    /// A stick is pushed (until it is let go again).
    pushed: bool,
    deaf: f64,
}

/// What was pressed while it waits.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Got {
    Button(Bind),
    /// The stick that moves Leon.
    MovingStick,
    /// It ends whatever is pressed: the time is over, the controller is gone.
    Cancel,
}

/// A piece of the line at the bottom.
#[derive(Clone, PartialEq, Debug)]
enum Bit {
    Text(String),
    Sign(Glyph),
}

/// The input of one pass.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asks {
    /// A step left or right, up or down (-1, 1).
    pub x: i32,
    pub y: i32,
    pub confirm: bool,
    pub clear: bool,
    pub default: bool,
    pub tab: i32,
    pub back: bool,
    /// Lines to scroll (down: positive).
    pub wheel: i32,
    /// The pointer moved here; it is here; a click here.
    pub hover: Option<(f32, f32)>,
    pub pointer: Option<(f32, f32)>,
    pub click: Option<(f32, f32)>,
    /// A controller is connected.
    pub pads: bool,
}

impl Asks {
    /// Several presses in one pass: only the first of these counts, for what the
    /// box was on before it.
    fn one_press(mut self) -> Asks {
        let mut used = self.click.is_some();
        for b in [&mut self.confirm, &mut self.back, &mut self.clear, &mut self.default] {
            *b &= !used;
            used |= *b;
        }
        if used {
            (self.tab, self.x, self.y, self.wheel) = (0, 0, 0, 0);
        }
        self
    }
}

/// What came of it.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Did {
    /// The box moved, or the list, or a choice.
    pub moved: bool,
    /// Something was pressed.
    pub pressed: bool,
    /// Cancelled, or No.
    pub back: bool,
    /// Back to Recomp settings.
    pub close: bool,
    /// What is held must be let go first ("Press a button" began or ended, the
    /// question came or went).
    pub spend: bool,
}

// ------------------------------------------------------------- the places

/// Where things are, at the title and in the phone (landscape points).
struct Style {
    phone: bool,
    tab: f32,
    /// The first line's middle, and how many are in sight.
    first: f32,
    shown: usize,
    name: f32,
    /// The box around a whole line, and the tabs: x of both ends.
    ends: (f32, f32),
    line: (f32, f32),
    /// The names; frames and arrows.
    text: [f32; 3],
    ink: [f32; 3],
}

static TITLE: Style = Style { phone: false, tab: 90.0, first: 124.0, shown: 6, name: 62.0, ends: (54.0, 426.0), line: (62.0, 288.0), text: [0.80, 0.82, 0.82], ink: GAME_WHITE };
static PHONE: Style = Style { phone: true, tab: 62.0, first: 97.0, shown: 7, name: 58.0, ends: (50.0, 430.0), line: (58.0, 290.0), text: [0.66, 0.86, 0.86], ink: TEAL };

const STEP: f32 = 27.0;
/// The two columns' x; a place's size.
const CELL_X: [f32; 2] = [246.0, 334.0];
const CELL: (f32, f32) = (84.0, 20.0);
/// The "x" in a place: its touch area at the right end.
const CLEAR_W: f32 = 20.0;
/// The round arrow, and around it what a click takes.
const RESTORE_X: f32 = 233.0;
const RESTORE_TOUCH: f32 = 11.0;
/// A choice's arrows: from its ends, and their touch area.
const RING: f32 = 8.5;
const RING_TOUCH: f32 = 19.0;
const TAB_H: f32 = 18.0;
const TAB_GAP: f32 = 4.0;
const BAR: (f32, f32) = (433.0, 3.0);
/// The line at the bottom: its letters, signs, and room.
const LINE_TEXT: f32 = 12.0;
const LINE_SIGN: f32 = 13.5;
const LINE_ROOM: f32 = 369.0;
const LINE_STEP: f32 = 15.0;
/// The question.
const ASK: [f32; 4] = [108.0, 104.0, 264.0, 108.0];
const YES: [f32; 4] = [148.0, 172.0, 82.0, 26.0];
const NO: [f32; 4] = [250.0, 172.0, 82.0, 26.0];

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

impl Style {
    fn top(&self) -> f32 {
        self.first - STEP / 2.0
    }

    fn high(&self) -> f32 {
        STEP * self.shown as f32
    }

    fn tab_w(&self) -> f32 {
        (self.ends.1 - self.ends.0 - TAB_GAP) / 2.0
    }

    fn tab_rect(&self, i: usize) -> [f32; 4] {
        [self.ends.0 + i as f32 * (self.tab_w() + TAB_GAP), self.tab, self.tab_w(), TAB_H]
    }

    /// The scroll bar's thumb: its top and height.
    fn thumb(&self, top: usize, n: usize) -> (f32, f32) {
        (self.top() + self.high() * top as f32 / n as f32, self.high() * self.shown as f32 / n as f32)
    }
}

fn cell_rect(cy: f32, c: usize) -> [f32; 4] {
    [CELL_X[c], cy - CELL.1 / 2.0, CELL.0, CELL.1]
}

// --------------------------------------------------------------- the page

pub struct Page {
    phone: bool,
    tab: Set,
    /// The line with the box, and the column it is in or goes back to after a
    /// line without two places.
    at: usize,
    col: usize,
    top: usize,
    /// The scroll bar is held: how far from its thumb's top.
    grip: Option<f32>,
    said: Option<Vec<Bit>>,
    wait: Option<Wait>,
    /// The reset question is up, with the box on Yes.
    ask: Option<bool>,
    /// The pointer is over a place: it shows its "x".
    over: Option<(usize, usize)>,
}

impl Page {
    /// On the tab of the device in use.
    pub fn new(scheme: Scheme, phone: bool) -> Page {
        Page { phone, tab: glyphs::set(scheme), at: 0, col: 0, top: 0, grip: None, said: None, wait: None, ask: None, over: None }
    }

    fn style(&self) -> &'static Style {
        if self.phone { &PHONE } else { &TITLE }
    }

    pub fn tab(&self) -> Set {
        self.tab
    }

    pub fn waits(&self) -> bool {
        self.wait.is_some()
    }

    pub fn asks(&self) -> bool {
        self.ask.is_some()
    }

    fn entry(&self, i: usize) -> Entry {
        entries(self.tab)[i]
    }

    fn row(&self) -> Option<Row> {
        match self.entry(self.at) {
            Entry::Row(r) => Some(r),
            _ => None,
        }
    }

    /// The place with the box: the action, main (0) or second (1).
    fn place(&self) -> Option<(Action, usize)> {
        match self.row()? {
            Row::Places(a) => Some((a, if a.locked(self.col) { 0 } else { self.col })),
            _ => None,
        }
    }

    /// The box can go there.
    fn can(&self, e: Entry) -> bool {
        match e {
            Entry::Row(_) => true,
            Entry::Heading => false,
            Entry::Reset => !bindings::now().of(self.tab).is_default(),
        }
    }

    fn middle(&self, i: usize) -> f32 {
        self.style().first + STEP * (i as f32 - self.top as f32)
    }

    /// The box's rectangle.
    pub fn rect(&self) -> [f32; 4] {
        if let Some(yes) = self.ask {
            return if yes { YES } else { NO };
        }
        let cy = self.middle(self.at);
        match self.place() {
            Some((_, c)) => cell_rect(cy, c),
            None => {
                let (x0, x1) = self.style().ends;
                [x0, cy - 11.5, x1 - x0, 23.0]
            }
        }
    }

    fn part_at(&self, p: (f32, f32)) -> Option<Part> {
        let s = self.style();
        if let Some(i) = (0..2).find(|&i| inside(s.tab_rect(i), p)) {
            return Some(Part::Tab(TABS[i].0));
        }
        if !(s.ends.0..s.ends.1).contains(&p.0) || !(s.top()..s.top() + s.high()).contains(&p.1) {
            return None;
        }
        let i = self.top + ((p.1 - s.top()) / STEP) as usize;
        let all = bindings::now();
        let t = all.of(self.tab);
        let row = match self.entry(i) {
            Entry::Row(row) => row,
            e => return (e == Entry::Reset && self.can(e)).then_some(Part::Reset(i)),
        };
        if (p.0 - RESTORE_X).abs() <= RESTORE_TOUCH && t.changed(row) {
            return Some(Part::Restore(i));
        }
        let (x0, x1) = (CELL_X[0], CELL_X[1] + CELL.0);
        let Row::Places(a) = row else {
            return match p.0 {
                x if x < x0 || x >= x1 => None,
                x if x < x0 + RING_TOUCH => Some(Part::Choice(i, -1)),
                x if x >= x1 - RING_TOUCH => Some(Part::Choice(i, 1)),
                _ => Some(Part::Choice(i, 0)),
            };
        };
        let c = (0..2).find(|&c| (CELL_X[c]..CELL_X[c] + CELL.0).contains(&p.0) && !a.locked(c))?;
        if t.places(a)[c].is_some() && p.0 >= CELL_X[c] + CELL.0 - CLEAR_W {
            return Some(Part::Clear(i, c));
        }
        Some(Part::Cell(i, c))
    }

    /// The box over a part. False: it was there.
    fn go_to(&mut self, part: Part) -> bool {
        let was = (self.at, self.place());
        match part {
            Part::Cell(i, c) | Part::Clear(i, c) => (self.at, self.col) = (i, c),
            Part::Choice(i, _) | Part::Restore(i) | Part::Reset(i) => self.at = i,
            Part::Tab(_) => {}
        }
        let moved = was != (self.at, self.place());
        if moved {
            self.said = None;
        }
        moved
    }

    /// The box a line up or down.
    fn step(&mut self, by: i32) -> bool {
        let list = entries(self.tab);
        let to = if by < 0 { (0..self.at).rev().find(|&i| self.can(list[i])) } else { (self.at + 1..list.len()).find(|&i| self.can(list[i])) };
        let Some(to) = to else { return false };
        self.at = to;
        self.said = None;
        self.show_box();
        true
    }

    /// The list follows the box: with the heading over the first of its rows,
    /// and to the end with the last one the box can go to.
    fn show_box(&mut self) {
        let (list, shown) = (entries(self.tab), self.style().shown);
        let last = list.len() - shown;
        let from = if self.at > 0 && list[self.at - 1] == Entry::Heading { self.at - 1 } else { self.at };
        self.top = self.top.clamp((self.at + 1).saturating_sub(shown), from).min(last);
        if !(self.at + 1..list.len()).any(|i| self.can(list[i])) {
            self.top = last;
        }
    }

    /// The list by `by` lines; the box stays on the page.
    fn scroll(&mut self, by: i32) -> bool {
        let (list, shown) = (entries(self.tab), self.style().shown);
        let was = self.top;
        self.top = (self.top as i32 + by).clamp(0, (list.len() - shown) as i32) as usize;
        let sight = self.top..self.top + shown;
        if !sight.contains(&self.at) {
            let near = |i: &usize| i.abs_diff(self.at);
            if let Some(to) = sight.filter(|&i| self.can(list[i])).min_by_key(near) {
                self.at = to;
                self.said = None;
            }
        }
        self.top != was
    }

    fn choose_tab(&mut self, tab: Set) -> bool {
        if tab == self.tab {
            return false;
        }
        (self.tab, self.at, self.col, self.top) = (tab, 0, 0, 0);
        (self.said, self.grip, self.over) = (None, None, None);
        true
    }

    /// The scroll bar isn't held any more.
    pub fn let_go(&mut self) {
        self.grip = None;
    }

    /// A press on the scroll bar: takes the thumb, or goes a page on.
    fn bar_press(&mut self, p: (f32, f32)) -> bool {
        let s = self.style();
        if !(BAR.0 - 5.0..BAR.0 + BAR.1 + 6.0).contains(&p.0) || !(s.top()..s.top() + s.high()).contains(&p.1) {
            return false;
        }
        let (y, h) = s.thumb(self.top, entries(self.tab).len());
        match p.1 {
            v if v < y => {
                self.scroll(-(s.shown as i32));
            }
            v if v >= y + h => {
                self.scroll(s.shown as i32);
            }
            v => self.grip = Some(v - y),
        }
        true
    }

    /// One pass of the page's input. `now`: the time.
    pub fn input(&mut self, a: &Asks, now: f64) -> Did {
        let a = &a.one_press();
        let mut did = Did::default();
        if self.ask.is_some() {
            self.question(a, now, &mut did);
            return did;
        }
        if let Some(grip) = self.grip {
            if let Some(p) = a.pointer {
                let s = self.style();
                let to = ((p.1 - grip - s.top()) / s.high() * entries(self.tab).len() as f32).round() as i32;
                did.moved |= self.scroll(to - self.top as i32);
            }
            return did;
        }
        let part = a.hover.and_then(|p| self.part_at(p));
        if let Some(part) = part {
            did.moved |= self.go_to(part);
        }
        if a.hover.is_some() {
            self.over = match part {
                Some(Part::Cell(i, c) | Part::Clear(i, c)) => Some((i, c)),
                _ => None,
            };
        }
        // (The keys took over, or the pointer is gone.)
        if a.pointer.is_none() || (a.x, a.y) != (0, 0) {
            self.over = None;
        }
        if a.y != 0 {
            did.moved |= self.step(a.y);
        } else if a.x != 0 {
            did.moved |= self.sideways(a.x, now);
        }
        if a.tab != 0 {
            did.moved |= self.choose_tab(if a.tab < 0 { Set::Controller } else { Set::Keyboard });
        }
        if a.wheel != 0 {
            did.moved |= self.scroll(a.wheel);
            if let Some(part) = a.pointer.and_then(|p| self.part_at(p)) {
                self.go_to(part);
            }
        }
        if let Some(p) = a.click {
            if self.bar_press(p) {
                did.moved = true;
            } else if let Some(part) = self.part_at(p) {
                self.go_to(part);
                self.press(part, a, now, &mut did);
            }
        } else if a.confirm {
            match (self.entry(self.at), self.place()) {
                (Entry::Reset, _) => self.press(Part::Reset(self.at), a, now, &mut did),
                (_, Some((_, c))) => self.press(Part::Cell(self.at, c), a, now, &mut did),
                _ => {}
            }
        } else if a.clear {
            did.pressed |= self.clear(now);
        } else if a.default {
            did.pressed |= self.restore(now);
        } else if a.back {
            (did.back, did.close) = (true, true);
        }
        // (Nothing left to reset.)
        if !self.can(self.entry(self.at)) {
            self.step(-1);
        }
        did
    }

    /// Left or right on the box's line.
    fn sideways(&mut self, x: i32, now: f64) -> bool {
        match self.row() {
            Some(Row::Places(a)) => {
                let c = (self.place().map_or(0, |p| p.1) as i32 + x).clamp(0, 1) as usize;
                let from = self.place();
                if a.locked(c) {
                    return false;
                }
                self.col = c;
                let moved = self.place() != from;
                if moved {
                    self.said = None;
                }
                moved
            }
            Some(row) => self.choose(row, x, now),
            None => false,
        }
    }

    /// A choice's value: to its left (-1), its right (1), the other one (0).
    fn choose(&mut self, row: Row, by: i32, now: f64) -> bool {
        self.said = None;
        bindings::change(now, |b| {
            let t = b.of_mut(self.tab);
            let last = is_last(t, row);
            let to = if by == 0 { !last } else { by > 0 };
            match row {
                Row::Stick => t.choose_stick(if to { Stick::Right } else { Stick::Left }),
                _ => t.choose_aim_mode(if to { AimMode::Toggle } else { AimMode::Hold }),
            }
            to != last
        })
    }

    fn press(&mut self, part: Part, a: &Asks, now: f64, did: &mut Did) {
        match part {
            Part::Cell(..) => {
                if self.tab == Set::Controller && !a.pads {
                    self.said = Some(words("Connect a controller first."));
                } else if let Some((action, place)) = self.place() {
                    self.said = None;
                    self.over = None;
                    self.wait = Some(Wait { action, place, until: now + WAIT, ready: false, pushed: true, deaf: now + DEAF });
                    (did.pressed, did.spend) = (true, true);
                }
            }
            Part::Clear(..) => did.pressed |= self.clear(now),
            Part::Choice(_, by) => {
                if let Some(row) = self.row() {
                    did.moved |= self.choose(row, by, now);
                }
            }
            Part::Restore(_) => did.pressed |= self.restore(now),
            Part::Tab(set) => did.moved |= self.choose_tab(set),
            Part::Reset(_) => {
                self.ask = Some(false);
                self.said = None;
                self.over = None;
                (did.pressed, did.spend) = (true, true);
            }
        }
    }

    fn clear(&mut self, now: f64) -> bool {
        let Some((a, place)) = self.place() else { return false };
        let lost = bindings::change(now, |b| {
            let t = b.of_mut(self.tab);
            t.clear(a, place).then(|| t.shown(a).is_none())
        });
        // (The pages never have none: the line says what does it.)
        let page = matches!(a, Action::PrevPage | Action::NextPage);
        self.said = lost.filter(|&l| l && !page).map(|_| lost_line(a));
        lost.is_some()
    }

    fn restore(&mut self, now: f64) -> bool {
        let Some(row) = self.row() else { return false };
        if !bindings::now().of(self.tab).changed(row) {
            return false;
        }
        let moved = bindings::change(now, |b| b.of_mut(self.tab).reset_row(row));
        self.said = add_moved(Vec::new(), &moved);
        true
    }

    fn question(&mut self, a: &Asks, now: f64, did: &mut Did) {
        let Some(mut yes) = self.ask else { return };
        let was = yes;
        let on = |p: (f32, f32)| if inside(YES, p) { Some(true) } else { inside(NO, p).then_some(false) };
        yes = a.hover.and_then(on).unwrap_or(yes);
        if a.x != 0 {
            yes = a.x < 0;
        }
        did.moved = yes != was;
        self.ask = Some(yes);
        let answer = if a.back { Some(false) } else { a.click.and_then(on).or(a.confirm.then_some(yes)) };
        let Some(yes) = answer else { return };
        did.spend = true;
        self.ask = None;
        if yes {
            did.pressed = true;
            bindings::change(now, |b| b.of_mut(self.tab).reset());
            (self.at, self.col, self.top) = (0, 0, 0);
        } else {
            did.back = true;
        }
    }

    // ---- "Press a button".

    /// What is held on the page's device now: nothing counts until it is all let
    /// go. `buttons`: how many are down.
    pub fn held(&mut self, buttons: usize, triggers: f32, sticks: f32) {
        let Some(w) = &mut self.wait else { return };
        if self.tab == Set::Keyboard {
            w.ready |= buttons == 0;
            return;
        }
        w.ready |= buttons == 0 && triggers < TRIGGER_LET_GO && sticks < STICK_LET_GO;
        w.pushed &= sticks >= STICK_LET_GO;
    }

    /// The triggers as they are now: one was pulled.
    pub fn trigger(&self, left: f32, right: f32) -> Option<Got> {
        self.wait.filter(|w| w.ready && self.tab == Set::Controller)?;
        let one = |v: f32, b| (v > TRIGGER_PRESSED).then_some(Got::Button(b));
        one(left, Bind::LeftTrigger).or(one(right, Bind::RightTrigger))
    }

    /// The sticks as they are now (`moving`: Leon's): the way one was just pushed.
    pub fn stick(&mut self, other: (f32, f32), moving: (f32, f32)) -> Option<Got> {
        let w = self.wait.as_mut().filter(|_| self.tab == Set::Controller)?;
        let far = |(x, y): (f32, f32)| x.abs().max(y.abs());
        if !w.ready || w.pushed || far(other).max(far(moving)) <= STICK_PRESSED {
            return None;
        }
        w.pushed = true;
        if far(moving) > far(other) {
            return Some(Got::MovingStick);
        }
        let (x, y) = other;
        Some(Got::Button(Bind::OtherStick(match () {
            _ if y.abs() >= x.abs() && y < 0.0 => Dir::Up,
            _ if y.abs() >= x.abs() => Dir::Down,
            _ if x < 0.0 => Dir::Left,
            _ => Dir::Right,
        })))
    }

    /// Something was pressed while it waits.
    pub fn got(&mut self, got: Got, now: f64) -> Did {
        let Some(w) = self.wait else { return Did::default() };
        let refuse = |page: &mut Page, why| {
            page.said = Some(words(why));
            // (What was pressed with it doesn't count either.)
            page.wait = Some(Wait { until: now + WAIT, ready: false, deaf: now + DEAF, ..w });
            Did::default()
        };
        let cancels = matches!(got, Got::Button(Bind::Button(Button::Start) | Bind::Key(K::Escape)));
        let b = match got {
            _ if cancels && !w.ready && now < w.deaf => return Did::default(),
            Got::Cancel => return self.cancel(),
            _ if cancels => return self.cancel(),
            _ if !w.ready => return Did::default(),
            Got::MovingStick => return refuse(self, "That stick moves Leon."),
            Got::Button(b) => b,
        };
        // (On a Deck this is a thumb resting on a stick.)
        if b == Bind::Button(Button::Misc1) && device() == Device::Deck {
            return Did::default();
        }
        let refused = match bindings::now().of(self.tab).check(w.action, b) {
            // Only the page's own device counts.
            Err(Refused::WrongDevice) => return Did::default(),
            Err(r) => Some(r),
            Ok(()) if device() == Device::Deck => bindings::refused_on_deck(w.action, b),
            Ok(()) => None,
        };
        if let Some(r) = refused {
            return refuse(self, match r {
                Refused::Menus => "Menus need that one.",
                Refused::Wheel => "The wheel can't be held.",
                _ => "That one belongs to the system.",
            });
        }
        let moved = bindings::change(now, |all| all.of_mut(self.tab).put(w.action, w.place, b)).unwrap_or_default();
        crate::input::log_line(&format!("controls: {} {} is {}", w.action.name(), if w.place == 0 { "main" } else { "second" }, b.name()));
        self.wait = None;
        // (As it was kept: a key with + on it is that sign for the floors.)
        let b = bindings::now().of(self.tab).places(w.action)[w.place].unwrap_or(b);
        let sign = glyphs::of(b);
        self.said = if moved.is_empty() { Some(fill("{a} is now on {b}.", w.action, Some(sign))) } else { add_moved(fill("{a}: {b}.", w.action, Some(sign)), &moved) };
        Did { pressed: true, spend: true, ..Did::default() }
    }

    fn cancel(&mut self) -> Did {
        self.wait = None;
        self.said = None;
        Did { back: true, spend: true, ..Did::default() }
    }

    /// Nothing was pressed for too long.
    pub fn late(&self, now: f64) -> bool {
        self.wait.is_some_and(|w| now >= w.until)
    }

    /// The picture is another one, not only its box: gfx.rs fades to it.
    pub fn picture(&self) -> u8 {
        self.wait.is_some() as u8 + 2 * self.ask.is_some() as u8
    }

    // ---- The rail.

    pub fn acts(&self) -> Vec<Act> {
        if self.wait.is_some() {
            return vec![Act::Cancel(self.tab == Set::Controller)];
        }
        if self.ask.is_some() {
            return vec![Act::Move("lr"), Act::Select(Confirm::E), Act::Back];
        }
        let all = bindings::now();
        let t = all.of(self.tab);
        let mut v = Vec::new();
        match (self.entry(self.at), self.place()) {
            (Entry::Reset, _) => v.extend([Act::Move("ud"), Act::Select(Confirm::Enter)]),
            (_, Some((a, c))) => {
                v.extend([Act::Move("udlr"), Act::Set]);
                if t.places(a)[c].is_some() {
                    v.push(Act::Clear);
                }
            }
            _ => v.extend([Act::Move("ud"), Act::Adjust]),
        }
        if self.row().is_some_and(|r| t.changed(r)) {
            v.push(Act::Default);
        }
        v.extend([Act::Tabs, Act::Back]);
        v
    }

    // ------------------------------------------------------- the drawing

    pub fn ui(&self, now: f64) -> Vec<Ui> {
        let s = self.style();
        let all = bindings::now();
        let t = all.of(self.tab);
        let list = entries(self.tab);
        let mut ui = Vec::new();
        if !s.phone {
            sides(&mut ui, 64.5, 24.0, 190.0, rgba([0.0; 3], 0.80));
            centred(&mut ui, say("CONTROLS"), 240.0, 76.4, YELLOW, 1.0);
        }
        self.draw_tabs(&mut ui, s);
        let sight = self.top..self.top + s.shown;
        for i in sight.clone() {
            ground(&mut ui, s, self.middle(i));
        }
        if !s.phone {
            bell(&mut ui, s.top() - 1.0, 1.0, 0.5);
        }
        for i in sight {
            self.draw_row(&mut ui, s, t, i, list[i]);
        }
        ui.push(Ui::Rect([BAR.0, s.top(), BAR.1, s.high()], rgba(INK, 0.6)));
        let (y, h) = s.thumb(self.top, list.len());
        ui.push(Ui::RoundRect([BAR.0, y, BAR.1, h], 1.4, rgba(ACCENT_HI, 1.0), rgba(ACCENT, 1.0)));
        let veil = Ui::Rect([0.0, 0.0, 480.0, 320.0], rgba(INK, 0.66));
        if self.ask.is_some() {
            ui.push(veil);
            self.draw_question(&mut ui);
            return ui;
        }
        if let Some(w) = self.wait {
            ui.push(veil);
            self.draw_wait(&mut ui, s, w, now);
        }
        draw_line(&mut ui, s.line, &self.line(t));
        ui
    }

    /// The line at the bottom.
    fn line(&self, t: &Table) -> Vec<Bit> {
        if crate::settings::failed() {
            return words("Couldn't save. These settings last until you close the game.");
        }
        if let Some(said) = &self.said {
            return said.clone();
        }
        let Some((a, _)) = self.place().filter(|_| self.wait.is_none()) else { return Vec::new() };
        // A page without a button of its own that this controller has.
        match t.stands_in(a).map(glyphs::of) {
            None => Vec::new(),
            Some(b) if t.shown(a).is_none() => fill("While it has none, {b} does it: the way here must stay.", a, Some(b)),
            Some(b) => fill("Not on this controller: {b} does it too.", a, Some(b)),
        }
    }

    fn draw_tabs(&self, ui: &mut Vec<Ui>, s: &Style) {
        let size = size_if(15.0, |z| TABS.iter().all(|t| label_width(say(t.1), z) <= s.tab_w() - 8.0));
        for (i, (set, text)) in TABS.into_iter().enumerate() {
            let [x, y, w, h] = s.tab_rect(i);
            let on = set == self.tab;
            if on {
                ui.push(Ui::Rect([x, y, w, h], rgba(if s.phone { ACCENT } else { ACCENT_HI }, 0.24)));
                ui.push(Ui::Rect([x, y + 17.0, w, 1.3], rgba(ACCENT_HI, 1.0)));
            } else {
                ui.push(Ui::Rect([x, y, w, h], rgba(INK, if s.phone { 0.35 } else { 0.62 })));
                ui.push(Ui::Rect([x, y + 17.3, w, 0.7], rgba(TEAL, 0.55)));
            }
            middle(ui, say(text), x + w / 2.0, y + 8.8, size, if on { WHITE } else { [0.58, 0.66, 0.66] });
        }
    }

    fn draw_row(&self, ui: &mut Vec<Ui>, s: &Style, t: &Table, i: usize, e: Entry) {
        let cy = self.middle(i);
        let on = self.at == i;
        let ink = if on { WHITE } else { s.text };
        let row = match e {
            Entry::Heading => return label(ui, s.name, cy + 4.0, say("In menus"), 14.0, ACCENT_HI),
            Entry::Reset => {
                let c = if self.can(e) { ink } else { [0.33, 0.40, 0.40] };
                return middle(ui, say("Reset these buttons"), 240.0, cy, 15.0, c);
            }
            Entry::Row(row) => row,
        };
        let text = say(name(row));
        label(ui, s.name, cy, text, name_size(text, s), ink);
        if t.changed(row) {
            restore(ui, (RESTORE_X, cy), 4.6);
        }
        let Row::Places(a) = row else { return draw_choice(ui, s, t, row, cy, on) };
        for (c, b) in t.places(a).into_iter().enumerate() {
            let [x, y, w, h] = cell_rect(cy, c);
            let cx = x + w / 2.0;
            if a.locked(c) {
                ui.push(Ui::Rect([x, y, w, h], rgba(INK, 0.35)));
                if let Some(b) = b {
                    glyphs::of(b).draw(ui, (cx, cy), 15.0);
                }
                padlock(ui, (x + w - 8.0, cy), 8.0);
                continue;
            }
            place(ui, s, [x, y, w, h]);
            let Some(b) = b else {
                ui.push(Ui::Rect([cx - 4.0, cy - 0.6, 8.0, 1.2], rgba([0.50, 0.58, 0.58], 1.0)));
                continue;
            };
            let over = self.over == Some((i, c)) && self.wait.is_none();
            let g = glyphs::of(b);
            let at = if over { (cx - 9.0).max(x + 1.5 + g.w(16.0) / 2.0) } else { cx };
            if over && at + g.w(16.0) / 2.0 > x + w - CLEAR_W {
                // (A long key: smaller for the "x".)
                let k = (w - CLEAR_W - 3.0) / g.w(16.0);
                g.draw(ui, (x + (w - CLEAR_W) / 2.0, cy), 16.0 * k);
            } else {
                g.draw(ui, (at, cy), 16.0);
            }
            if over {
                ui.push(Ui::Rect([x + w - CLEAR_W, y + 3.0, 0.7, h - 6.0], rgba(TEAL, 0.7)));
                cross(ui, (x + w - 10.0, cy), 3.4);
            }
        }
    }

    /// "Press a button", with the time left under it.
    fn draw_wait(&self, ui: &mut Vec<Ui>, s: &Style, w: Wait, now: f64) {
        let cy = self.middle(self.at);
        let text = say(name(Row::Places(w.action)));
        label(ui, s.name, cy, text, name_size(text, s), WHITE);
        let [x, y, wd, h] = cell_rect(cy, w.place);
        for (g, a) in [(5.0, 0.10), (3.5, 0.16), (2.0, 0.24)] {
            ui.push(Ui::Rect([x - g, y - g, wd + 2.0 * g, h + 2.0 * g], rgba(ACCENT, a)));
        }
        ui.push(Ui::Rect([x, y, wd, h], rgba([0.13, 0.32, 0.32], 1.0)));
        let text = say(if self.tab == Set::Controller { "Press a button" } else { "Press a key" });
        let size = wait_size(text);
        middle(ui, text, x + wd / 2.0, cy - 0.8, size, WHITE);
        let left = ((w.until - now) / WAIT).clamp(0.0, 1.0) as f32;
        ui.push(Ui::Rect([x + 3.0, y + h - 3.2, wd - 6.0, 1.4], rgba(INK, 0.8)));
        ui.push(Ui::Rect([x + 3.0, y + h - 3.2, (wd - 6.0) * left, 1.4], rgba(ACCENT_HI, 1.0)));
    }

    fn draw_question(&self, ui: &mut Vec<Ui>) {
        let [x, y, w, h] = ASK;
        ui.push(Ui::Rect(ASK, rgba(INK, 0.95)));
        frame(ui, ASK, 0.8, rgba(ACCENT, 0.9));
        for (cx, cy, right, low) in [(x, y, false, false), (x + w, y, true, false), (x, y + h, false, true), (x + w, y + h, true, true)] {
            let at = |on: bool, v: f32, by: f32| if on { v - by } else { v };
            ui.push(Ui::Rect([at(right, cx, 8.0), at(low, cy, 2.0), 8.0, 2.0], rgba(ACCENT_HI, 1.0)));
            ui.push(Ui::Rect([at(right, cx, 2.0), at(low, cy, 5.0), 2.0, 5.0], rgba(ACCENT_HI, 1.0)));
        }
        middle(ui, say("CONTROLS"), 240.0, y + 16.0, 16.0, ACCENT_HI);
        ui.push(Ui::Rect([x + 14.0, y + 27.0, w - 28.0, 0.8], rgba(ACCENT_HI, 0.5)));
        let size = question_size();
        middle(ui, say(QUESTIONS[(self.tab == Set::Keyboard) as usize]), 240.0, y + 46.0, size, WHITE);
        for (r, text) in [(YES, Word::Yes.text()), (NO, Word::No.text())] {
            ui.push(Ui::Rect(r, rgba(BODY, 0.9)));
            frame(ui, r, 0.8, rgba(ACCENT, 0.85));
            middle(ui, text, r[0] + r[2] / 2.0, r[1] + r[3] / 2.0, 18.0, WHITE);
        }
    }
}

const QUESTIONS: [&str; 2] = ["Reset the controller's buttons?", "Reset the keyboard and mouse?"];

fn question_size() -> f32 {
    [22.0, 21.0, 20.0, 19.0].into_iter().find(|&z| QUESTIONS.iter().all(|q| label_width(say(q), z) <= ASK[2] - 24.0)).unwrap_or(18.0)
}

fn wait_size(text: &str) -> f32 {
    [14.0, 13.0].into_iter().find(|&z| label_width(text, z) <= CELL.0 - 6.0).unwrap_or(12.0)
}

/// A name's size: up to the round arrow, which may be there.
fn name_size(text: &str, s: &Style) -> f32 {
    [15.0, 14.0, 13.0].into_iter().find(|&z| label_width(text, z) <= RESTORE_X - 9.0 - s.name).unwrap_or(12.0)
}

/// A choice shows its second value.
fn is_last(t: &Table, row: Row) -> bool {
    if row == Row::Stick { t.stick() == Stick::Right } else { t.aim_mode() == AimMode::Toggle }
}

/// A row's name.
fn name(row: Row) -> &'static str {
    use Action::*;
    match row {
        Row::Stick => "Move with",
        Row::AimMode => "Aim mode",
        Row::Places(a) => match a {
            MoveForward => "Move forward",
            MoveBack => "Move back",
            MoveLeft => "Turn left",
            MoveRight => "Turn right",
            Aim => "Aim",
            Fire => "Fire / slash",
            Interact => "Interact",
            Knife => "Use knife",
            Reload => "Reload",
            Phone => "Phone",
            StepHold => "Step / dodge (hold)",
            TurnAround => "Turn around / step back",
            StepForward => "Aiming - Step forward",
            DodgeLeft => "Aiming - Dodge left",
            DodgeRight => "Aiming - Dodge right",
            Picture => "Controls picture",
            PrevPage => "Previous page",
            NextPage => "Next page",
            FloorUp => "Map: floor up",
            FloorDown => "Map: floor down",
        },
    }
}

// ------------------------------------------------------ the bottom line

fn words(t: &str) -> Vec<Bit> {
    vec![Bit::Text(say(t).into())]
}

/// A sentence with the action's name for {a} and a button for {b}.
fn fill(english: &str, a: Action, b: Option<Glyph>) -> Vec<Bit> {
    let mut v = Vec::new();
    let mut rest = say(english);
    while let Some(i) = rest.find('{') {
        let (text, tail) = rest.split_at(i);
        v.push(Bit::Text(text.into()));
        match (&tail[..3], &b) {
            ("{b}", Some(b)) => v.push(Bit::Sign(b.clone())),
            _ => v.push(Bit::Text(say(name(Row::Places(a))).into())),
        }
        rest = &tail[3..];
    }
    v.push(Bit::Text(rest.into()));
    v.retain(|b| *b != Bit::Text(String::new()));
    v
}

fn lost_line(a: Action) -> Vec<Bit> {
    fill("{a} has no button now.", a, None)
}

/// `said`, and what a change did to the others: as much of it as two lines
/// take, those that lost their last button first.
fn add_moved(mut said: Vec<Bit>, moved: &[Moved]) -> Option<Vec<Bit>> {
    let (lost, kept): (Vec<&Moved>, Vec<&Moved>) = moved.iter().partition(|m| m.lost);
    for m in lost.into_iter().chain(kept) {
        let more = match (m.got, m.left) {
            _ if m.lost => lost_line(m.action),
            (Some(b), _) => fill("{a} moved to {b}.", m.action, Some(glyphs::of(b))),
            // It lost one of its two.
            (None, Some(b)) => fill("{a} is now only on {b}.", m.action, Some(glyphs::of(b))),
            (None, None) => continue,
        };
        let mut all = said.clone();
        if !all.is_empty() {
            all.push(Bit::Text(" ".into()));
        }
        all.extend(more);
        if wrapped(&all).len() <= 2 {
            said = all;
        }
    }
    (!said.is_empty()).then_some(said)
}

fn bit_w(b: &Bit) -> f32 {
    match b {
        Bit::Text(t) => label_width(t, LINE_TEXT),
        Bit::Sign(g) => g.w(LINE_SIGN) + 1.6,
    }
}

/// The pieces word by word, in lines that fit. What comes right after a sign
/// (its full stop) stays with it.
fn wrapped(bits: &[Bit]) -> Vec<Vec<Bit>> {
    // What isn't parted: words with their spaces, a sign with what touches it.
    let mut units: Vec<Vec<Bit>> = Vec::new();
    let mut open = false;
    for b in bits {
        match b {
            Bit::Sign(_) => {
                if open { units.last_mut().unwrap().push(b.clone()) } else { units.push(vec![b.clone()]) }
                open = true;
            }
            Bit::Text(t) => {
                for part in t.split_inclusive(' ') {
                    let part_ = Bit::Text(part.into());
                    if open { units.last_mut().unwrap().push(part_) } else { units.push(vec![part_]) }
                    open = !part.ends_with(' ');
                }
            }
        }
    }
    let mut lines: Vec<Vec<Bit>> = vec![Vec::new()];
    let mut x = 0.0;
    for u in units {
        let w: f32 = u.iter().map(bit_w).sum();
        let end: f32 = match u.last() {
            Some(Bit::Text(t)) => label_width(t, LINE_TEXT) - label_width(t.trim_end(), LINE_TEXT),
            _ => 0.0,
        };
        if x > 0.0 && x + w - end > LINE_ROOM {
            lines.push(Vec::new());
            x = 0.0;
        }
        lines.last_mut().unwrap().extend(u);
        x += w;
    }
    lines
}

fn draw_line(ui: &mut Vec<Ui>, (x, cy): (f32, f32), bits: &[Bit]) {
    if bits.is_empty() {
        return;
    }
    let lines = wrapped(bits);
    let y = if lines.len() == 1 { cy } else { cy - 7.0 };
    for (i, line) in lines.iter().enumerate() {
        let (mut x, cy) = (x, y + LINE_STEP * i as f32);
        for b in line {
            match b {
                Bit::Text(t) => ui.push(Ui::Label((x, cy), t.clone(), LINE_TEXT, rgba(WHITE, 1.0))),
                Bit::Sign(g) => g.draw(ui, (x + g.w(LINE_SIGN) / 2.0, cy), LINE_SIGN),
            }
            x += bit_w(b);
        }
    }
}

/// The same for a line of text alone (Recomp settings).
pub fn text_line(ui: &mut Vec<Ui>, at: (f32, f32), text: &str) {
    let bits = [Bit::Text(text.into())];
    // (Two lines reach a little lower than one.)
    let down = if wrapped(&bits).len() > 1 && at.1 > 300.0 { 1.0 } else { 0.0 };
    draw_line(ui, (at.0, at.1 + down), &bits);
}

#[cfg(test)]
pub fn text_lines(text: &str) -> usize {
    wrapped(&[Bit::Text(text.into())]).len()
}

// ------------------------------------------------------------ the shapes

fn label(ui: &mut Vec<Ui>, x: f32, cy: f32, text: &str, size: f32, c: [f32; 3]) {
    ui.push(Ui::Label((x, cy), text.into(), size, rgba(c, 1.0)));
}

fn middle(ui: &mut Vec<Ui>, text: &str, cx: f32, cy: f32, size: f32, c: [f32; 3]) {
    label(ui, cx - label_width(text, size) / 2.0, cy, text, size, c);
}

fn frame(ui: &mut Vec<Ui>, [x, y, w, h]: [f32; 4], t: f32, c: [f32; 4]) {
    for r in [[x, y, w, t], [x, y + h - t, w, t], [x, y + t, t, h - 2.0 * t], [x + w - t, y + t, t, h - 2.0 * t]] {
        ui.push(Ui::Rect(r, c));
    }
}

/// A line's ground: the game's.
fn ground(ui: &mut Vec<Ui>, s: &Style, cy: f32) {
    let y = cy - STEP / 2.0;
    if s.phone {
        frame(ui, [49.5, y, 381.0, STEP], 0.5, rgba(TEAL, 0.62));
    } else {
        sides(ui, y, STEP, 190.0, rgba([0.0; 3], 0.95));
        bell(ui, y + STEP - 0.7, 0.9, 0.8);
    }
}

fn place(ui: &mut Vec<Ui>, s: &Style, r: [f32; 4]) {
    ui.push(Ui::Rect(r, if s.phone { rgba(INK, 0.5) } else { rgba([0.149, 0.173, 0.176], 0.55) }));
    frame(ui, r, 0.7, rgba(s.ink, 0.5));
}

fn draw_choice(ui: &mut Vec<Ui>, s: &Style, t: &Table, row: Row, cy: f32, on: bool) {
    let (x0, x1) = (CELL_X[0], CELL_X[1] + CELL.0);
    place(ui, s, [x0 + 20.0, cy - CELL.1 / 2.0, x1 - x0 - 40.0, CELL.1]);
    let last = is_last(t, row);
    let ink = if on { ACCENT_HI } else { s.text };
    for (cx, way, a) in [(x0 + RING, -1.0, if last { 1.0 } else { 0.28 }), (x1 - RING, 1.0, if last { 0.28 } else { 1.0 })] {
        let c = rgba(ink, a);
        ui.push(Ui::Ring((cx, cy), 6.9, 8.0, c, c));
        ui.push(Ui::Poly([(-2.6, -4.4), (-2.6, 4.4), (3.8, 0.0)].iter().map(|&(u, v)| (cx + u * way * 0.842, cy + v * 0.842)).collect(), c, c));
    }
    let (text, stick) = match (row, last) {
        (Row::Stick, false) => ("Left stick", Some("L")),
        (Row::Stick, true) => ("Right stick", Some("R")),
        (_, false) => ("Hold", None),
        (_, true) => ("Toggle", None),
    };
    let text = say(text);
    let (m, w) = ((x0 + x1) / 2.0, label_width(text, 14.0));
    if let Some(name) = stick {
        glyphs::stick(ui, (m - w / 2.0 - 2.0, cy), 14.5 / 16.0, name);
    }
    label(ui, m - w / 2.0 + if stick.is_some() { 8.0 } else { 0.0 }, cy, text, 14.0, WHITE);
}

/// A line `w` wide.
fn stroke(ui: &mut Vec<Ui>, a: (f32, f32), b: (f32, f32), w: f32, c: [f32; 4]) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = (dx * dx + dy * dy).sqrt().max(1e-3);
    let (nx, ny) = (-dy / l * w / 2.0, dx / l * w / 2.0);
    ui.push(Ui::Poly(vec![(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], c, c));
}

fn cross(ui: &mut Vec<Ui>, (cx, cy): (f32, f32), r: f32) {
    for s in [1.0, -1.0] {
        stroke(ui, (cx - r, cy - r * s), (cx + r, cy + r * s), r * 0.42, rgba(ACCENT_HI, 1.0));
    }
}

/// The round arrow back to the default: most of a circle, and a point.
fn restore(ui: &mut Vec<Ui>, (cx, cy): (f32, f32), r: f32) {
    let hi = rgba(ACCENT_HI, 1.0);
    let (from, to) = (-150.0_f32.to_radians(), 140.0_f32.to_radians());
    let edge = |r: f32, i: i32| {
        let a = from + (to - from) * i as f32 / 24.0;
        (cx + r * a.cos(), cy + r * a.sin())
    };
    let inner = r * 0.74;
    for i in 0..24 {
        ui.push(Ui::Poly(vec![edge(r, i), edge(r, i + 1), edge(inner, i + 1), edge(inner, i)], hi, hi));
    }
    let (h, x, y) = (r * 0.72, cx - r * 0.80, cy - r * 0.42);
    ui.push(Ui::Poly(vec![(x - h * 0.75, y - h * 0.95), (x - h * 0.62, y + h * 0.72), (x + h * 0.95, y + h * 0.42)], hi, hi));
}

/// It never changes.
fn padlock(ui: &mut Vec<Ui>, (cx, cy): (f32, f32), h: f32) {
    let c = rgba([0.55, 0.70, 0.70], 1.0);
    let (w, body) = (h * 0.78, h * 0.56);
    ui.push(Ui::RoundRect([cx - w / 2.0, cy + h / 2.0 - body, w, body], h * 0.1, c, c));
    let (r, t, top) = (w * 0.33, h * 0.13, cy - h / 2.0);
    let edge = |r_: f32, i: i32| {
        let a = std::f32::consts::PI * (1.0 + i as f32 / 10.0);
        (cx + r_ * a.cos(), top + r + r_ * a.sin())
    };
    for i in 0..10 {
        ui.push(Ui::Poly(vec![edge(r, i), edge(r, i + 1), edge(r - t, i + 1), edge(r - t, i)], c, c));
    }
    for x in [cx - r, cx + r - t] {
        ui.push(Ui::Rect([x, top + r, t, h - body - r + 0.3], c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bindings::{Bindings, Mouse};
    use crate::labels::set_lang;

    const LB: Bind = Bind::Button(Button::LeftShoulder);

    fn with(text: &str) {
        bindings::set_now(Bindings::default().with_test(text));
    }

    /// The box on an action's place.
    fn at(tab: Set, a: Action, col: usize, phone: bool) -> Page {
        let mut p = Page::new(if tab == Set::Controller { Scheme::Controller } else { Scheme::Keyboard }, phone);
        p.at = entries(tab).iter().position(|e| *e == Entry::Row(Row::Places(a))).unwrap();
        p.col = col;
        p.show_box();
        p
    }

    fn go(p: &mut Page, a: Asks) -> Did {
        p.input(&Asks { pads: true, ..a }, 1.0)
    }

    fn text(bits: &[Bit]) -> String {
        bits.iter().map(|b| match b {
            Bit::Text(t) => t.clone(),
            Bit::Sign(g) => format!("[{}]", match g {
                Glyph::Key(n) => n.as_str(),
                Glyph::Pill(n) | Glyph::Face(n) => n,
                _ => "?",
            }),
        }).collect()
    }

    fn said(p: &Page) -> String {
        text(p.said.as_deref().unwrap_or(&[]))
    }

    /// Waits, everything let go, then `b`.
    fn choose(p: &mut Page, b: Bind) -> Did {
        assert!(go(p, Asks { confirm: true, ..Default::default() }).spend && p.waits());
        p.held(0, 0.0, 0.0);
        p.got(Got::Button(b), 2.0)
    }

    #[test]
    fn the_box_goes_through_every_line() {
        for phone in [false, true] {
            for tab in bindings::SETS {
                with("");
                let mut p = at(tab, Action::Aim, 0, phone);
                while p.step(-1) {}
                assert_eq!((p.at, p.top), (0, 0));
                let (n, shown) = (entries(tab).len(), p.style().shown);
                let mut lines = 1;
                while p.step(1) {
                    lines += 1;
                    assert!((p.top..p.top + shown).contains(&p.at));
                    assert!(p.entry(p.at) != Entry::Heading);
                }
                // (Nothing changed: not to Reset, but it is in sight.)
                assert_eq!((lines, p.at, p.top), (n - 2, n - 2, n - shown));
                // Up again: the heading comes with the first row under it.
                while p.entry(p.at) != Entry::Row(Row::Places(Action::PrevPage)) {
                    p.step(-1);
                }
                assert!(p.entry(p.top.max(p.at - 1)) == Entry::Heading);
                with("controller.knife=x;keyboard.knife=G");
                while p.step(1) {}
                assert_eq!(p.entry(p.at), Entry::Reset);
                // The wheel and the bar keep the box in sight.
                p.scroll(-100);
                assert!(p.top == 0 && p.at < shown);
                p.scroll(100);
                assert!((p.top..n).contains(&p.at) && p.entry(p.at) != Entry::Heading);
            }
        }
    }

    #[test]
    fn a_button_is_set_and_the_line_says_so() {
        with("");
        let mut p = at(Set::Controller, Action::Reload, 0, false);
        let did = choose(&mut p, LB);
        assert!(did.pressed && did.spend && !p.waits());
        assert_eq!(said(&p), "Reload: [LB]. Use knife moved to [X].");
        // It stays until the box moves.
        go(&mut p, Asks::default());
        assert!(p.said.is_some());
        go(&mut p, Asks { y: 1, ..Default::default() });
        assert!(p.said.is_none());
        let mut p = at(Set::Controller, Action::TurnAround, 1, false);
        choose(&mut p, LB);
        assert_eq!(said(&p), "Turn around / step back: [LB]. Reload has no button now.");
        let mut p = at(Set::Controller, Action::Reload, 0, false);
        choose(&mut p, Bind::Button(Button::LeftStick));
        assert_eq!(said(&p), "Reload is now on [L3].");
        // Default puts it back, and says what that did.
        let mut p = at(Set::Controller, Action::Knife, 0, false);
        assert!(go(&mut p, Asks { default: true, ..Default::default() }).pressed);
        assert!(!bindings::now().controller.changed(Row::Places(Action::Knife)));
        assert_eq!(said(&p), "Turn around / step back moved to [X].");
        // Clear.
        let mut p = at(Set::Controller, Action::Knife, 0, false);
        assert!(go(&mut p, Asks { clear: true, ..Default::default() }).pressed);
        assert_eq!(said(&p), "Use knife has no button now.");
        assert!(!go(&mut p, Asks { clear: true, ..Default::default() }).pressed);
        // A page without a button: what does it.
        let mut p = at(Set::Controller, Action::NextPage, 0, false);
        go(&mut p, Asks { clear: true, ..Default::default() });
        assert_eq!(text(&p.line(&bindings::now().controller)), "While it has none, [RB] does it: the way here must stay.");
    }

    /// It took one of an action's two: the line says which is left.
    #[test]
    fn only_one_left() {
        with("");
        let mut p = at(Set::Keyboard, Action::Reload, 1, false);
        choose(&mut p, Bind::Mouse(Mouse::Left));
        assert_eq!(said(&p), "Reload: [?]. Fire / slash is now only on [Space].");
        with("keyboard.fire=Space,G;keyboard.reload=-,MouseLeft");
        // (Default takes G's main place back; Reload keeps nothing.)
        with("keyboard.reload=MouseLeft,G");
        let mut p = at(Set::Keyboard, Action::Fire, 0, false);
        go(&mut p, Asks { default: true, ..Default::default() });
        assert_eq!(said(&p), "Reload is now only on [G].");
    }

    #[test]
    fn waiting() {
        with("");
        let mut p = at(Set::Controller, Action::Fire, 0, false);
        let open = |p: &mut Page| assert!(go(p, Asks { confirm: true, ..Default::default() }).pressed && p.waits());
        let none = Did::default();
        open(&mut p);
        // Held from before: nothing, a trigger and the stick too.
        assert_eq!(p.got(Got::Button(Bind::Button(Button::A)), 1.1), none);
        p.held(1, 0.0, 0.0);
        p.held(0, 0.3, 0.0);
        p.held(0, 0.0, 0.5);
        assert!(p.trigger(1.0, 0.0).is_none() && p.got(Got::Button(LB), 1.2) == none && p.waits());
        p.held(0, 0.0, 0.0);
        assert_eq!((p.trigger(0.4, 0.0), p.trigger(0.0, 0.6)), (None, Some(Got::Button(Bind::RightTrigger))));
        // Leon's stick and Guide are refused: it waits on, everything let go first.
        assert_eq!(p.stick((0.0, 0.0), (0.9, 0.0)), Some(Got::MovingStick));
        assert_eq!((p.got(Got::MovingStick, 1.3), said(&p).as_str()), (none, "That stick moves Leon."));
        assert!(p.waits() && p.got(Got::Button(LB), 1.4) == none);
        p.held(0, 0.0, 0.0);
        assert_eq!((p.got(Got::Button(Bind::Button(Button::Guide)), 1.5), said(&p).as_str()), (none, "That one belongs to the system."));
        p.held(0, 0.0, 0.0);
        // The other stick, once per push. The other tab's keys: ignored.
        assert_eq!(p.stick((0.1, -0.8), (0.0, 0.0)), Some(Got::Button(Bind::OtherStick(Dir::Up))));
        assert_eq!(p.stick((0.1, -0.9), (0.0, 0.0)), None);
        assert_eq!(p.got(Got::Button(Bind::Key(K::G)), 1.6), none);
        assert!(p.waits() && bindings::now().controller.is_default());
        // Start, Esc, the time.
        for b in [Bind::Button(Button::Start), Bind::Key(K::Escape)] {
            let did = p.got(Got::Button(b), 1.7);
            assert!(did.back && did.spend && !p.waits() && p.said.is_none());
            open(&mut p);
            // (Pressed with the one that opened it: not that either.)
            assert_eq!(p.got(Got::Button(b), 1.2), none);
            p.held(0, 0.0, 0.0);
        }
        assert!(!p.late(5.9) && p.late(6.0));
        // B is chosen, not obeyed.
        assert!(p.got(Got::Button(Bind::Button(Button::B)), 2.0).pressed);
        assert_eq!(bindings::now().controller.places(Action::Fire)[0], Some(Bind::Button(Button::B)));
        // Keys: right click and Enter too; the wheel isn't for Fire; menus' own aren't for menus.
        let mut p = at(Set::Keyboard, Action::Fire, 1, true);
        open(&mut p);
        p.held(0, 0.0, 0.0);
        p.got(Got::Button(Bind::WheelUp), 1.1);
        assert_eq!(said(&p), "The wheel can't be held.");
        p.held(0, 0.0, 0.0);
        assert!(p.got(Got::Button(Bind::Mouse(Mouse::Right)), 1.2).pressed);
        let mut p = at(Set::Keyboard, Action::PrevPage, 0, true);
        open(&mut p);
        p.held(0, 0.0, 0.0);
        p.got(Got::Button(Bind::Key(K::W)), 1.1);
        assert_eq!(said(&p), "Menus need that one.");
        // No controller.
        let mut p = at(Set::Controller, Action::Fire, 0, false);
        assert_eq!(p.input(&Asks { confirm: true, ..Default::default() }, 1.0), none);
        assert_eq!((p.waits(), said(&p).as_str()), (false, "Connect a controller first."));
    }

    #[test]
    fn the_question_starts_on_no() {
        with("controller.knife=x;controller.move=right_stick;keyboard.knife=G");
        let mut p = at(Set::Controller, Action::Knife, 0, false);
        while p.step(1) {}
        let press = Asks { confirm: true, ..Default::default() };
        assert!(go(&mut p, press).spend && p.asks() && p.rect() == NO);
        let did = go(&mut p, press);
        assert!(did.back && !p.asks() && !bindings::now().controller.is_default());
        go(&mut p, press);
        assert!(go(&mut p, Asks { x: -1, ..Default::default() }).moved && p.rect() == YES);
        assert!(go(&mut p, press).pressed && !p.asks());
        // This tab only; the box at the top.
        let b = bindings::now();
        assert!(b.controller.is_default() && !b.keyboard.is_default() && (p.at, p.top) == (0, 0));
        // By the mouse.
        with("keyboard.knife=G");
        let mut p = at(Set::Keyboard, Action::Knife, 0, true);
        while p.step(1) {}
        let r = p.rect();
        go(&mut p, Asks { click: Some((r[0] + 9.0, r[1] + 9.0)), ..Default::default() });
        assert!(p.asks());
        go(&mut p, Asks { click: Some((10.0, 10.0)), ..Default::default() });
        assert!(p.asks());
        go(&mut p, Asks { click: Some((YES[0] + 9.0, YES[1] + 9.0)), ..Default::default() });
        assert!(!p.asks() && bindings::now().keyboard.is_default());
    }

    #[test]
    fn the_mouse() {
        for phone in [false, true] {
            with("keyboard.reload=R,G");
            let mut p = at(Set::Keyboard, Action::Reload, 0, phone);
            let cy = p.middle(p.at);
            let hover = |x: f32| Asks { hover: Some((x, cy)), pointer: Some((x, cy)), ..Default::default() };
            let click = |x: f32| Asks { click: Some((x, cy)), pointer: Some((x, cy)), ..Default::default() };
            assert!(go(&mut p, hover(350.0)).moved && p.col == 1 && p.over == Some((p.at, 1)));
            // The "x", the round arrow, then the place.
            assert!(go(&mut p, click(410.0)).pressed);
            let places = || bindings::now().keyboard.places(Action::Reload);
            assert_eq!(places(), [Some(Bind::Key(K::R)), None]);
            assert_eq!(p.part_at((RESTORE_X, cy)), None);
            with("keyboard.reload=G");
            assert!(go(&mut p, click(RESTORE_X)).pressed && places() == Action::Reload.default(Set::Keyboard));
            assert!(go(&mut p, click(300.0)).spend && p.waits());
            p.got(Got::Cancel, 1.0);
            // Beside everything: nothing, and the page stays.
            assert_eq!(go(&mut p, Asks { click: Some((-1.0, -1.0)), ..Default::default() }), Did::default());
            // The locked place takes nothing.
            let q = at(Set::Keyboard, Action::Phone, 0, phone);
            assert_eq!(q.part_at((400.0, q.middle(q.at))), None);
            // A choice's arrows; a tab.
            let mut p = at(Set::Keyboard, Action::Aim, 0, phone);
            p.step(1);
            let cy = p.middle(p.at);
            let toggled = || bindings::now().keyboard.aim_mode() == AimMode::Toggle;
            go(&mut p, Asks { click: Some((410.0, cy)), ..Default::default() });
            assert!(toggled());
            go(&mut p, Asks { click: Some((255.0, cy)), ..Default::default() });
            assert!(!toggled());
            let [x, y, w, h] = p.style().tab_rect(0);
            go(&mut p, Asks { click: Some((x + w / 2.0, y + h / 2.0)), ..Default::default() });
            assert_eq!(p.tab(), Set::Controller);
            // The scroll bar: held, to the end and back.
            let s = p.style();
            let press = Asks { click: Some((434.0, s.top() + 4.0)), pointer: Some((434.0, s.top() + 4.0)), ..Default::default() };
            go(&mut p, press);
            assert!(p.grip.is_some());
            go(&mut p, Asks { pointer: Some((434.0, 319.0)), ..Default::default() });
            assert_eq!(p.top, entries(p.tab).len() - s.shown);
            go(&mut p, Asks { pointer: Some((434.0, 0.0)), ..Default::default() });
            assert_eq!(p.top, 0);
            p.let_go();
            // A right click goes back.
            assert!(go(&mut p, Asks { back: true, ..Default::default() }).close);
        }
    }

    /// Two presses in one pass: the first of them only.
    #[test]
    fn one_press_a_pass() {
        with("controller.knife=x");
        let mut p = at(Set::Controller, Action::Knife, 0, false);
        let did = go(&mut p, Asks { confirm: true, clear: true, back: true, tab: 1, y: 1, ..Default::default() });
        assert!(p.waits() && !did.close && p.tab() == Set::Controller && bindings::now().controller.places(Action::Knife)[0].is_some());
    }

    /// Every word and line in its place, in the five languages, on both looks.
    #[test]
    fn the_words_fit() {
        let long = [Bind::Key(K::KpEnter), Bind::Key(K::PageDown), Bind::Key(K::Backspace), Bind::Key(K::RCtrl)];
        for l in 0..5 {
            set_lang(l);
            for s in [&TITLE, &PHONE] {
                for tab in bindings::SETS {
                    for row in bindings::rows(tab) {
                        let n = say(name(row));
                        assert!(l == 0 || n != name(row) || ["Interact"].contains(&n), "{n}");
                        assert!(label_width(n, name_size(n, s)) <= RESTORE_X - 9.0 - s.name + 0.2, "{n}");
                    }
                }
                for t in TABS {
                    assert!(label_width(say(t.1), 12.0) <= s.tab_w() - 8.0);
                }
                assert!(label_width(say("Reset these buttons"), 15.0) <= 300.0);
            }
            for t in ["Press a button", "Press a key"] {
                assert!(label_width(say(t), wait_size(say(t))) <= CELL.0 - 5.8, "{}", say(t));
            }
            for q in QUESTIONS {
                assert!(label_width(say(q), question_size()) <= ASK[2] - 24.0 + 0.2, "{}", say(q));
            }
            for t in ["Left stick", "Right stick", "Hold", "Toggle"] {
                assert!(label_width(say(t), 14.0) <= 132.0 - 30.0, "{}", say(t));
            }
            for t in ["That one belongs to the system.", "Menus need that one.", "The wheel can't be held.", "That stick moves Leon.", "Connect a controller first."] {
                assert!((l == 0 || say(t) != t) && wrapped(&words(t)).len() == 1);
            }
            for tab in bindings::SETS {
                for a in bindings::ACTIONS.into_iter().filter(|a| a.is_on(tab)) {
                    for b in long {
                        let g = Some(glyphs::of(b));
                        let mut all = fill("{a}: {b}.", a, g.clone());
                        assert!(wrapped(&fill("{a} is now on {b}.", a, g.clone())).len() <= 2);
                        let mut only = all.clone();
                        only.push(Bit::Text(" ".into()));
                        only.extend(fill("{a} is now only on {b}.", Action::Fire, g.clone()));
                        assert!((l == 0 || say("{a} is now only on {b}.") != "{a} is now only on {b}.") && wrapped(&only).len() <= 2, "{}", text(&only));
                        all.push(Bit::Text(" ".into()));
                        all.extend(fill("{a} moved to {b}.", Action::TurnAround, g.clone()));
                        assert!(wrapped(&all).len() <= 2, "{}", text(&all));
                        for t in ["While it has none, {b} does it: the way here must stay.", "Not on this controller: {b} does it too."] {
                            assert!(wrapped(&fill(t, a, g.clone())).len() <= 2);
                        }
                    }
                }
            }
            for line in wrapped(&fill("While it has none, {b} does it: the way here must stay.", Action::PrevPage, Some(glyphs::of(LB)))) {
                assert!(line.iter().map(bit_w).sum::<f32>() <= LINE_ROOM + 4.0);
            }
            // The rail: beside the rows, never over the top.
            for (tab, scheme) in [(Set::Controller, Scheme::Controller), (Set::Keyboard, Scheme::Keyboard), (Set::Controller, Scheme::Keyboard)] {
                with("controller.turn_around=dpdown,right_stick;keyboard.turn_around=C,G");
                let p = at(tab, Action::TurnAround, 1, true);
                assert_eq!(p.acts().len(), 6);
                let r = crate::actions::rail_rect(scheme, &p.acts(), 316.0).unwrap();
                assert!(r[0] + r[2] <= 49.5 && r[1] >= 60.0, "{r:?}");
            }
        }
    }
}
