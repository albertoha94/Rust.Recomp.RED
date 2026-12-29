//! Which button or key does what ("Customize controls",
//! docs/design/customize-controls-2026-12-28.md): the actions, their places on
//! the controller and on the keyboard and mouse, the rules for changing them,
//! and how they are saved. (From RE4's port, 2026-12-28.)
//!
//! One set for all controllers, one for keyboard and mouse (`Set`). Every
//! action has two places, a main one and a second one. Actions in play and in
//! menus (`Group`) never clash; inside a group two actions can't have the same
//! button: one taken from another action gives that one the old button
//! (`Table::put`).
//!
//! X and Y mean the left and the top face button, on every controller: on a
//! Switch controller those are printed Y and X (`printed`). A and B go by the
//! printed letter.
//!
//! What stays fixed (Start and Esc open the phone, the menus' directions,
//! Select and Back) isn't an action here; `Table::check` refuses those buttons.
//!
//! The Map's floors are on the keys that print + and - by default (`Sign`),
//! wherever the player's keyboard has them; a key chosen goes by its place.
//!
//! input.rs reads `now()` and works out what is held. The file is
//! settings.json (settings.rs), under "controls"; only what isn't the default
//! is in it. For tests: `RED_BIND="controller.reload=b;keyboard.reload=G;
//! controller.aim_mode=toggle"`; two places are `G,MouseMiddle`, none is `-`
//! (one place given: the second is empty). `RED_BIND_AT="1500:keyboard.aim_mode=
//! toggle"` changes them at that frame, as the page does. Neither writes the
//! player's file.

use crate::settings;
use crate::actions;
use crate::window::{Button, Scancode as K};
use serde_json::{Map, Value};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, RwLock};

/// The two sets of buttons.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Set {
    Controller,
    Keyboard,
}

pub const SETS: [Set; 2] = [Set::Controller, Set::Keyboard];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mouse {
    Left,
    Right,
    Middle,
    Side1,
    Side2,
}

/// Something that can be pressed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bind {
    Button(Button),
    LeftTrigger,
    RightTrigger,
    /// The stick that doesn't move Leon, pushed that way.
    OtherStick(Dir),
    Key(K),
    Mouse(Mouse),
    WheelUp,
    WheelDown,
    /// Any key that prints + or = (or -): the Map's floors (`same`).
    Sign(Sign),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sign {
    Plus,
    Minus,
}

/// The sign a key has on the player's keyboard, the numpad's included.
fn sign_on(k: K) -> Option<Sign> {
    use sdl3::keyboard::{Keycode as C, Mod};
    let printed = crate::glyphs::test_letter(k).or_else(|| match C::from_scancode(k, Mod::NOMOD, false)? {
        C::Plus | C::Equals => Some('+'),
        C::Minus => Some('-'),
        _ => None,
    });
    match (printed, k) {
        (Some('+' | '='), _) => Some(Sign::Plus),
        (Some('-'), _) => Some(Sign::Minus),
        (_, K::Equals | K::KpPlus) => Some(Sign::Plus),
        (_, K::Minus | K::KpMinus) => Some(Sign::Minus),
        _ => None,
    }
}

/// `k` does what `b` says: that key, or one with that sign on it.
pub fn is_key(b: Bind, k: K) -> bool {
    match b {
        Bind::Key(b) => b == k,
        Bind::Sign(s) => sign_on(k) == Some(s),
        _ => false,
    }
}

/// The same button, or a key and the sign on it.
fn same(a: Bind, b: Bind) -> bool {
    match (a, b) {
        (Bind::Sign(_), Bind::Key(k)) => is_key(a, k),
        (Bind::Key(k), Bind::Sign(_)) => is_key(b, k),
        _ => a == b,
    }
}

use Bind::{LeftTrigger, OtherStick, RightTrigger, WheelDown, WheelUp};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    /// Keyboard only: a controller moves with a stick (`Table::stick`).
    MoveForward,
    MoveBack,
    MoveLeft,
    MoveRight,
    Aim,
    /// Fire, or slash with the knife out.
    Fire,
    /// The game's action icon: doors, ladders, pick up, kick, Struggle.
    Interact,
    Knife,
    Reload,
    /// The phone. Its second place is Start or Esc, for good.
    Phone,
    /// Keyboard only: held, the move keys step, dodge and turn.
    StepHold,
    /// Turn around; step back while aiming.
    TurnAround,
    StepForward,
    DodgeLeft,
    DodgeRight,
    /// The controls picture.
    Picture,
    PrevPage,
    NextPage,
    FloorUp,
    FloorDown,
}

/// Every action, in the page's order.
pub const ACTIONS: [Action; 20] = {
    use Action::*;
    [
        MoveForward, MoveBack, MoveLeft, MoveRight, Aim, Fire, Interact, Knife, Reload, Phone, StepHold, TurnAround, StepForward, DodgeLeft, DodgeRight,
        Picture, PrevPage, NextPage, FloorUp, FloorDown,
    ]
};

/// The moves, in the order the game looks for one held with Shift.
pub const MOVES: [Action; 4] = [Action::MoveForward, Action::MoveBack, Action::MoveLeft, Action::MoveRight];

/// Where an action's buttons are looked for: they only clash inside one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Play,
    Menus,
}

impl Action {
    pub fn group(self) -> Group {
        use Action::*;
        if matches!(self, PrevPage | NextPage | FloorUp | FloorDown) { Group::Menus } else { Group::Play }
    }

    pub fn is_on(self, set: Set) -> bool {
        use Action::*;
        set == Set::Keyboard || !matches!(self, MoveForward | MoveBack | MoveLeft | MoveRight | StepHold)
    }

    /// Its name in the file.
    pub fn name(self) -> &'static str {
        use Action::*;
        match self {
            MoveForward => "move_forward",
            MoveBack => "move_back",
            MoveLeft => "move_left",
            MoveRight => "move_right",
            Aim => "aim",
            Fire => "fire",
            Interact => "interact",
            Knife => "knife",
            Reload => "reload",
            Phone => "phone",
            StepHold => "step_hold",
            TurnAround => "turn_around",
            StepForward => "step_forward",
            DodgeLeft => "dodge_left",
            DodgeRight => "dodge_right",
            Picture => "controls_picture",
            PrevPage => "previous_page",
            NextPage => "next_page",
            FloorUp => "floor_up",
            FloorDown => "floor_down",
        }
    }

    /// Main and second place, as in version 1.3.6.
    pub fn default(self, set: Set) -> [Option<Bind>; 2] {
        use Action::*;
        let pad = |b| [Some(Bind::Button(b)), None];
        let key = |k| [Some(Bind::Key(k)), None];
        let keys = |a, b| [Some(Bind::Key(a)), Some(Bind::Key(b))];
        match (set, self) {
            (Set::Controller, MoveForward | MoveBack | MoveLeft | MoveRight | StepHold) => [None; 2],
            (Set::Controller, Aim | FloorDown) => [Some(LeftTrigger), None],
            (Set::Controller, Fire | FloorUp) => [Some(RightTrigger), None],
            (Set::Controller, Interact) => pad(Button::A),
            (Set::Controller, Knife | PrevPage) => pad(Button::LeftShoulder),
            (Set::Controller, NextPage) => pad(Button::RightShoulder),
            (Set::Controller, Reload) => pad(Button::X),
            (Set::Controller, Phone) => [Some(Bind::Button(Button::Y)), Some(Bind::Button(Button::Start))],
            (Set::Controller, TurnAround) => pad(Button::DPadDown),
            (Set::Controller, StepForward) => pad(Button::DPadUp),
            (Set::Controller, DodgeLeft) => pad(Button::DPadLeft),
            (Set::Controller, DodgeRight) => pad(Button::DPadRight),
            (Set::Controller, Picture) => pad(Button::Back),
            (Set::Keyboard, MoveForward) => keys(K::W, K::Up),
            (Set::Keyboard, MoveBack) => keys(K::S, K::Down),
            (Set::Keyboard, MoveLeft) => keys(K::A, K::Left),
            (Set::Keyboard, MoveRight) => keys(K::D, K::Right),
            (Set::Keyboard, Aim) => [Some(Bind::Mouse(Mouse::Right)), None],
            (Set::Keyboard, Fire) => [Some(Bind::Mouse(Mouse::Left)), Some(Bind::Key(K::Space))],
            (Set::Keyboard, Interact) => key(K::E),
            (Set::Keyboard, Knife) => key(K::F),
            (Set::Keyboard, Reload) => key(K::R),
            (Set::Keyboard, Phone) => keys(K::Tab, K::Escape),
            (Set::Keyboard, StepHold) => keys(K::LShift, K::RShift),
            (Set::Keyboard, TurnAround | StepForward | DodgeLeft | DodgeRight) => [None; 2],
            (Set::Keyboard, Picture) => key(K::F1),
            (Set::Keyboard, PrevPage) => keys(K::Q, K::PageUp),
            (Set::Keyboard, NextPage) => keys(K::E, K::PageDown),
            (Set::Keyboard, FloorUp) => [Some(Bind::Sign(Sign::Plus)), None],
            (Set::Keyboard, FloorDown) => [Some(Bind::Sign(Sign::Minus)), None],
        }
    }

    /// This place never changes (Start and Esc open the phone).
    pub fn locked(self, place: usize) -> bool {
        self == Action::Phone && place == 1
    }

    fn clashes(self, other: Action) -> bool {
        self != other && self.group() == other.group()
    }

    /// The game's action for a step or a turn (11 forward, 12 back, 13 left,
    /// 14 right), and for a move with Shift held.
    pub fn step(self) -> Option<u32> {
        use Action::*;
        match self {
            MoveForward | StepForward => Some(11),
            MoveBack | TurnAround => Some(12),
            MoveLeft | DodgeLeft => Some(13),
            MoveRight | DodgeRight => Some(14),
            _ => None,
        }
    }

    /// It is held, so a wheel's notch can't do it.
    fn is_held(self) -> bool {
        use Action::*;
        matches!(self, MoveForward | MoveBack | MoveLeft | MoveRight | Aim | Fire | StepHold)
    }
}

/// Why a button can't be set.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    /// Guide, Share, Alt, volume and the like.
    System,
    /// Menus need it.
    Menus,
    /// The wheel can't be held.
    Wheel,
    /// Start and Esc (they cancel instead), or a place that never changes.
    Fixed,
    /// The other tab's.
    WrongDevice,
}

/// On a Steam Deck: why `b` can't be chosen for `a` (the page asks this beside
/// `Table::check`, with the Deck in hand). In menus Steam sends the right
/// trackpad's click as R3; the left trackpad's press only comes when Steam
/// doesn't have the controller.
pub fn refused_on_deck(a: Action, b: Bind) -> Option<Refused> {
    match b {
        Bind::Button(Button::RightStick) if a.group() == Group::Menus => Some(Refused::Menus),
        Bind::Button(Button::Touchpad) => Some(Refused::System),
        _ => None,
    }
}

/// The menus' own controls: directions, Select, Back.
pub fn fixed_in_menus(b: Bind) -> bool {
    match b {
        Bind::Button(b) => matches!(b, Button::A | Button::B | Button::Start | Button::DPadUp | Button::DPadDown | Button::DPadLeft | Button::DPadRight),
        OtherStick(_) => true,
        Bind::Key(k) => matches!(
            k,
            K::Up | K::Down | K::Left | K::Right | K::W | K::A | K::S | K::D | K::Return | K::KpEnter | K::Space | K::Backspace | K::Escape
        ),
        Bind::Mouse(m) => matches!(m, Mouse::Left | Mouse::Right),
        // (The wheel scrolls lists.)
        WheelUp | WheelDown => true,
        LeftTrigger | RightTrigger | Bind::Sign(_) => false,
    }
}

/// Fixed on a screen over the level (take, case full): the menus' controls, and
/// E, which is Select there.
fn fixed_over_level(b: Bind) -> bool {
    fixed_in_menus(b) || b == Bind::Key(K::E)
}

/// The system's keys, and keys SDL has no name of their own for (they
/// couldn't be saved).
fn system_key(k: K) -> bool {
    matches!(
        k,
        K::LAlt | K::RAlt | K::LGui | K::RGui | K::Mode | K::CapsLock
            | K::PrintScreen | K::SysReq | K::Power | K::Sleep | K::Wake
            | K::Mute | K::VolumeUp | K::VolumeDown
            | K::MediaPlay | K::MediaPause | K::MediaRecord | K::MediaFastForward | K::MediaRewind | K::MediaNextTrack
            | K::MediaPreviousTrack | K::MediaStop | K::MediaEject | K::MediaPlayPause | K::MediaSelect
    ) || key_named(k.name()) != Some(k)
}

/// The key SDL has this name for. Not `Scancode::from_name`: that one stops
/// the program at a name SDL knows and it doesn't ("Front").
pub fn key_named(name: &str) -> Option<K> {
    let name = std::ffi::CString::new(name).ok()?;
    let code = unsafe { sdl3::sys::keyboard::SDL_GetScancodeFromName(name.as_ptr()) };
    K::from_i32(code.0).filter(|&k| k != K::Unknown)
}

/// A face button by what it is printed as on this controller, or the other way
/// round: X and Y are places, and on a Switch controller (`switch`) the left
/// one is printed Y, the top one X.
pub fn printed(b: Button, switch: bool) -> Button {
    match b {
        Button::X if switch => Button::Y,
        Button::Y if switch => Button::X,
        _ => b,
    }
}

/// The stick that moves Leon in play.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Stick {
    #[default]
    Left,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AimMode {
    #[default]
    Hold,
    Toggle,
}

/// A row of the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    /// "Move with" on the controller: a choice of the stick.
    Stick,
    AimMode,
    Places(Action),
}

/// The page's rows for a set.
pub fn rows(set: Set) -> Vec<Row> {
    let mut v = Vec::new();
    if set == Set::Controller {
        v.push(Row::Stick);
    }
    for a in ACTIONS.into_iter().filter(|a| a.is_on(set)) {
        v.push(Row::Places(a));
        if a == Action::Aim {
            v.push(Row::AimMode);
        }
    }
    v
}

/// What a change did to another action.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Moved {
    pub action: Action,
    /// The button it has now where it lost one.
    pub got: Option<Bind>,
    /// What it has left: its main button, else its second one.
    pub left: Option<Bind>,
    /// It has no button at all any more.
    pub lost: bool,
}

/// One set of buttons.
#[derive(Clone, PartialEq, Debug)]
pub struct Table {
    set: Set,
    places: [[Option<Bind>; 2]; ACTIONS.len()],
    /// The controller's only.
    stick: Stick,
    aim_mode: AimMode,
}

impl Table {
    pub fn new(set: Set) -> Table {
        Table { set, places: ACTIONS.map(|a| a.default(set)), stick: Stick::default(), aim_mode: AimMode::default() }
    }

    pub fn set(&self) -> Set {
        self.set
    }

    pub fn stick(&self) -> Stick {
        self.stick
    }

    pub fn aim_mode(&self) -> AimMode {
        self.aim_mode
    }

    pub fn choose_stick(&mut self, stick: Stick) {
        if self.set == Set::Controller {
            self.stick = stick;
        }
    }

    pub fn choose_aim_mode(&mut self, mode: AimMode) {
        self.aim_mode = mode;
    }

    /// Main and second place.
    pub fn places(&self, a: Action) -> [Option<Bind>; 2] {
        self.places[a as usize]
    }

    /// The one a prompt shows: the main one, else the second. None: it has
    /// none (`working`: the pages' is found by glyphs.rs).
    pub fn shown(&self, a: Action) -> Option<Bind> {
        let [main, second] = self.places(a);
        main.or(second)
    }

    /// What does an action: its places. The pages of the phone must always be
    /// reached (this page is behind one of them): without any button of their
    /// own that the controller in use has (`can`) they keep the first of these
    /// that has nothing else to do in menus.
    pub fn working_with(&self, a: Action, can: impl Fn(Bind) -> bool) -> [Option<Bind>; 3] {
        let [main, second] = self.places(a);
        let own = |a| self.places(a).into_iter().flatten().any(&can);
        if !matches!(a, Action::PrevPage | Action::NextPage) || own(a) {
            return [main, second, None];
        }
        let b = Bind::Button;
        let (back, on): ([Bind; 4], [Bind; 4]) = match self.set {
            // (Y last: it closes the phone by default.)
            Set::Controller => (
                [b(Button::LeftShoulder), LeftTrigger, b(Button::X), b(Button::LeftStick)],
                [b(Button::RightShoulder), RightTrigger, b(Button::Back), b(Button::Y)],
            ),
            Set::Keyboard => ([K::Q, K::PageUp, K::F2, K::F4].map(Bind::Key), [K::E, K::PageDown, K::F3, K::F5].map(Bind::Key)),
        };
        let used = |b: Bind| ACTIONS.into_iter().any(|o| o.group() == Group::Menus && self.has(o, b));
        // (All four can be taken, by the other three actions: then one of the
        // other page's, not the one that stands in there.)
        let free = |mine: [Bind; 4], other: [Bind; 4], not: Option<Bind>| mine.into_iter().chain(other).find(|&b| !used(b) && Some(b) != not);
        let for_back = free(back, on, None);
        let stands = if a == Action::PrevPage { for_back } else { free(on, back, for_back.filter(|_| !own(Action::PrevPage))) };
        [main, second, stands]
    }

    /// The same, with the controller in use.
    pub fn working(&self, a: Action) -> [Option<Bind>; 3] {
        self.working_with(a, |b| actions::reaches(b, a.group()))
    }

    /// The one of them a prompt shows: the first the controller in use has.
    pub fn prompt(&self, a: Action) -> Option<Bind> {
        let all = self.working(a);
        all.into_iter().flatten().find(|&b| actions::reaches(b, a.group())).or(all.into_iter().flatten().next())
    }

    /// The pages' button that isn't one of their own (`working`).
    pub fn stands_in(&self, a: Action) -> Option<Bind> {
        self.working(a)[2]
    }

    pub fn has(&self, a: Action, b: Bind) -> bool {
        self.places(a).into_iter().flatten().any(|p| same(p, b))
    }

    /// The take screen's "Use": Reload's places that aren't one of that screen's
    /// own controls (those keep their job: B leaves). None of them: R, X.
    pub fn uses(&self) -> Vec<Bind> {
        let own = self.over_level(Action::Reload, &[]);
        if own.is_empty() { vec![self.places_by_default(Action::Reload)] } else { own }
    }

    /// What takes there beside the fixed Select: Interact's places, but not the
    /// menus' own controls nor what uses the item.
    pub fn takes(&self) -> Vec<Bind> {
        self.over_level(Action::Interact, &self.uses())
    }

    /// The full case's "Items": the phone's own place; if that is fixed there,
    /// Tab, Y.
    pub fn items(&self) -> Bind {
        let own = self.places(Action::Phone)[0].filter(|&b| !fixed_over_level(b) && actions::reaches(b, Group::Menus));
        own.unwrap_or(self.places_by_default(Action::Phone))
    }

    /// The phone's button closes it too, unless a page or a floor has it there,
    /// or it is one of the menus' own.
    pub fn closes(&self) -> Option<Bind> {
        let paged = |b| ACTIONS.into_iter().any(|a| a.group() == Group::Menus && self.working(a).into_iter().flatten().any(|p| same(p, b)));
        self.places(Action::Phone)[0].filter(|&b| !fixed_in_menus(b) && !paged(b) && actions::reaches(b, Group::Menus))
    }

    fn places_by_default(&self, a: Action) -> Bind {
        a.default(self.set)[0].expect("has a default")
    }

    fn over_level(&self, a: Action, not: &[Bind]) -> Vec<Bind> {
        self.places(a).into_iter().flatten().filter(|&b| !fixed_over_level(b) && !not.contains(&b) && actions::reaches(b, Group::Menus)).collect()
    }

    /// Whether `b` can be set for `a`.
    pub fn check(&self, a: Action, b: Bind) -> Result<(), Refused> {
        let keyboard = matches!(b, Bind::Key(_) | Bind::Mouse(_) | WheelUp | WheelDown | Bind::Sign(_));
        if keyboard != (self.set == Set::Keyboard) || !a.is_on(self.set) {
            return Err(Refused::WrongDevice);
        }
        match b {
            Bind::Button(Button::Guide | Button::Misc1) => return Err(Refused::System),
            Bind::Button(Button::Start) | Bind::Key(K::Escape) => return Err(Refused::Fixed),
            Bind::Key(k) if system_key(k) => return Err(Refused::System),
            // (Only the floors start on one; a page key can get it in a swap.)
            Bind::Sign(_) if a.group() == Group::Play => return Err(Refused::Fixed),
            _ => {}
        }
        if a.group() == Group::Menus && fixed_in_menus(b) {
            return Err(Refused::Menus);
        }
        if a.is_held() && matches!(b, WheelUp | WheelDown) {
            return Err(Refused::Wheel);
        }
        Ok(())
    }

    /// Another action has `b`, and can't share it with `a`.
    fn taken(&self, a: Action, b: Bind) -> bool {
        ACTIONS.into_iter().any(|o| a.clashes(o) && self.has(o, b))
    }

    /// A key with + or - on it is that sign for the floors, as by default.
    fn as_sign(a: Action, b: Bind) -> Bind {
        match b {
            Bind::Key(k) if matches!(a, Action::FloorUp | Action::FloorDown) => sign_on(k).map_or(b, Bind::Sign),
            _ => b,
        }
    }

    /// `b` is set for `a`, in its main (0) or second (1) place. An action that
    /// had it gets the button this place gives up, if it can take that; else
    /// its place is empty. The page's order. `b` in the action's own other
    /// place: the two change places.
    pub fn put(&mut self, a: Action, place: usize, b: Bind) -> Result<Vec<Moved>, Refused> {
        self.check(a, b)?;
        if a.locked(place) {
            return Err(Refused::Fixed);
        }
        let b = Table::as_sign(a, b);
        let own = &mut self.places[a as usize];
        if own[1 - place].is_some_and(|o| same(o, b)) {
            own.swap(0, 1);
            return Ok(Vec::new());
        }
        let old = own[place].replace(b);
        let mut moved = Vec::new();
        let losing: Vec<Action> = ACTIONS.into_iter().filter(|&o| a.clashes(o) && self.has(o, b)).collect();
        for o in losing {
            let mut got = None;
            for at in 0..2 {
                if self.places(o)[at].is_some_and(|p| same(p, b)) {
                    self.places[o as usize][at] = None;
                    let new = old.map(|old| Table::as_sign(o, old)).filter(|&old| self.check(o, old).is_ok() && !self.has(o, old) && !self.taken(o, old));
                    self.places[o as usize][at] = new;
                    got = got.or(new);
                }
            }
            let left = self.shown(o);
            moved.push(Moved { action: o, got, left, lost: left.is_none() });
        }
        Ok(moved)
    }

    /// Empties a place. False: it was empty, or never changes.
    pub fn clear(&mut self, a: Action, place: usize) -> bool {
        !a.locked(place) && self.places[a as usize][place].take().is_some()
    }

    /// The row isn't at its default.
    pub fn changed(&self, row: Row) -> bool {
        match row {
            Row::Stick => self.stick != Stick::default(),
            Row::AimMode => self.aim_mode != AimMode::default(),
            Row::Places(a) => self.places(a) != a.default(self.set),
        }
    }

    /// Puts one row back. Its buttons are taken from the actions that have them
    /// now, as in `put`.
    pub fn reset_row(&mut self, row: Row) -> Vec<Moved> {
        let mut moved: Vec<Moved> = Vec::new();
        match row {
            Row::Stick => self.stick = Stick::default(),
            Row::AimMode => self.aim_mode = AimMode::default(),
            Row::Places(a) => {
                for (place, b) in a.default(self.set).into_iter().enumerate().filter(|p| !a.locked(p.0)) {
                    match b {
                        Some(b) if self.places(a)[place] != Some(b) => moved.extend(self.put(a, place, b).unwrap_or_default()),
                        Some(_) => {}
                        None => {
                            self.clear(a, place);
                        }
                    }
                }
            }
        }
        // (Both places may have taken one from the same action: said once, as it
        // is now.)
        let mut each: Vec<Moved> = Vec::new();
        for m in moved {
            match each.iter_mut().find(|e| e.action == m.action) {
                Some(e) => e.got = m.got.or(e.got),
                None => each.push(m),
            }
        }
        for m in &mut each {
            m.got = m.got.filter(|&b| self.has(m.action, b));
            m.left = self.shown(m.action);
            m.lost = m.left.is_none();
        }
        each
    }

    /// Puts the whole set back, its choices included.
    pub fn reset(&mut self) {
        *self = Table::new(self.set);
    }

    pub fn is_default(&self) -> bool {
        *self == Table::new(self.set)
    }

    // ---- The file.

    fn section(set: Set) -> &'static str {
        match set {
            Set::Controller => "controller",
            Set::Keyboard => "keyboard",
        }
    }

    /// The set as `v` has it. What it says wins over a default, and between two
    /// in it the first one of the page; the other's place is empty.
    fn from_json(set: Set, v: Option<&Value>) -> Table {
        let mut t = Table::new(set);
        let Some(v) = v.and_then(Value::as_object) else { return t };
        if set == Set::Controller && v.get("move").and_then(Value::as_str) == Some("right_stick") {
            t.stick = Stick::Right;
        }
        if v.get("aim_mode").and_then(Value::as_str) == Some("toggle") {
            t.aim_mode = AimMode::Toggle;
        }
        let given = ACTIONS.map(|a| v.get(a.name()).filter(|_| a.is_on(set)).and_then(|v| t.read(a, v)));
        t.places = [[None; 2]; ACTIONS.len()];
        for from_file in [true, false] {
            for a in ACTIONS.into_iter().filter(|&a| given[a as usize].is_some() == from_file) {
                for (place, b) in given[a as usize].unwrap_or(a.default(set)).into_iter().enumerate() {
                    let b = b.map(|b| Table::as_sign(a, b));
                    if b.is_some_and(|b| !t.has(a, b) && !t.taken(a, b)) {
                        t.places[a as usize][place] = b;
                    }
                }
            }
        }
        t
    }

    /// An action's places in the file. None: not something this version takes.
    fn read(&self, a: Action, v: &Value) -> Option<[Option<Bind>; 2]> {
        let list = v.as_array().filter(|l| (1..=2).contains(&l.len()))?;
        let mut places = [None; 2];
        for (place, v) in list.iter().enumerate().filter(|p| !a.locked(p.0)) {
            if !v.is_null() {
                let b = Bind::from_name(self.set, v.as_str()?)?;
                self.check(a, b).ok()?;
                places[place] = Some(b);
            }
        }
        if a.locked(1) {
            places[1] = a.default(self.set)[1];
        }
        Some(places)
    }

    /// Writes what isn't the default into `out`, and takes out what is. What
    /// another version wrote stays: names this one doesn't know, and values it
    /// can't read while that row is at its default.
    fn to_json(&self, out: &mut Map<String, Value>) {
        let mut keep = |name: &str, value: Option<Value>, known: &dyn Fn(&Value) -> bool| match value {
            Some(v) => {
                out.insert(name.into(), v);
            }
            None if out.get(name).is_some_and(known) => {
                out.remove(name);
            }
            None => {}
        };
        if self.set == Set::Controller {
            let v = (self.stick == Stick::Right).then(|| "right_stick".into());
            keep("move", v, &|v| matches!(v.as_str(), Some("left_stick" | "right_stick")));
        }
        let v = (self.aim_mode == AimMode::Toggle).then(|| "toggle".into());
        keep("aim_mode", v, &|v| matches!(v.as_str(), Some("hold" | "toggle")));
        for a in ACTIONS.into_iter().filter(|a| a.is_on(self.set)) {
            let v = self.changed(Row::Places(a)).then(|| {
                let own = self.places(a).into_iter().enumerate().filter(|p| !a.locked(p.0));
                Value::Array(own.map(|p| p.1.map_or(Value::Null, |b| b.name().into())).collect())
            });
            keep(a.name(), v, &|v| self.read(a, v).is_some());
        }
    }
}

const BUTTONS: [(Button, &str); 21] = [
    (Button::A, "a"),
    (Button::B, "b"),
    (Button::X, "x"),
    (Button::Y, "y"),
    (Button::Back, "back"),
    (Button::Guide, "guide"),
    (Button::Start, "start"),
    (Button::LeftStick, "left_stick"),
    (Button::RightStick, "right_stick"),
    (Button::LeftShoulder, "left_shoulder"),
    (Button::RightShoulder, "right_shoulder"),
    (Button::DPadUp, "dp_up"),
    (Button::DPadDown, "dp_down"),
    (Button::DPadLeft, "dp_left"),
    (Button::DPadRight, "dp_right"),
    (Button::Misc1, "misc1"),
    (Button::Paddle1, "paddle1"),
    (Button::Paddle2, "paddle2"),
    (Button::Paddle3, "paddle3"),
    (Button::Paddle4, "paddle4"),
    (Button::Touchpad, "touchpad"),
];

const OTHERS: [(Bind, &str); 6] = [
    (LeftTrigger, "left_trigger"),
    (RightTrigger, "right_trigger"),
    (OtherStick(Dir::Up), "other_stick_up"),
    (OtherStick(Dir::Down), "other_stick_down"),
    (OtherStick(Dir::Left), "other_stick_left"),
    (OtherStick(Dir::Right), "other_stick_right"),
];

const MOUSE: [(Bind, &str); 9] = [
    (Bind::Mouse(Mouse::Left), "MouseLeft"),
    (Bind::Mouse(Mouse::Right), "MouseRight"),
    (Bind::Mouse(Mouse::Middle), "MouseMiddle"),
    (Bind::Mouse(Mouse::Side1), "MouseSide1"),
    (Bind::Mouse(Mouse::Side2), "MouseSide2"),
    (WheelUp, "WheelUp"),
    (WheelDown, "WheelDown"),
    (Bind::Sign(Sign::Plus), "Sign+"),
    (Bind::Sign(Sign::Minus), "Sign-"),
];

impl Bind {
    /// Its name in the file: a controller's as `--key=..:Pad:` has them, with
    /// "_" between the words; a key's is SDL's name of the place on the
    /// keyboard, not of the letter printed there.
    pub fn name(self) -> &'static str {
        let of = |list: &[(Bind, &'static str)]| list.iter().find(|e| e.0 == self).map(|e| e.1);
        match self {
            Bind::Button(b) => BUTTONS.iter().find(|e| e.0 == b).map_or("", |e| e.1),
            Bind::Key(k) => k.name(),
            _ => of(&OTHERS).or_else(|| of(&MOUSE)).unwrap_or(""),
        }
    }

    pub fn from_name(set: Set, name: &str) -> Option<Bind> {
        let of = |list: &[(Bind, &str)], same: &dyn Fn(&str) -> bool| list.iter().find(|e| same(e.1)).map(|e| e.0);
        match set {
            Set::Controller => {
                // (Also without the "_", as `--key` has them.)
                let plain = |s: &str| s.to_ascii_lowercase().replace('_', "").replace("dpad", "dp");
                let same = |n: &str| plain(n) == plain(name);
                BUTTONS.iter().find(|e| same(e.1)).map(|e| Bind::Button(e.0)).or_else(|| of(&OTHERS, &same))
            }
            Set::Keyboard => of(&MOUSE, &|n| n.eq_ignore_ascii_case(name)).or_else(|| key_named(name).map(Bind::Key)),
        }
    }
}

/// Both sets.
#[derive(Clone, PartialEq, Debug)]
pub struct Bindings {
    pub controller: Table,
    pub keyboard: Table,
}

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings { controller: Table::new(Set::Controller), keyboard: Table::new(Set::Keyboard) }
    }
}

impl Bindings {
    pub fn of(&self, set: Set) -> &Table {
        match set {
            Set::Controller => &self.controller,
            Set::Keyboard => &self.keyboard,
        }
    }

    pub fn of_mut(&mut self, set: Set) -> &mut Table {
        match set {
            Set::Controller => &mut self.controller,
            Set::Keyboard => &mut self.keyboard,
        }
    }

    /// From the file's "controls".
    fn from_json(v: Option<&Value>) -> Bindings {
        let part = |set| Table::from_json(set, v.and_then(|v| v.get(Table::section(set))));
        Bindings { controller: part(Set::Controller), keyboard: part(Set::Keyboard) }
    }

    /// The file's "controls", from what it is now (`old`). None: nothing to
    /// write.
    fn to_json(&self, old: Option<Value>) -> Option<Value> {
        let mut out = match old {
            Some(Value::Object(m)) => m,
            // (Of another kind: another version's, until there is something of ours.)
            Some(v) if *self == Bindings::default() => return Some(v),
            _ => Map::new(),
        };
        for set in SETS {
            let name = Table::section(set);
            let mut part = match out.remove(name) {
                Some(Value::Object(m)) => m,
                Some(v) if self.of(set).is_default() => {
                    out.insert(name.into(), v);
                    continue;
                }
                _ => Map::new(),
            };
            self.of(set).to_json(&mut part);
            if !part.is_empty() {
                out.insert(name.into(), part.into());
            }
        }
        (!out.is_empty()).then(|| out.into())
    }

    /// RED_BIND over `self`, as if the file had it.
    pub fn with_test(&self, text: &str) -> Bindings {
        let mut v = self.to_json(None).unwrap_or_else(|| Map::new().into());
        for e in text.split(';').map(str::trim).filter(|e| !e.is_empty()) {
            let parts = e.split_once('=').and_then(|(name, to)| Some((name.trim().split_once('.')?, to.trim())));
            let set = parts.and_then(|p| SETS.into_iter().find(|&s| Table::section(s) == p.0 .0));
            let (Some(((_, name), to)), Some(set)) = (parts, set) else {
                println!("RED_BIND: {e:?} isn't controller.<action>=<button> or keyboard.<action>=<key>");
                continue;
            };
            let value = if matches!(name, "move" | "aim_mode") {
                Value::from(to)
            } else {
                Value::Array(to.split(',').map(|b| if b.trim() == "-" { Value::Null } else { b.trim().into() }).collect())
            };
            let known = ACTIONS.into_iter().find(|a| a.name() == name && a.is_on(set));
            if !matches!(value, Value::String(_)) && known.is_none_or(|a| self.of(set).read(a, &value).is_none()) {
                println!("RED_BIND: {e:?} can't be set");
                continue;
            }
            v[Table::section(set)][name] = value;
        }
        Bindings::from_json(Some(&v))
    }
}

// ---- The ones in use.

#[cfg(not(test))]
static NOW: RwLock<Option<Arc<Bindings>>> = RwLock::new(None);

// (Tests run beside each other: each has its own.)
#[cfg(test)]
thread_local!(static NOW: RwLock<Option<Arc<Bindings>>> = const { RwLock::new(None) });

fn with_now<T>(f: impl FnOnce(&RwLock<Option<Arc<Bindings>>>) -> T) -> T {
    #[cfg(not(test))]
    return f(&NOW);
    #[cfg(test)]
    NOW.with(f)
}

/// How often they changed: what was made for the old ones is made again.
static VERSION: AtomicU32 = AtomicU32::new(0);

pub fn version() -> u32 {
    VERSION.load(Relaxed)
}

pub fn set_now(b: Bindings) {
    with_now(|n| *n.write().unwrap() = Some(Arc::new(b)));
    VERSION.fetch_add(1, Relaxed);
}

/// The file's name for them.
const FILE_KEY: &str = "controls";

/// At start, after `settings::start`.
pub fn start() {
    let mut b = Bindings::from_json(settings::other(FILE_KEY).as_ref());
    if let Ok(text) = std::env::var("RED_BIND") {
        b = b.with_test(&text);
    }
    if b != Bindings::default() {
        println!("controls: {}", b.to_json(None).unwrap_or_default());
    }
    with_now(|n| *n.write().unwrap() = Some(Arc::new(b)));
}

pub fn now() -> Arc<Bindings> {
    with_now(|n| {
        if let Some(b) = n.read().unwrap().as_ref() {
            return b.clone();
        }
        n.write().unwrap().get_or_insert_with(Default::default).clone()
    })
}

/// Changes them: counts at once, and the file gets it a second later or when
/// the page closes (`settings::write_now`). `t`: the time.
pub fn change<T>(t: f64, f: impl FnOnce(&mut Bindings) -> T) -> T {
    let was = now();
    let mut b = (*was).clone();
    let out = f(&mut b);
    if b != *was {
        settings::set_other(FILE_KEY, b.to_json(settings::other(FILE_KEY)), t);
        set_now(b);
    }
    out
}

/// RED_BIND_AT=F:...: RED_BIND's changes at presented frame F.
pub fn test_change(frame: u64) {
    static AT: std::sync::Mutex<Option<Option<(u64, String)>>> = std::sync::Mutex::new(None);
    let mut at = AT.lock().unwrap();
    let due = at.get_or_insert_with(|| {
        let v = std::env::var("RED_BIND_AT").ok()?;
        let (f, text) = v.split_once(':')?;
        Some((f.parse().ok()?, text.to_string()))
    });
    if let Some((_, text)) = due.take_if(|d| frame >= d.0) {
        set_now(now().with_test(&text));
        println!("test: controls {}, frame {frame}", now().to_json(None).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use Set::{Controller, Keyboard};

    const LB: Bind = Bind::Button(Button::LeftShoulder);
    const X: Bind = Bind::Button(Button::X);
    const B: Bind = Bind::Button(Button::B);
    const UP: Bind = Bind::Button(Button::DPadUp);
    const Y: Bind = Bind::Button(Button::Y);

    fn key(k: K) -> Bind {
        Bind::Key(k)
    }

    /// No two actions of a group have the same button, no refused button is
    /// set, the fixed ones are there, and the phone's pages can be turned.
    fn sound(t: &Table) {
        for a in ACTIONS.into_iter().filter(|a| a.is_on(t.set)) {
            for (place, b) in t.places(a).into_iter().enumerate() {
                let Some(b) = b else { continue };
                assert!(!t.taken(a, b), "{a:?} {b:?} clashes: {t:?}");
                assert!(a.locked(place) || t.check(a, b).is_ok(), "{a:?} has {b:?}");
            }
            let [x, y] = t.places(a);
            assert!(!x.zip(y).is_some_and(|(x, y)| same(x, y)), "{a:?} twice {x:?}");
        }
        assert_eq!(t.places(Action::Phone)[1], Action::Phone.default(t.set)[1]);
        assert!(t.set == Keyboard || t.places(Action::StepHold) == [None; 2]);
        // With any controller: one with every button, one without paddles.
        let extra = |b| matches!(b, Bind::Button(Button::Paddle1 | Button::Paddle2 | Button::Paddle3 | Button::Paddle4 | Button::Touchpad));
        for all in [true, false] {
            let can = |b| all || !extra(b);
            let works = |a| t.working_with(a, can).into_iter().flatten().filter(|&b| can(b)).collect::<Vec<_>>();
            let (back, on) = (works(Action::PrevPage), works(Action::NextPage));
            assert!(!back.is_empty() && !on.is_empty(), "{t:?}");
            for &b in back.iter().chain(&on) {
                assert!(!fixed_in_menus(b), "{b:?}");
            }
            assert!(back.iter().all(|&b| !on.iter().any(|&o| same(o, b))), "{back:?} {on:?}");
            for floor in [Action::FloorUp, Action::FloorDown] {
                assert!(back.iter().chain(&on).all(|&b| !t.has(floor, b)));
            }
        }
        // The take screen: one use, and nothing does two things.
        let (uses, takes) = (t.uses(), t.takes());
        assert!(!uses.is_empty() && takes.iter().all(|b| !uses.contains(b)));
        assert!(uses.iter().chain(&takes).chain([&t.items()]).all(|&b| !fixed_over_level(b)));
    }

    /// Everything that can be pressed.
    fn all(set: Set) -> Vec<Bind> {
        match set {
            Controller => BUTTONS.iter().map(|e| Bind::Button(e.0)).chain(OTHERS.iter().map(|e| e.0)).collect(),
            Keyboard => (0..400).filter_map(K::from_i32).map(Bind::Key).chain(MOUSE.iter().map(|e| e.0)).collect(),
        }
    }

    #[test]
    fn r3_in_menus_on_a_deck() {
        let r3 = Bind::Button(Button::RightStick);
        assert_eq!((refused_on_deck(Action::NextPage, r3), refused_on_deck(Action::Knife, r3)), (Some(Refused::Menus), None));
        assert_eq!(refused_on_deck(Action::NextPage, Bind::Button(Button::LeftStick)), None);
        // The left trackpad's press, in both groups; the file (a PS5's) keeps it.
        let pad = Bind::Button(Button::Touchpad);
        assert_eq!([Action::NextPage, Action::Knife].map(|a| refused_on_deck(a, pad)), [Some(Refused::System); 2]);
        assert_eq!([Action::NextPage, Action::Knife].map(|a| Table::new(Controller).check(a, pad)), [Ok(()); 2]);
    }

    #[test]
    fn defaults_are_sound() {
        for (i, a) in ACTIONS.into_iter().enumerate() {
            assert_eq!(a as usize, i);
        }
        for set in SETS {
            sound(&Table::new(set));
            assert!(Table::new(set).is_default());
        }
        assert_eq!((rows(Controller).len(), rows(Keyboard).len()), (17, 21));
        assert_eq!(rows(Controller)[..3], [Row::Stick, Row::Places(Action::Aim), Row::AimMode]);
        assert_eq!(rows(Keyboard)[4..6], [Row::Places(Action::Aim), Row::AimMode]);
    }

    #[test]
    fn a_used_button_swaps() {
        let mut t = Table::new(Controller);
        assert_eq!(t.put(Action::Reload, 0, LB), Ok(vec![Moved { action: Action::Knife, got: Some(X), left: Some(X), lost: false }]));
        assert_eq!((t.shown(Action::Reload), t.shown(Action::Knife)), (Some(LB), Some(X)));
        // LB is still Previous page's in menus.
        assert_eq!(t.shown(Action::PrevPage), Some(LB));
        // Into an empty place: the other action's is empty then.
        assert_eq!(t.put(Action::Interact, 1, X), Ok(vec![Moved { action: Action::Knife, got: None, left: None, lost: true }]));
        assert_eq!(t.shown(Action::Knife), None);
        // The same action's other place: they change round.
        assert_eq!(t.put(Action::Interact, 0, X), Ok(vec![]));
        assert_eq!(t.places(Action::Interact), [Some(X), Some(Bind::Button(Button::A))]);
        // Itself again.
        assert_eq!(t.put(Action::Interact, 0, X), Ok(vec![]));
        sound(&t);
        // Back: the row takes its button again, in both directions.
        assert_eq!(t.reset_row(Row::Places(Action::Reload)), vec![Moved { action: Action::Interact, got: Some(LB), left: Some(LB), lost: false }]);
        assert_eq!(t.reset_row(Row::Places(Action::Interact)), vec![]);
        assert_eq!(t.reset_row(Row::Places(Action::Knife)), vec![]);
        assert!(t.is_default());
    }

    #[test]
    fn what_cant_be_given_back() {
        // Aim can't take the wheel.
        let mut t = Table::new(Keyboard);
        t.put(Action::Knife, 0, WheelUp).unwrap();
        assert_eq!(t.put(Action::Knife, 0, Bind::Mouse(Mouse::Right)), Ok(vec![Moved { action: Action::Aim, got: None, left: None, lost: true }]));
        // It has a second one: not lost.
        assert_eq!(t.put(Action::Reload, 1, key(K::Space)), Ok(vec![Moved { action: Action::Fire, got: None, left: Some(Bind::Mouse(Mouse::Left)), lost: false }]));
        sound(&t);
        t.reset();
        assert!(t.is_default());
    }

    #[test]
    fn refused() {
        let (pad, kbm) = (Table::new(Controller), Table::new(Keyboard));
        for (t, a, b, why) in [
            (&pad, Action::Knife, Bind::Button(Button::Guide), Refused::System),
            (&pad, Action::NextPage, Bind::Button(Button::Misc1), Refused::System),
            (&pad, Action::Knife, Bind::Button(Button::Start), Refused::Fixed),
            (&pad, Action::Knife, key(K::G), Refused::WrongDevice),
            (&pad, Action::MoveLeft, X, Refused::WrongDevice),
            (&pad, Action::StepHold, X, Refused::WrongDevice),
            (&pad, Action::FloorUp, UP, Refused::Menus),
            (&pad, Action::FloorUp, OtherStick(Dir::Left), Refused::Menus),
            (&pad, Action::NextPage, B, Refused::Menus),
            (&kbm, Action::Knife, key(K::LAlt), Refused::System),
            (&kbm, Action::Knife, key(K::VolumeUp), Refused::System),
            (&kbm, Action::Knife, key(K::CapsLock), Refused::System),
            (&kbm, Action::Knife, key(K::Escape), Refused::Fixed),
            (&kbm, Action::PrevPage, key(K::W), Refused::Menus),
            (&kbm, Action::PrevPage, Bind::Mouse(Mouse::Left), Refused::Menus),
            (&kbm, Action::PrevPage, WheelUp, Refused::Menus),
            (&kbm, Action::Aim, WheelUp, Refused::Wheel),
            (&kbm, Action::Fire, WheelDown, Refused::Wheel),
            (&kbm, Action::StepHold, WheelDown, Refused::Wheel),
            (&kbm, Action::MoveBack, WheelDown, Refused::Wheel),
            (&kbm, Action::Knife, Bind::Sign(Sign::Plus), Refused::Fixed),
        ] {
            assert_eq!(t.check(a, b), Err(why), "{a:?} {b:?}");
            assert_eq!(t.clone().put(a, 0, b), Err(why));
        }
        for (t, a, b) in [
            (&pad, Action::Knife, B),
            (&pad, Action::Knife, Bind::Button(Button::Touchpad)),
            (&pad, Action::Fire, OtherStick(Dir::Left)),
            (&kbm, Action::Knife, WheelUp),
            (&kbm, Action::Knife, key(K::W)),
            (&kbm, Action::Aim, key(K::LCtrl)),
            (&kbm, Action::PrevPage, key(K::E)),
            (&kbm, Action::PrevPage, Bind::Mouse(Mouse::Side1)),
        ] {
            assert_eq!(t.check(a, b), Ok(()), "{a:?} {b:?}");
        }
        // The phone's Start stays.
        let mut t = Table::new(Controller);
        assert_eq!(t.put(Action::Phone, 1, B), Err(Refused::Fixed));
        assert!(!t.clear(Action::Phone, 1) && t.clear(Action::Phone, 0) && !t.clear(Action::Phone, 0));
        assert_eq!(t.shown(Action::Phone), Some(Bind::Button(Button::Start)));
    }

    /// The Map's floors: any key with the sign on it, until one is chosen.
    #[test]
    fn floors_by_the_printed_sign() {
        let plus = Bind::Sign(Sign::Plus);
        assert!(is_key(plus, K::Equals) && is_key(plus, K::KpPlus) && !is_key(plus, K::Minus) && !is_key(plus, K::G));
        assert!(is_key(Bind::Sign(Sign::Minus), K::KpMinus));
        // Choosing a key with that sign is the default again, and writes nothing.
        let mut b = Bindings::default();
        for k in [K::Equals, K::KpPlus] {
            assert_eq!(b.keyboard.put(Action::FloorUp, 0, key(k)), Ok(vec![]));
            assert!(b.keyboard.is_default());
        }
        // A page key takes it from the floor; a second key beside the sign is saved.
        assert_eq!(b.keyboard.put(Action::PrevPage, 1, key(K::Equals)), Ok(vec![Moved { action: Action::FloorUp, got: Some(key(K::PageUp)), left: Some(key(K::PageUp)), lost: false }]));
        sound(&b.keyboard);
        assert_eq!(b.keyboard.reset_row(Row::Places(Action::FloorUp)), vec![Moved { action: Action::PrevPage, got: Some(key(K::PageUp)), left: Some(key(K::Q)), lost: false }]);
        assert!(b.keyboard.is_default());
        b.keyboard.put(Action::FloorDown, 1, key(K::G)).unwrap();
        let v = b.to_json(None);
        assert_eq!(v, Some(json!({ "keyboard": { "floor_down": ["Sign-", "G"] } })));
        assert_eq!(Bindings::from_json(v.as_ref()), b);
    }

    /// What does what on the screens over the level.
    #[test]
    fn over_the_level() {
        let (r, x) = (key(K::R), X);
        let mut k = Table::new(Keyboard);
        let mut p = Table::new(Controller);
        assert_eq!((k.uses(), k.takes(), k.items(), k.closes()), (vec![r], vec![], key(K::Tab), Some(key(K::Tab))));
        assert_eq!((p.uses(), p.takes(), p.items(), p.closes()), (vec![x], vec![], Y, Some(Y)));
        // Reload on Space, which is Select there: R still uses.
        k.put(Action::Reload, 0, key(K::Space)).unwrap();
        assert_eq!(k.uses(), [r]);
        // Interact on R then: R uses, it doesn't take.
        k.put(Action::Interact, 0, r).unwrap();
        assert_eq!((k.uses(), k.takes()), (vec![r], vec![]));
        // Interact on a key of its own takes too; on B it doesn't.
        k.put(Action::Interact, 0, key(K::G)).unwrap();
        assert_eq!(k.takes(), [key(K::G)]);
        p.put(Action::Interact, 0, B).unwrap();
        assert_eq!(p.takes(), []);
        // The phone on Enter: Tab for Items, and Esc alone closes the phone.
        k.put(Action::Phone, 0, key(K::Return)).unwrap();
        assert_eq!((k.items(), k.closes()), (key(K::Tab), None));
        // On a page's button the page wins.
        p.put(Action::Phone, 0, LB).unwrap();
        assert_eq!((p.items(), p.closes()), (LB, None));
        k.put(Action::Phone, 0, key(K::KpPlus)).unwrap();
        assert_eq!(k.closes(), None);
    }

    /// The phone's pages keep a button, and not one that is used.
    #[test]
    fn pages_always_turn() {
        let mut t = Table::new(Controller);
        for (a, p) in [(Action::PrevPage, 0), (Action::PrevPage, 1), (Action::NextPage, 0)] {
            t.clear(a, p);
        }
        let rb = Bind::Button(Button::RightShoulder);
        assert_eq!((t.working(Action::PrevPage), t.working(Action::NextPage)), ([None, None, Some(LB)], [None, None, Some(rb)]));
        t.put(Action::FloorUp, 0, LB).unwrap();
        assert_eq!((t.working(Action::PrevPage)[2], t.shown(Action::PrevPage)), (Some(X), None));
        // Everything on the floors: the other page's, never the same for both.
        for (a, p, b) in [(Action::FloorUp, 0, LB), (Action::FloorUp, 1, LeftTrigger), (Action::FloorDown, 0, X), (Action::FloorDown, 1, Bind::Button(Button::LeftStick))] {
            t.put(a, p, b).unwrap();
        }
        assert_eq!((t.stands_in(Action::PrevPage), t.stands_in(Action::NextPage)), (Some(rb), Some(RightTrigger)));
        sound(&t);
        // Y stands in only when nothing else is left.
        let mut t = Table::new(Controller);
        t.clear(Action::NextPage, 0);
        for (a, p, b) in [(Action::PrevPage, 1, rb), (Action::FloorDown, 1, Bind::Button(Button::Back))] {
            t.put(a, p, b).unwrap();
        }
        assert_eq!(t.stands_in(Action::NextPage), Some(Y));
        assert_eq!(t.closes(), None);
    }

    /// Pages on buttons only some controllers have: on the others the first
    /// free one does it too, on a controller with them it doesn't.
    #[test]
    fn pages_on_buttons_not_every_controller_has() {
        let (paddle, pad) = (Bind::Button(Button::Paddle2), Bind::Button(Button::Touchpad));
        let mut t = Table::new(Controller);
        t.put(Action::PrevPage, 0, paddle).unwrap();
        t.put(Action::PrevPage, 1, pad).unwrap();
        let none = |b| b != paddle && b != pad;
        assert_eq!(t.working_with(Action::PrevPage, none), [Some(paddle), Some(pad), Some(LB)]);
        assert_eq!(t.working_with(Action::PrevPage, |b| b != paddle), [Some(paddle), Some(pad), None]);
        // (No forced controller: an Xbox pad without paddles.)
        assert_eq!((t.prompt(Action::PrevPage), t.stands_in(Action::PrevPage)), (Some(LB), Some(LB)));
        t.put(Action::PrevPage, 1, Bind::Button(Button::LeftStick)).unwrap();
        assert_eq!((t.prompt(Action::PrevPage), t.stands_in(Action::PrevPage)), (Some(Bind::Button(Button::LeftStick)), None));
        // Any other action keeps to its own, and shows them.
        t.put(Action::Reload, 0, paddle).unwrap();
        t.clear(Action::Reload, 1);
        assert_eq!((t.working(Action::Reload), t.prompt(Action::Reload)), ([Some(paddle), None, None], Some(paddle)));
    }

    #[test]
    fn switch_letters() {
        assert_eq!([Button::X, Button::Y, Button::A].map(|b| printed(b, true)), [Button::Y, Button::X, Button::A]);
        assert_eq!([Button::X, Button::Y, Button::A].map(|b| printed(b, false)), [Button::X, Button::Y, Button::A]);
    }

    #[test]
    fn names_go_both_ways() {
        for set in SETS {
            for b in all(set) {
                // (A key without a name of its own can't be set.)
                let refused = matches!(b, Bind::Key(k) if system_key(k));
                assert!(refused || Bind::from_name(set, b.name()) == Some(b), "{b:?} {:?}", b.name());
            }
        }
        // The key beside the left Shift on European keyboards, and the usual ones.
        for k in [K::NonUsBackslash, K::Semicolon, K::Comma, K::Kp5, K::KpEnter, K::RCtrl, K::Grave, K::Minus] {
            assert!(!system_key(k), "{k:?} {:?}", k.name());
        }
        for name in ["leftshoulder", "left_shoulder", "LEFT_SHOULDER"] {
            assert_eq!(Bind::from_name(Controller, name), Some(LB));
        }
        for name in ["dpup", "dp_up", "dpad_up"] {
            assert_eq!(Bind::from_name(Controller, name), Some(UP));
        }
    }

    /// A small generator: the same changes at every run.
    fn dice(seed: &mut u64) -> usize {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        (*seed >> 16) as usize
    }

    #[test]
    fn random_changes_never_clash() {
        let mut seed = 0x1234_5678_9abc_def1;
        for set in SETS {
            let (binds, rows) = (all(set), rows(set));
            let mut b = Bindings::default();
            for i in 0..60_000 {
                let t = b.of_mut(set);
                let a = ACTIONS[dice(&mut seed) % ACTIONS.len()];
                let place = dice(&mut seed) % 2;
                match dice(&mut seed) % 12 {
                    0 => {
                        t.clear(a, place);
                    }
                    1 => {
                        let row = rows[dice(&mut seed) % rows.len()];
                        let was = t.clone();
                        let moved = t.reset_row(row);
                        assert!(!t.changed(row), "{row:?}");
                        // Every other action that has something else now is told, once.
                        for o in ACTIONS.into_iter().filter(|&o| row != Row::Places(o)) {
                            let told: Vec<_> = moved.iter().filter(|m| m.action == o).collect();
                            assert_eq!(told.len(), (t.places(o) != was.places(o)) as usize, "{row:?} {o:?}");
                            assert!(told.iter().all(|m| m.left == t.shown(o) && m.lost == m.left.is_none() && m.got.is_none_or(|b| t.has(o, b))));
                        }
                    }
                    2 => t.choose_aim_mode([AimMode::Hold, AimMode::Toggle][place]),
                    3 => t.choose_stick([Stick::Left, Stick::Right][place]),
                    4 if i % 500 == 0 => t.reset(),
                    _ => {
                        let new = binds[dice(&mut seed) % binds.len()];
                        let was = t.clone();
                        match t.put(a, place, new) {
                            Ok(moved) => {
                                assert!(t.places(a)[place].is_some_and(|b| same(b, new)));
                                for m in &moved {
                                    assert!(!t.has(m.action, new) && m.lost == t.shown(m.action).is_none());
                                    assert!(m.got.is_none_or(|g| was.places(a)[place].is_some_and(|w| same(w, g)) && t.has(m.action, g)));
                                }
                                // Nobody else changed.
                                for o in ACTIONS.into_iter().filter(|&o| o != a && !moved.iter().any(|m| m.action == o)) {
                                    assert_eq!(t.places(o), was.places(o));
                                }
                            }
                            Err(_) => assert_eq!(*t, was),
                        }
                    }
                }
                sound(t);
                if i % 20 == 0 {
                    // Saved and read again.
                    let v = b.to_json(None);
                    assert_eq!(Bindings::from_json(v.as_ref()), b, "{v:?}");
                    assert_eq!(b.to_json(v.clone()), v);
                }
            }
        }
    }

    fn read(v: Value) -> Bindings {
        let b = Bindings::from_json(Some(&v));
        sound(&b.controller);
        sound(&b.keyboard);
        b
    }

    #[test]
    fn the_file_as_in_the_design() {
        let v = json!({
            "controller": { "aim_mode": "toggle", "move": "right_stick", "reload": ["right_shoulder", null] },
            "keyboard": { "interact": ["G", "MouseMiddle"], "next_page": [null, "PageDown"] }
        });
        let b = read(v.clone());
        assert_eq!((b.controller.stick(), b.controller.aim_mode(), b.keyboard.aim_mode()), (Stick::Right, AimMode::Toggle, AimMode::Hold));
        assert_eq!(b.controller.shown(Action::Reload), Some(Bind::Button(Button::RightShoulder)));
        assert_eq!(b.keyboard.places(Action::Interact), [Some(key(K::G)), Some(Bind::Mouse(Mouse::Middle))]);
        assert_eq!(b.keyboard.places(Action::NextPage), [None, Some(key(K::PageDown))]);
        assert_eq!(b.to_json(None), Some(v));
        assert_eq!(Bindings::default().to_json(None), None);
        // The phone's second place is ignored if written; one place given: the
        // second is empty.
        let b = read(json!({ "keyboard": { "phone": ["G", "H"], "fire": ["X"] } }));
        assert_eq!(b.keyboard.places(Action::Phone), [Some(key(K::G)), Some(key(K::Escape))]);
        assert_eq!(b.keyboard.places(Action::Fire), [Some(key(K::X)), None]);
    }

    #[test]
    fn damaged_and_newer_files() {
        let d = Bindings::default();
        for v in [json!(7), json!([]), json!({}), json!({ "controller": 3, "keyboard": "x" }), json!({ "controller": { "reload": "x" } })] {
            assert_eq!(read(v), d);
        }
        // A name SDL has and its Rust side doesn't: it stopped the program.
        assert_eq!(read(json!({ "keyboard": { "reload": ["Front", null], "knife": ["", "\0"] } })), d);
        assert_eq!((key_named("Front"), key_named("R")), (None, Some(K::R)));
        // One bad action is its default, the others count.
        let v = json!({
            "controller": { "reload": ["nothing", null], "knife": ["guide", null], "fire": [1], "aim": [], "interact": ["b"], "aim_mode": "sometimes", "move": 4 },
            "keyboard": { "aim": ["WheelUp", null], "next_page": ["W"], "floor_up": ["G", null, "H"], "reload": ["Sign+"] }
        });
        let mut want = d.clone();
        want.controller.put(Action::Interact, 0, B).unwrap();
        assert_eq!(read(v), want);
        // The file's own wins over a default; the first of two in it.
        let b = read(json!({ "controller": { "interact": ["left_shoulder", null], "reload": ["left_shoulder", "y"] } }));
        let t = &b.controller;
        assert_eq!((t.places(Action::Interact), t.places(Action::Reload)), ([Some(LB), None], [None, Some(Y)]));
        assert_eq!((t.shown(Action::Knife), t.places(Action::Phone)), (None, [None, Some(Bind::Button(Button::Start))]));
        // The same button twice for one action.
        assert_eq!(read(json!({ "keyboard": { "reload": ["G", "G"] } })).keyboard.places(Action::Reload), [Some(key(K::G)), None]);
    }

    #[test]
    fn what_others_wrote_stays() {
        let old = json!({
            "deck": { "reload": ["l4", null] }, "note": 1,
            "controller": { "crouch": ["b", null], "phone": ["gyro", null], "knife": ["x", null], "reload": ["left_shoulder", null], "aim_mode": "hold" }
        });
        let mut b = read(old.clone());
        b.controller.reset_row(Row::Places(Action::Knife));
        b.keyboard.choose_aim_mode(AimMode::Toggle);
        let new = b.to_json(Some(old));
        assert_eq!(new, Some(json!({
            "deck": { "reload": ["l4", null] }, "note": 1,
            "controller": { "crouch": ["b", null], "phone": ["gyro", null] },
            "keyboard": { "aim_mode": "toggle" }
        })));
        // Of another kind: kept until there is something to write.
        assert_eq!(Bindings::default().to_json(Some(json!([1]))), Some(json!([1])));
        assert_eq!(Bindings::default().to_json(Some(json!({ "keyboard": 5 }))), Some(json!({ "keyboard": 5 })));
    }

    #[test]
    fn test_switch() {
        let b = Bindings::default().with_test("controller.reload=b; keyboard.reload=G,MouseMiddle;controller.aim_mode=toggle;controller.move=right_stick;junk;controller.x=y;keyboard.knife=-");
        assert_eq!(b.controller.places(Action::Reload), [Some(B), None]);
        assert_eq!(b.keyboard.places(Action::Reload), [Some(key(K::G)), Some(Bind::Mouse(Mouse::Middle))]);
        assert_eq!((b.controller.aim_mode(), b.controller.stick(), b.keyboard.shown(Action::Knife)), (AimMode::Toggle, Stick::Right, None));
        assert_eq!(Bindings::default().with_test(""), Bindings::default());
    }
}
