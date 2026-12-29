//! Keyboard, mouse and controller input for RE:D.
//!
//! The game is made for touch: keys and controller buttons touch the game's
//! own HUD buttons (landscape points, 480 x 320, read from the game's
//! screens), so they work as the buttons do. hud.rs hides those buttons'
//! pictures (drawing only); their touch areas are what this file presses.
//!
//! **Gameplay** (gamestate.rs `in_gameplay`, from the game's own code): the
//! mouse is captured (hidden, kept in the window) while the window has the
//! focus, and aims while aiming. Losing the focus in gameplay (Alt+Tab)
//! opens the phone, the game's pause. Third person shooter controls (the
//! layout of every port, the user's decisions 2026-12-10 / 12-12). The
//! defaults; which button does what comes from bindings.rs, for play, the page
//! buttons and the Map's floors (never name one here), and the player changes
//! it on the Controls page (customize.rs, `controls_step`):
//!
//! | Action | Keyboard / mouse | Controller | Touches |
//! |---|---|---|---|
//! | Move / turn (aim while aiming) | W A S D, arrows | left stick | the control pad, centre (73, 246) |
//! | Aim (hold); the mouse aims | right mouse | LT | the crosshair (435, 192); released: the walk button (435, 112) |
//! | Fire | left mouse while aiming, Space | RT | holds the crosshair (435, 192) |
//! | Knife out; pressed again: put away (never slashes) | F | LB | the knife button (435, 272); away: the walk button |
//! | Slash (knife out) | left mouse, Space | RT | the knife button |
//! | Reload (the game's shake) | R | X (Switch: Y) | (none: player.rs) |
//! | Phone (menu, map; the game's pause), open and close | Tab, Esc | Y (Switch: X), Start | the phone (30, 30) |
//! | Controls picture | F1 (Esc, B close; Esc then opens nothing) | View | (port) |
//!
//! B does nothing in gameplay by default. Aim may be a switch (toggle.rs).
//!
//! **Menus and the other screens** (screens.rs, which screen from
//! gamestate.rs `screen`): a selection box on the screen's buttons moved by
//! the arrows, W A S D, the D-pad, the left stick or the mouse (repeat after
//! 0.22 s, then every 0.055 s); E / Enter / Space / A press it (E is the key shown;
//! where Q / E turn pages Enter is, and E only pages: `confirm_keys`); Esc / Backspace /
//! B / right click go back; the title's back is the port's "Quit game?"
//! dialog (keys only, never the right click; E / Enter / Space choose). Story pages, cutscenes and the
//! radio: E / Enter / A next, Esc / Backspace / B skip. Taking an item (take.rs):
//! E / Enter / A take, R / X (Switch: Y) use now, Esc / B leave. "You Are
//! Dead" (dead.rs): Enter / Space / E / A retry, Esc / Backspace / right
//! click / B quit; "Results" (results.rs) the same: Retry and Scores. Load
//! Game's lists (menus.rs): Q / E, LB / RB jump five rows, the wheel and a
//! drag scroll, a click chooses. The phone: Q / E (PageUp /
//! PageDown, LB / RB) turn its pages; Tab / Y / Start close it like Esc / B
//! (Tab and Esc both open it in gameplay);
//! Up / Down past the item list's ends scroll it. The port's own pointer
//! (gfx.rs draws it) replaces the OS cursor: shown when the mouse or the right
//! stick moves, hidden by keys and the controller's other buttons, never in
//! gameplay. An actions rail in the left
//! gutter (actions.rs) says what does what.
//!
//! The game's context action (doors, ladders, hatches, windows: its action
//! icon at the aim button's place) is E / A, with the centred prompt
//! (interact.rs); ignored while the controls picture is up, and a press held
//! through its close acts only once let go and pressed again. The same for
//! Reload. (Fired empty, the gun also reloads by itself.)
//!
//! Keys held when gameplay starts or ends are ignored until released. So are
//! those (not the directions) held while a menu's screen changes: one press
//! does one thing.
//!
//! Scripted taps (`--tap`, `--hold`, touch.rs) and scripted input
//! (`--key=F1-F2:NAME`: SDL key names, `Pad:a`, `Axis:lefty=-1`,
//! `Axis:lefttrigger=1`, `MouseRight` held, `MouseRightClick`, `MouseMove:dx,dy`
//! every frame, `Swipe:dx,dy` a finger on a Steam Deck's right trackpad every frame (parts of the pad), `Hover:x,y` (landscape points) at F1, `Click:x,y` at F1,
//! `Drag:x,y0,y1` (pressed at F1, moved, let go at F2), `Wheel:n` at F1, `Unfocus` (focus lost F1, back at F2)) are replayed by
//! presented frame.

use crate::actions::{self, device, Act, Confirm, Device, Scheme};
use crate::bindings::{self, Action, AimMode, Bind, Dir, Mouse, Set, Stick, SETS};
use crate::controls;
use crate::customize::{self, Got};
use crate::gamestate;
use crate::gfx::{Ui, UiFor};
use crate::glyphs;
use crate::hud;
use crate::labels::Word;
use crate::notice;
use crate::palette::{rgba, ACCENT, ACCENT_HI, BODY, INK, WHITE};
use crate::screens::{Btn, Kind, Screen};
use crate::settings::{self, Key};
use crate::touch;
use crate::window::Input;
use crate::{Cpu, Host};
use crate::window::{Axis, Button, Scancode as K};
use std::collections::HashSet;
use std::sync::Mutex;

/// Fingers: the control pad, the crosshair (fire), the knife, gameplay taps,
/// menu presses.
const STICK: usize = 2;
const FIRE: usize = 3;
const KNIFE: usize = 4;
const TAP: usize = 5;
const PRESS: usize = 6;
/// HUD buttons (landscape points).
const AIM_BUTTON: (f32, f32) = (435.0, 192.0);
const WALK_BUTTON: (f32, f32) = (435.0, 112.0);
const KNIFE_BUTTON: (f32, f32) = (435.0, 272.0);
const PHONE_BUTTON: (f32, f32) = (30.0, 30.0);
/// Virtual stick centre (landscape points) and the game's clamp radius.
// Centre: the game's own (CAnalogueTouchPad +0x68 = 73, 246); 247 added a
// little "back" to D only (issue #2). The pad's output word (+0x64) is full
// from 32 points, but the turn speed grows with the distance up to the
// game's 64-point clamp (measured 2026-12-20, yaw per 60 frames: walking 776
// at 45, 958 at 63; aiming 233 at 45, 474 at 63). Walking: radius 63.
// Aiming and the knife: 63 too since 2026-12-20 (the user found the aim slow
// at 45 and asked for double: 233 -> 474, pitch 72 -> 136 per 8 frames).
// The mouse sets the aim angles itself (aim.rs) and doesn't use this.
const STICK_CENTRE: (f32, f32) = (73.0, 246.0);
const STICK_RADIUS: f32 = 63.0;
const AIM_STICK_RADIUS: f32 = 63.0;
/// Below this the controller stick counts as centred.
const DEAD_ZONE: f32 = 0.25;
/// Stick tilt from which the virtual stick is at full tilt.
const FULL_TILT: f32 = 0.75;
/// While aiming, an axis under this much tilt counts as 0.
const AXIAL_DEAD: f32 = 0.3;
/// While aiming, the most a partly tilted axis gives (a slow turn): 45 of
/// the 63 points, the old full aim speed, so the slow aim doubled too.
const AIM_WEAK_MAX: f32 = 45.0 / 63.0;
/// Menu direction repeat: first after NAV_DELAY, then every NAV_REPEAT.
const NAV_DELAY: f64 = 0.22;
const NAV_REPEAT: f64 = 0.055;
/// The right stick moves the pointer this fast at full tilt (points / s).
const POINTER_SPEED: f32 = 420.0;
/// Gameplay: the game's "?" (HUD sheet cell 128,192) in the top left corner
/// and its prompt (mock 2026-12-18); the game's phone icon, which was there,
/// is hidden (hud.rs).
const HELP_ICON: [f32; 4] = [13.0, 2.0, 38.0, 38.0];
const HELP_CELL: [f32; 4] = [128.0, 192.0, 64.0, 64.0];
const HELP_PROMPT_AT: (f32, f32) = (32.0, 50.0);
/// The Interact key under the game's action icon (centre 435, 194, about 46 across).
/// The "Quit game?" dialog (mock 3): panel, Yes, No, fade time.
const QUIT_PANEL: [f32; 4] = [130.0, 104.0, 220.0, 108.0];
const QUIT_YES: [f32; 4] = [148.0, 172.0, 82.0, 26.0];
const QUIT_NO: [f32; 4] = [250.0, 172.0, 82.0, 26.0];
const QUIT_FADE: f64 = 0.2;

/// The "Quit game?" dialog on the title.
struct Quit {
    /// The box is on Yes.
    yes: bool,
    /// Open (false: fading out after No).
    open: bool,
    /// When it opened or started closing.
    since: f64,
    /// Yes was chosen: the game quits once the dialog has faded (so its
    /// ui_select sound is heard).
    leave: bool,
}

/// A mouse press on a save list: a click, or a drag that scrolls it.
#[derive(Clone, Copy)]
struct ListPress {
    /// Where it went down (landscape points), the scroll then, the row.
    at: (f32, f32),
    scroll: i32,
    row: Option<&'static str>,
    moved: bool,
}

/// Further than this from where it went down, a press is a drag.
const DRAG: f32 = 6.0;

#[derive(Default)]
struct State {
    keys: HashSet<K>,
    pad: HashSet<Button>,
    /// Left and right sticks (-1..1, y down) and triggers (0..1).
    stick: (f32, f32),
    rstick: (f32, f32),
    lt: f32,
    rt: f32,
    /// The mouse buttons held (the left one: pressed in gameplay).
    mouse: HashSet<Mouse>,
    /// The wheel's way in this pass, for the actions it does: 1 up, -1 down.
    notch: i32,
    /// The stick that doesn't move Leon, pushed that way (`OTHER`'s order).
    other: [bool; 4],
    /// A right click out of gameplay: Back in menus.
    right_click: bool,
    /// The left mouse button is firing / slashing: it doesn't touch the screen.
    mouse_fire: bool,
    /// Last pass's state of each action, for presses.
    was: HashSet<&'static str>,
    /// Aim held: the port raised the gun.
    aim_held: bool,
    /// Aim pressed while the action icon was offered: it aims once the
    /// icon has gone (if still held).
    aim_wait: bool,
    /// Aim mode "Toggle", and the bindings it was started with.
    toggle: crate::toggle::Toggle,
    /// Play stopped with that aim on, or with its gun still going down: the
    /// game keeps it up, so it is lowered once play goes on.
    lower_back: bool,
    bound: u32,
    /// The aim was let go: lower the gun as soon as the game takes it.
    lower: bool,
    /// Pass of the last lowering tap (they are repeated until it is down).
    lower_tap: u64,
    /// The port took the knife out and it is still out: the fire controls
    /// slash and the mouse aims.
    knife_up: bool,
    /// When the knife came out.
    knife_raised: f64,
    /// Mouse moves this pass (window units).
    mouse_delta: (f32, f32),
    /// The same for a finger on a Steam Deck's right trackpad (parts of it).
    swipe: (f32, f32),
    /// The game's action icon was up on the last pass (for the log).
    action_shown: bool,
    /// E / A did the offered action: its id and the frame. The prompt fades
    /// out from that press (interact.rs) while the game still offers the same
    /// action, as it does for a few frames while the climb, drop or jump
    /// starts (ladder: 5 frames, 2026-12-14).
    used: Option<(u32, u64)>,
    /// Mouse aim (aim.rs).
    aim: crate::aim::MouseAim,
    /// Keys / buttons held when the mode changed: ignored until released.
    stale_keys: HashSet<K>,
    stale_pad: HashSet<Button>,
    stale_mouse: HashSet<Mouse>,
    /// What was down before this pass's events.
    keys_before: HashSet<K>,
    pad_before: HashSet<Button>,
    mouse_before: HashSet<Mouse>,
    lt_before: bool,
    rt_before: bool,
    /// So are a trigger and a stick held into or out of the phone; the stick
    /// that doesn't move Leon, for its directions as buttons.
    stale_lt: bool,
    stale_rt: bool,
    stale_stick: bool,
    stale_rstick: bool,
    stale_other: bool,
    /// Quick turn (quickturn.rs): the back key's presses (and which key: both
    /// must be the same), the stick's way out and back, and a turn asked for
    /// since the last gameplay pass.
    back_taps: crate::quickturn::DoubleTap,
    back_key: Option<Bind>,
    flick: crate::quickturn::Flick,
    turn: bool,
    /// Timed circles (qte.rs): the circle last seen, the one a press was
    /// sent for, and whether the left stick has been back in the middle.
    /// Turn around / quick step (RE4's way, mock 2026-12-17): the step key with
    /// a move key, or an own button (the D-pad), pressed in gameplay, as the game's action (11 forward,
    /// 12 back, 13 left, 14 right).
    dodge: Option<u32>,
    qte_seen: u32,
    qte_sent: u32,
    qte_stick_free: bool,
    in_game: bool,
    /// The window doesn't have the focus: the mouse is not captured.
    unfocused: bool,
    /// The focus went in gameplay: open the phone (the game's pause).
    pause: bool,
    /// A gameplay tap in progress: finger TAP lifts at this pass count.
    tap_up: Option<u64>,
    passes: u64,
    /// Menus: the screen last pass, the focused button (by name).
    screen: Option<&'static str>,
    focus: Option<&'static str>,
    /// Where the mouse moved to (landscape points), not yet looked at.
    hover: Option<(f32, f32)>,
    /// Where the pointer is (landscape points).
    mouse_at: Option<(f32, f32)>,
    /// A left click out of gameplay while the quit dialog is up.
    dialog_click: Option<(f32, f32)>,
    /// The pointer is shown (menus): the mouse or the right stick moved it
    /// and no key or button was pressed since.
    cursor: bool,
    /// The right stick moved it last, not the mouse.
    by_stick: bool,
    /// When it last moved.
    moved: f64,
    /// The capture ended (gameplay): when, and where the mouse was put. The
    /// moves that makes are not the user's.
    freed: Option<(f64, (f32, f32))>,
    /// The last frame (+1) a screen allowed the pointer (0: none since play).
    pointer_at: u64,
    /// The take screen: its opening seen, the one a button was pressed in
    /// and the frame. A click on it, or on the dead screen.
    take_seen: u32,
    take_done: Option<(u32, u64)>,
    low_click: Option<(f32, f32)>,
    /// The full case: its opening seen; the one a button was pressed in and
    /// the frame.
    case_seen: u32,
    case_done: Option<(u32, u64)>,
    /// "You Are Dead": its opening seen; the choice, until the game takes it.
    dead_seen: u32,
    dead_choice: Option<crate::dead::Act>,
    /// Its button was pressed at this frame (again if nothing came of it in
    /// half a second).
    dead_pressed: Option<u64>,
    /// "Results": its opening seen (the choice is kept as the dead screen's).
    results_seen: u32,
    /// The screen up is one a held key must not reach into or out of.
    held_screen: bool,
    /// The merchant, keypad, memo, chapter end: the page seen open.
    round_seen: u32,
    /// A save list: a press with the mouse on it.
    list_press: Option<ListPress>,
    /// The achievements page's scroll bar is held: how far from its top.
    bar_grip: Option<f32>,
    /// Settings' Mouse Speed is dragged.
    speed_drag: bool,
    /// The Recomp settings page (settings_ui.rs), and whether the window was
    /// full screen in the last pass.
    page: Page,
    /// The Controls page behind it (customize.rs), and what went down in this
    /// pass while it waits for a button.
    custom: Option<customize::Page>,
    fresh: Vec<Bind>,
    full: Option<bool>,
    /// How far the save list was scrolled on the last pass.
    list_scroll: i32,
    /// Items: where a press on the selected row went down (window units).
    row_press: Option<(f32, f32)>,
    /// The Items arrow held with the mouse: its way, and when it repeats.
    arrow: Option<(i32, f64)>,
    /// Where the port last moved the cursor (window units): the motion
    /// event that move makes is not the user's.
    warped: Option<(f32, f32)>,
    /// Time of the last pass (the right stick's pointer).
    last: f64,
    /// Direction held and when it moves next.
    nav_dir: (i32, i32),
    nav_next: f64,
    /// Finger PRESS's queued events: (frame, phase, landscape x, y).
    taps: Vec<(u64, u32, f32, f32)>,
    /// The device of the last input: the prompts are drawn for it.
    scheme: Scheme,
    quit: Option<Quit>,
    /// Tab / Y over an item's actions: Back on each phone page until the
    /// phone has closed. The page last pressed and the frame.
    closing: Option<(&'static str, u64)>,
    /// Mouse wheel notches not yet used (menus: the phone's lists).
    wheel: i32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Input seen, for the end-of-run report.
#[derive(Default)]
struct InputLog {
    keys: u64,
    buttons: u64,
    lines: Vec<String>,
}

static INPUT_LOG: Mutex<InputLog> = Mutex::new(InputLog { keys: 0, buttons: 0, lines: Vec::new() });
const INPUT_LOG_LINES: usize = 120;

/// RED_INPUTLOG: the action the game offers changed (action.rs).
pub fn log_action_id(id: u32, aux: u32, flag: u32, extra: u32) {
    log_input(|| format!("action id {id:#010x} aux {aux:#x} flag {flag} extra {extra:#x}"));
}

/// RED_INPUTLOG: a game sound the port played (sound.rs).
pub fn log_sound(name: &str) {
    log_input(|| format!("sound {name}"));
}

/// RED_INPUTLOG: one line from another module.
pub fn log_line(line: &str) {
    log_input(|| line.to_string());
}

fn log_input(line: impl FnOnce() -> String) {
    let mut l = INPUT_LOG.lock().unwrap();
    let print = std::env::var_os("RED_INPUTLOG").is_some();
    if print || l.lines.len() < INPUT_LOG_LINES {
        let line = line();
        if print {
            println!("input: {line}");
        }
        if l.lines.len() < INPUT_LOG_LINES {
            l.lines.push(line);
        }
    }
}

/// The input part of the end-of-run report.
pub fn report() {
    let l = INPUT_LOG.lock().unwrap();
    println!("input: {} key presses, {} controller button presses", l.keys, l.buttons);
    for line in &l.lines {
        println!("  {line}");
    }
}

/// One scripted input change.
#[derive(Clone, Copy)]
enum Scripted {
    Key(K, bool),
    Pad(Button, bool),
    Axis(Axis, i16),
    /// The virtual controller's button / axis (RED_PLUG_PAD).
    VPad(i32, bool),
    VAxis(i32, i16),
    RightMouse(bool),
    MouseButton(Mouse, bool),
    MouseMove(f32, f32),
    Wheel(i32),
    /// A finger moved on a Steam Deck's right trackpad (parts of the pad).
    Swipe(f32, f32),
    /// The mouse moved to / clicked at a landscape point.
    Hover(f32, f32),
    Click(f32, f32, u32),
    Focus(bool),
}

/// Scripted input (`--key=F1-F2:NAME`), in frame order.
static KEY_SCRIPT: Mutex<Vec<(u64, Scripted)>> = Mutex::new(Vec::new());

/// Parses `--key=F1-F2:NAME`: the key (SDL name), controller button
/// (`Pad:a`), axis (`Axis:leftx=0.8`) or right mouse button (`MouseRight`)
/// is held from presented frame F1 to F2; `MouseMove:dx,dy` moves the mouse
/// by (dx, dy) window units every frame F1..F2; `Wheel:n` turns the wheel n
/// notches at F1.
pub fn parse_keys(args: &[String]) {
    let mut v = Vec::new();
    for a in args {
        let Some(r) = a.strip_prefix("--key=") else { continue };
        let Some((frames, name)) = r.split_once(':') else { continue };
        let Some((f1, f2)) = frames.split_once('-') else { continue };
        let (Ok(f1), Ok(f2)) = (f1.parse::<u64>(), f2.parse::<u64>()) else { continue };
        parse_key(&mut v, f1, f2, name);
    }
    v.sort_by_key(|e| e.0);
    *KEY_SCRIPT.lock().unwrap() = v;
}

/// Adds scripted input while the game runs (ctl.rs).
pub fn add_key(f1: u64, f2: u64, name: &str) {
    let mut v = KEY_SCRIPT.lock().unwrap();
    parse_key(&mut v, f1, f2, name);
    v.sort_by_key(|e| e.0);
}

/// One scripted input: `name` from frame f1 to f2.
fn parse_key(v: &mut Vec<(u64, Scripted)>, f1: u64, f2: u64, name: &str) {
    let f2 = f2.max(f1 + 1);
    if name == "MouseRight" {
        v.push((f1, Scripted::RightMouse(true)));
        v.push((f2, Scripted::RightMouse(false)));
    } else if let Some(m) = [("MouseMiddle", Mouse::Middle), ("MouseSide1", Mouse::Side1), ("MouseSide2", Mouse::Side2)].iter().find(|m| m.0 == name) {
        v.push((f1, Scripted::MouseButton(m.1, true)));
        v.push((f2, Scripted::MouseButton(m.1, false)));
    } else if name == "MouseRightClick" {
        v.push((f1, Scripted::RightMouse(true)));
        v.push((f1 + 2, Scripted::RightMouse(false)));
    } else if name == "Unfocus" {
        v.push((f1, Scripted::Focus(false)));
        v.push((f2, Scripted::Focus(true)));
    } else if let Some((kind, d)) = name.split_once(':').filter(|(k, _)| *k == "Hover" || *k == "Click") {
        match d.split_once(',').map(|(x, y)| (x.parse::<f32>(), y.parse::<f32>())) {
            Some((Ok(x), Ok(y))) if kind == "Hover" => v.push((f1, Scripted::Hover(x, y))),
            Some((Ok(x), Ok(y))) => {
                v.push((f1, Scripted::Click(x, y, 0)));
                v.push((f2.max(f1 + 3), Scripted::Click(x, y, 3)));
            }
            _ => println!("--key: bad point {d:?}"),
        }
    } else if let Some(n) = name.strip_prefix("Wheel:").and_then(|n| n.parse::<i32>().ok()) {
        v.push((f1, Scripted::Wheel(n)));
    } else if let Some(d) = name.strip_prefix("Drag:") {
        let n: Vec<f32> = d.split(',').filter_map(|x| x.parse().ok()).collect();
        if let [x, y0, y1] = n[..] {
            let steps = (f2 - f1).saturating_sub(4).max(1);
            v.push((f1, Scripted::Click(x, y0, 0)));
            for i in 1..=steps {
                v.push((f1 + i, Scripted::Click(x, y0 + (y1 - y0) * i as f32 / steps as f32, 1)));
            }
            v.push((f2.max(f1 + steps + 1), Scripted::Click(x, y1, 3)));
        }
    } else if let Some(d) = name.strip_prefix("MouseMove:") {
        match d.split_once(',').map(|(x, y)| (x.parse::<f32>(), y.parse::<f32>())) {
            Some((Ok(x), Ok(y))) => v.extend((f1..f2).map(|f| (f, Scripted::MouseMove(x, y)))),
            _ => println!("--key: bad mouse move {d:?}"),
        }
    } else if let Some(d) = name.strip_prefix("Swipe:") {
        match d.split_once(',').map(|(x, y)| (x.parse::<f32>(), y.parse::<f32>())) {
            Some((Ok(x), Ok(y))) => v.extend((f1..f2).map(|f| (f, Scripted::Swipe(x, y)))),
            _ => println!("--key: bad trackpad move {d:?}"),
        }
    } else if let Some(n) = name.strip_prefix("VPad:").and_then(|n| n.parse().ok()) {
        v.push((f1, Scripted::VPad(n, true)));
        v.push((f2, Scripted::VPad(n, false)));
    } else if let Some((Ok(n), Ok(val))) = name.strip_prefix("VAxis:").and_then(|a| a.split_once('=')).map(|(n, v)| (n.parse(), v.parse::<f32>())) {
        v.push((f1, Scripted::VAxis(n, (val.clamp(-1.0, 1.0) * 32767.0) as i16)));
        v.push((f2, Scripted::VAxis(n, 0)));
    } else if let Some(b) = name.strip_prefix("Pad:") {
        match Button::from_string(b) {
            Some(b) => {
                v.push((f1, Scripted::Pad(b, true)));
                v.push((f2, Scripted::Pad(b, false)));
            }
            None => println!("--key: unknown controller button {b:?}"),
        }
    } else if let Some(ax) = name.strip_prefix("Axis:") {
        let (n, val) = ax.split_once('=').unwrap_or((ax, "1"));
        match (Axis::from_string(n), val.parse::<f32>()) {
            (Some(axis), Ok(val)) => {
                v.push((f1, Scripted::Axis(axis, (val.clamp(-1.0, 1.0) * 32767.0) as i16)));
                v.push((f2, Scripted::Axis(axis, 0)));
            }
            _ => println!("--key: bad axis {ax:?}"),
        }
    } else {
        match bindings::key_named(name) {
            Some(k) => {
                v.push((f1, Scripted::Key(k, true)));
                v.push((f2, Scripted::Key(k, false)));
            }
            None => println!("--key: unknown key name {name:?}"),
        }
    }
}

/// Scripted input due at presented frame `frame`, as window events (so a
/// scripted press does exactly what a real one does).
pub fn due_script(h: &Host, frame: u64) -> Vec<Input> {
    let mut ks = KEY_SCRIPT.lock().unwrap();
    let mut out = Vec::new();
    while let Some(&(f, e)) = ks.first() {
        if frame < f {
            break;
        }
        ks.remove(0);
        out.push(match e {
            Scripted::Key(k, down) => Input::Key(k, down, false),
            Scripted::Pad(b, down) => Input::Pad(b, down),
            Scripted::Axis(a, v) => Input::Axis(a, v),
            // These come back through SDL.
            Scripted::VPad(n, down) => {
                crate::window::test_pad::button(n, down);
                continue;
            }
            Scripted::VAxis(n, v) => {
                crate::window::test_pad::axis(n, v);
                continue;
            }
            Scripted::RightMouse(d) => Input::RightMouse(d),
            Scripted::MouseButton(m, d) => Input::MouseButton(m, d),
            Scripted::MouseMove(x, y) => Input::MouseDelta(x, y),
            Scripted::Swipe(x, y) => Input::Swipe(x, y),
            Scripted::Wheel(n) => Input::Wheel(n),
            Scripted::Hover(x, y) => {
                let (wx, wy) = touch::landscape_to_window(h, x, y).unwrap_or((x, y));
                Input::Hover(wx, wy)
            }
            Scripted::Click(x, y, p) => {
                let (wx, wy) = touch::landscape_to_window(h, x, y).unwrap_or((x, y));
                Input::Mouse(p, wx, wy)
            }
            Scripted::Focus(on) => Input::Focus(on),
        });
    }
    out
}

fn axis(s: &mut State, a: Axis, v: i16) {
    let f = (v as f32 / 32767.0).clamp(-1.0, 1.0);
    match a {
        Axis::LeftX => s.stick.0 = f,
        Axis::LeftY => s.stick.1 = f,
        Axis::TriggerLeft => s.lt = f,
        Axis::TriggerRight => s.rt = f,
        Axis::RightX => s.rstick.0 = f,
        Axis::RightY => s.rstick.1 = f,
    }
}

/// A stick position past the dead zone, else (0, 0).
fn dead_zone((sx, sy): (f32, f32)) -> (f32, f32) {
    let l = (sx * sx + sy * sy).sqrt();
    if l < DEAD_ZONE {
        (0.0, 0.0)
    } else {
        let k = l.min(1.0) / l;
        (sx * k, sy * k)
    }
}

/// The controller stick as a virtual stick position (-1..1 per axis; 1 = the
/// stick's radius). Moving: scaled so FULL_TILT is the full radius. Aiming:
/// each axis on its own (the game turns fast only when an axis is "strong"):
/// under AXIAL_DEAD nothing, from FULL_TILT full, in between a slow turn.
fn stick_shape(raw: (f32, f32), aiming: bool) -> (f32, f32) {
    let (x, y) = dead_zone(raw);
    if x == 0.0 && y == 0.0 {
        return (0.0, 0.0);
    }
    if aiming {
        let axis = |a: f32| {
            let m = a.abs();
            let v = if m < AXIAL_DEAD {
                0.0
            } else if m >= FULL_TILT {
                1.0
            } else {
                AIM_WEAK_MAX * (m - AXIAL_DEAD) / (FULL_TILT - AXIAL_DEAD)
            };
            v.copysign(a)
        };
        return (axis(x), axis(y));
    }
    let m = (x * x + y * y).sqrt();
    let k = ((m - DEAD_ZONE) / (FULL_TILT - DEAD_ZONE)).clamp(0.0, 1.0) / m;
    (x * k, y * k)
}

impl State {
    /// LT / RT held, and pressed since the mode changed.
    fn lt_on(&self) -> bool {
        self.lt > 0.5 && !self.stale_lt
    }

    fn rt_on(&self) -> bool {
        self.rt > 0.5 && !self.stale_rt
    }

    /// The left stick, as if at rest while it is held from before.
    fn left_stick(&self) -> (f32, f32) {
        if self.stale_stick { (0.0, 0.0) } else { self.stick }
    }

    /// The stick that moves Leon, wherever it was held from.
    fn move_raw(&self) -> (f32, f32) {
        if bindings::now().controller.stick() == Stick::Left { self.stick } else { self.rstick }
    }

    /// The same, as if at rest while it is held from before.
    fn move_stick(&self) -> (f32, f32) {
        match bindings::now().controller.stick() {
            Stick::Left => self.left_stick(),
            Stick::Right if self.stale_rstick => (0.0, 0.0),
            Stick::Right => self.rstick,
        }
    }

    fn other_raw(&self) -> (f32, f32) {
        if bindings::now().controller.stick() == Stick::Left { self.rstick } else { self.stick }
    }

    /// `b` is held (and pressed since the mode changed).
    fn holds(&self, b: Bind) -> bool {
        match b {
            Bind::Button(b) => {
                let b = printed(b);
                self.pad.contains(&b) && !self.stale_pad.contains(&b)
            }
            Bind::LeftTrigger => self.lt_on(),
            Bind::RightTrigger => self.rt_on(),
            Bind::OtherStick(d) => self.other[d as usize] && !self.stale_other,
            Bind::Key(k) => self.keys.contains(&k) && !self.stale_keys.contains(&k),
            Bind::Sign(_) => self.keys.iter().any(|&k| !self.stale_keys.contains(&k) && bindings::is_key(b, k)),
            Bind::Mouse(m) => self.mouse.contains(&m) && !self.stale_mouse.contains(&m),
            Bind::WheelUp => self.notch > 0,
            Bind::WheelDown => self.notch < 0,
        }
    }

    /// What is held does nothing until let go and pressed again.
    fn all_stale(&mut self) {
        self.stale_keys = self.keys.clone();
        self.stale_pad = self.pad.clone();
        self.stale_mouse = self.mouse.clone();
        self.stale_lt = self.lt > TRIGGER_OFF;
        self.stale_rt = self.rt > TRIGGER_OFF;
        self.stale_other = dead_zone(self.other_raw()) != (0.0, 0.0);
    }

    /// The same for the buttons `which` names, if they were down before this
    /// very pass.
    fn stale_before(&mut self, which: impl Fn(Bind) -> bool) {
        self.stale_keys.extend(self.keys.iter().filter(|k| self.keys_before.contains(k) && which(Bind::Key(**k))).copied());
        self.stale_pad.extend(self.pad.iter().filter(|b| self.pad_before.contains(b) && which(Bind::Button(printed(**b)))).copied());
        self.stale_mouse.extend(self.mouse.iter().filter(|m| self.mouse_before.contains(m) && which(Bind::Mouse(**m))).copied());
        self.stale_lt |= self.lt_before && self.lt > TRIGGER_OFF && which(Bind::LeftTrigger);
        self.stale_rt |= self.rt_before && self.rt > TRIGGER_OFF && which(Bind::RightTrigger);
    }

    /// Into play: what is held does nothing until pressed again, but the keys
    /// that walk go on, as the stick does. A climb, a drop or a jump leaves
    /// play for a moment, and Leon stood still after it with W held (the
    /// testers, 2026-12-27). Out of the phone neither goes on.
    fn into_play(&mut self, from_phone: bool) {
        self.all_stale();
        if from_phone {
            self.stale_stick = dead_zone(self.stick) != (0.0, 0.0);
            self.stale_rstick = dead_zone(self.rstick) != (0.0, 0.0);
        } else {
            self.stale_keys.retain(|&k| !moves(Bind::Key(k)));
            self.stale_mouse.retain(|&m| !moves(Bind::Mouse(m)));
        }
    }

    /// A menu's screen changed: a press from the screen before does nothing
    /// more on the new one, whatever the key means there (E on "Equip" also
    /// turned the Items page it came back to, 2026-12-16). The directions go
    /// on: they mean the same everywhere. Not for what went down in this very
    /// pass: that is for the new screen.
    fn presses_done(&mut self) {
        self.stale_before(|b| !menu_way(b));
    }
}

/// A button by what it is printed as on the controller in use, or the other
/// way round (`bindings::printed`).
fn printed(b: Button) -> Button {
    bindings::printed(b, device() == Device::Switch)
}

/// The menus' directions (fixed).
fn menu_way(b: Bind) -> bool {
    match b {
        Bind::Key(k) => matches!(k, K::Up | K::Down | K::Left | K::Right | K::W | K::A | K::S | K::D),
        Bind::Button(b) => matches!(b, Button::DPadUp | Button::DPadDown | Button::DPadLeft | Button::DPadRight),
        _ => false,
    }
}

/// It walks or turns Leon.
fn moves(b: Bind) -> bool {
    bindings::MOVES.into_iter().any(|a| bindings::now().keyboard.has(a, b))
}

/// An action's buttons are held: on the controller, or on the keyboard and
/// mouse.
fn act_on(s: &State, set: Set, a: Action) -> bool {
    bindings::now().of(set).working(a).into_iter().flatten().any(|b| s.holds(b))
}

fn act(s: &State, a: Action) -> bool {
    SETS.into_iter().any(|set| act_on(s, set, a))
}

/// The aim is asked for on that device: its button is held, or it is switched
/// on (Aim mode "Toggle").
fn aims(s: &State, set: Set) -> bool {
    match bindings::now().of(set).aim_mode() {
        AimMode::Hold => act_on(s, set, Action::Aim),
        AimMode::Toggle => s.toggle.on(set),
    }
}

/// Aim mode is "Toggle" for a device.
fn switched() -> bool {
    let b = bindings::now();
    SETS.into_iter().any(|set| b.of(set).aim_mode() == AimMode::Toggle)
}

/// Aim mode "Toggle": what this pass's presses and the game make of it.
fn toggle_aim(s: &mut State, frame: u64, aiming: Option<bool>, now: f64) {
    let b = bindings::now();
    let held = SETS.map(|set| act_on(s, set, Action::Aim));
    let pressed = [pressed(s, "aim: controller", held[0]), pressed(s, "aim: keyboard", held[1])];
    let mode = SETS.map(|set| b.of(set).aim_mode());
    if s.bound != bindings::version() {
        s.bound = bindings::version();
        s.toggle.off();
    }
    let offered = gamestate::action(frame);
    let grab = offered && crate::interact::look(crate::action::id()).is_some_and(|l| l.urgent);
    if s.toggle.step(crate::toggle::Pass { mode, pressed, held, offered, grab, aiming, now }) {
        log_input(|| format!("aim ended by the game, frame {frame}"));
    }
}

/// True on the pass an action goes down. Every notch of the wheel is a press.
fn act_pressed(s: &mut State, name: &'static str, a: Action) -> bool {
    let is_down = act(s, a);
    let notch = |b| bindings::now().keyboard.has(a, b) && s.holds(b);
    if notch(Bind::WheelUp) || notch(Bind::WheelDown) {
        s.was.remove(name);
    }
    pressed(s, name, is_down)
}

/// A trigger under this has been let go.
const TRIGGER_OFF: f32 = 0.4;

/// The walking direction (keys first, then the controller stick); aiming,
/// the mouse's aim (aim.rs) comes before the stick.
fn direction(s: &mut State, aiming: bool, now: f64) -> (f32, f32) {
    // With Shift (Step / dodge) held the main keys, W A S D, are the step
    // keys, not movement (the second ones, the arrows, still move).
    let shift = shift_down(s);
    let table = &bindings::now().keyboard;
    let on = |a: Action| {
        let [main, second] = table.places(a);
        let (main, second) = if main.is_some() { (main, second) } else { (second, None) };
        (!shift && main.is_some_and(|b| s.holds(b)) || second.is_some_and(|b| s.holds(b))) as i32
    };
    let x = on(Action::MoveRight) - on(Action::MoveLeft);
    let y = on(Action::MoveBack) - on(Action::MoveForward);
    let mouse = s.aim.tilt(now);
    if x != 0 || y != 0 {
        // Keys: each held axis at full radius, diagonals too (the game's
        // round clamp limits the total). Shrinking a diagonal to 0.71 per
        // axis put its forward part under the run speed (issue #2).
        return (x as f32, y as f32);
    }
    if aiming {
        if let Some(t) = mouse {
            return t;
        }
    }
    stick_shape(s.move_stick(), aiming)
}

/// A page back and on, on the round-button screens. The player's page keys
/// turn a memo's pages; the merchant's lists have none (three rows at a time,
/// not shown), and there E chooses: only PageUp and PageDown, and the
/// controller's.
fn pages_on(s: &State, nav: crate::round::Nav) -> (bool, bool) {
    if nav == crate::round::Nav::Turn {
        return (act(s, Action::PrevPage), act(s, Action::NextPage));
    }
    let on = |a, k| act_on(s, Set::Controller, a) || down(s, &[k], &[]);
    (on(Action::PrevPage, K::PageUp), on(Action::NextPage, K::PageDown))
}

/// The keys that do what Select, Next or Continue say. E with the others
/// where it is the key shown; where Q and E turn pages it only does that.
fn confirm_keys(shown: Confirm) -> &'static [K] {
    match shown {
        Confirm::E => &[K::Return, K::KpEnter, K::Space, K::E],
        Confirm::Enter => &[K::Return, K::KpEnter, K::Space],
    }
}

/// The step or turn a button going down asks for (before it counts as held):
/// one of its own; a move's main key with Shift (Step / dodge) held, or Shift
/// with one of those held. Held from before (another screen) doesn't count; a
/// second Shift adds nothing.
fn dodge(s: &State, b: Bind) -> Option<u32> {
    use Action::{DodgeLeft, DodgeRight, StepForward, StepHold, TurnAround};
    let now = bindings::now();
    if let Some(a) = [StepForward, TurnAround, DodgeLeft, DodgeRight].into_iter().find(|&a| SETS.into_iter().any(|set| now.of(set).has(a, b))) {
        return a.step();
    }
    let keys = &now.keyboard;
    if let Some(a) = bindings::MOVES.into_iter().find(|&a| keys.shown(a) == Some(b)) {
        return a.step().filter(|_| shift_down(s));
    }
    if keys.has(StepHold, b) && !shift_down(s) {
        return bindings::MOVES.into_iter().find(|&a| keys.shown(a).is_some_and(|m| s.holds(m))).and_then(Action::step);
    }
    None
}

/// Step / dodge (Shift) is held (not from before a screen change).
fn shift_down(s: &State) -> bool {
    act_on(s, Set::Keyboard, Action::StepHold)
}

/// A button went down (before it counts as held): Move back twice, a step or
/// a turn. The picture is up and B closes it: not that.
fn went_down(s: &mut State, b: Bind, in_game: bool, now: f64) {
    if bindings::now().keyboard.has(Action::MoveBack, b) && !shift_down(s) {
        if s.back_key != Some(b) {
            s.back_taps.reset();
            s.back_key = Some(b);
        }
        if s.back_taps.press(now) {
            s.turn = true;
        }
    }
    if in_game && !(b == Bind::Button(Button::B) && controls::shown()) {
        s.dodge = dodge(s, b).or(s.dodge);
    }
}

/// The other stick's directions as buttons, in `Dir`'s order: on from 0.6, off
/// under 0.4. The ones that went on.
fn other_stick(s: &mut State) -> Vec<Bind> {
    let (x, y) = s.other_raw();
    let mut fresh = Vec::new();
    for (d, v) in [(Dir::Up, -y), (Dir::Down, y), (Dir::Left, -x), (Dir::Right, x)] {
        let was = s.other[d as usize];
        s.other[d as usize] = v > if was { 0.4 } else { 0.6 };
        if s.other[d as usize] && !was && !s.stale_other {
            fresh.push(Bind::OtherStick(d));
        }
    }
    fresh
}

/// Aim held on the keyboard or the mouse, or the knife out: the mouse aims.
fn mouse_aiming(s: &State) -> bool {
    aims(s, Set::Keyboard) || s.knife_up
}

/// Fire / slash held. The left mouse button only if it went down while the
/// mouse aimed (`mouse_fire`).
fn firing(s: &State) -> bool {
    let left = Bind::Mouse(Mouse::Left);
    s.mouse_fire || SETS.into_iter().any(|set| bindings::now().of(set).places(Action::Fire).into_iter().flatten().any(|b| b != left && s.holds(b)))
}

/// Whether an action's keys / buttons are down (not held since the mode
/// changed).
fn down(s: &State, keys: &[K], pad: &[Button]) -> bool {
    keys.iter().any(|k| s.keys.contains(k) && !s.stale_keys.contains(k)) || pad.iter().any(|b| s.pad.contains(b) && !s.stale_pad.contains(b))
}

/// True on the pass an action goes down.
fn pressed(s: &mut State, name: &'static str, is_down: bool) -> bool {
    let was = s.was.contains(name);
    if is_down {
        s.was.insert(name);
    } else {
        s.was.remove(name);
    }
    is_down && !was
}

/// E / A pressed this pass, for the game: never while the controls picture
/// (F1) is up (the user, 2026-12-14: at the ladder E climbed and the picture
/// went), the grab's Struggle included (its prompt is hidden there too). The
/// press is still tracked under the picture, so one held through the close
/// does nothing until it is let go and pressed again.
fn interact_press(s: &mut State, picture: bool) -> bool {
    let fresh = act_pressed(s, "interact", Action::Interact);
    if fresh && picture {
        log_input(|| "interact ignored (controls picture)".to_string());
    }
    fresh && !picture
}

/// An interact press does the game's action: a door, an item and so on with
/// the weapon down (`up`: aim held or the knife out); a zombie's grab
/// (`urgent`) always. The game drops the weapon in a grab but the port still
/// took it as up, and Struggle did nothing (issue #3).
fn interact_counts(urgent: bool, near: bool, up: bool) -> bool {
    urgent || near && !up
}

/// Reload pressed this pass: once per press, never under the controls picture
/// (as `interact_press`).
fn reload_press(s: &mut State, picture: bool) -> bool {
    act_pressed(s, "reload", Action::Reload) && !picture
}

/// What closes the phone beside Esc and B: its own button in play (unless it
/// does something else in the phone), and Start.
fn phone_closes(s: &State) -> bool {
    down(s, &[], &[Button::Start]) || SETS.into_iter().any(|set| bindings::now().of(set).closes().is_some_and(|b| s.holds(b)))
}

/// Holds, moves or lifts finger `id` at landscape point `at`.
fn hold(h: &mut Host, c: &mut Cpu, id: usize, is_down: bool, at: (f32, f32)) {
    match (is_down, touch::is_down(h, id)) {
        (true, false) => touch::finger_at(h, c, id, 0, at.0, at.1),
        (true, true) => touch::finger_at(h, c, id, 1, at.0, at.1),
        (false, true) => {
            let pt = h.touch.fingers.get(id).map_or((0.0, 0.0), |f| f.loc);
            touch::finger(h, c, id, 3, pt);
        }
        (false, false) => {}
    }
}

/// Taps the HUD button at `at` (finger TAP, lifted a few passes later).
fn tap(h: &mut Host, c: &mut Cpu, s: &mut State, at: (f32, f32)) {
    if touch::is_down(h, TAP) {
        hold(h, c, TAP, false, at);
    }
    hold(h, c, TAP, true, at);
    s.tap_up = Some(s.passes + 4);
}

/// Gameplay: the control pad and the HUD buttons.
fn gameplay(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64, active: bool) {
    s.passes += 1;
    let now = h.ui.now();
    if s.tap_up.is_some_and(|p| s.passes >= p) {
        s.tap_up = None;
        hold(h, c, TAP, false, (0.0, 0.0));
    }
    // What the game says (gamestate.rs), else what the port asked for.
    let game_aiming = gamestate::aiming(frame);
    let aiming = game_aiming.unwrap_or(s.aim_held || s.knife_up);
    if active {
        toggle_aim(s, frame, game_aiming, now);
    }
    // Mouse aim: while aiming, the mouse's moves (landscape points).
    let scale = h.gfx.as_ref().map_or(1.0, |g| 320.0 / g.window.picture().3.max(1.0));
    let (mdx, mdy) = std::mem::take(&mut s.mouse_delta);
    // A Steam Deck's right trackpad the same, while the aim is held on the
    // controller or the knife is out (trackpad.rs).
    let swipe = std::mem::take(&mut s.swipe);
    let trigger_aim = aims(s, Set::Controller);
    let mouse = mouse_aiming(s) || trigger_aim && crate::trackpad::by_mouse();
    let finger = trigger_aim || s.knife_up;
    if active && (mouse || finger) {
        if mouse {
            s.aim.add(mdx * scale, mdy * scale, now);
        }
        if finger && swipe != (0.0, 0.0) {
            s.aim.swipe(swipe, now);
        }
        // The game's own angles (aim.rs) once it aims; else the pad tilt.
        if aiming {
            s.aim.apply(h);
        }
    } else {
        s.aim.reset();
    }
    // The mouse is captured in gameplay while the window has the focus
    // (never while another window is in front), and stays so until a screen
    // that waits for the player: a climb, a drop or a jump leaves gameplay
    // for a moment, with the mouse moving.
    if let Some(g) = h.gfx.as_mut() {
        let was = g.window.relative();
        let on = !s.unfocused && (active || (was && !waiting(frame)));
        g.window.set_relative(on);
        if was && !on {
            let (w, hh) = g.window.size();
            s.freed = Some((now, (w as f32 / 2.0, hh as f32 / 2.0)));
        }
    }
    let aim_pad = s.aim_held || s.knife_up || aiming;
    let (dx, dy) = if active { direction(s, aim_pad, now) } else { (0.0, 0.0) };
    // Let go while the game's own move runs (a kick, a reload), and pushed
    // again as it ends: held through it, Leon would stand still.
    let rests = !aim_pad && crate::player::pad_rests(h);
    let moving = !rests && (dx != 0.0 || dy != 0.0);
    let r = if aim_pad { AIM_STICK_RADIUS } else { STICK_RADIUS };
    let at = (STICK_CENTRE.0 + dx * r, STICK_CENTRE.1 + dy * r);
    // The finger goes down at the centre first (the game takes the first
    // point as the press), then moves.
    if moving && !touch::is_down(h, STICK) {
        hold(h, c, STICK, true, STICK_CENTRE);
    }
    // It lifts at the centre: lifted where it was after a move down (the
    // stick springing back, W straight to S), the game took a quick turn's
    // slide (quickturn.rs). The last move now points up: no gesture.
    if !moving && touch::is_down(h, STICK) {
        touch::finger_at(h, c, STICK, 1, STICK_CENTRE.0, STICK_CENTRE.1);
    }
    hold(h, c, STICK, moving, at);
    let turn = std::mem::take(&mut s.turn);
    let dodge = s.dodge.take();
    if active {
        // (A notch turned in play scrolls no list later.)
        s.wheel = 0;
    }
    if c.halt != 0 || !active {
        // Out of gameplay nothing stays held.
        for id in [FIRE, KNIFE] {
            hold(h, c, id, false, (0.0, 0.0));
        }
        s.aim_held = false;
        s.aim_wait = false;
        s.lower_back |= s.toggle.off() || s.lower && switched();
        s.lower = false;
        s.knife_up = false;
        s.pause = false;
        s.back_taps.reset();
        s.back_key = None;
        s.flick.reset();
        crate::player::draw_done();
        return;
    }
    // Quick turn: walking only (weapon up, the game's slide is a quick step).
    if turn {
        if aiming || s.aim_held || s.knife_up {
            log_input(|| format!("quick turn ignored (aiming), frame {frame}"));
        } else {
            crate::player::quick_turn();
            log_input(|| format!("quick turn asked, frame {frame}"));
        }
    }
    // Turn around (walking) and quick steps (aiming): one per press.
    if let Some(a) = dodge {
        if aiming || s.aim_held || s.knife_up {
            crate::player::quick_step(a);
            log_input(|| format!("quick step {a} asked, frame {frame}"));
        } else if a == 12 {
            crate::player::quick_turn();
            log_input(|| format!("turn around asked, frame {frame}"));
        } else {
            log_input(|| format!("quick step {a} ignored (walking), frame {frame}"));
        }
    }
    // The window lost the focus in gameplay: the phone (the game's pause),
    // so the player comes back to a paused game.
    if std::mem::take(&mut s.pause) {
        tap(h, c, s, PHONE_BUTTON);
        log_input(|| format!("focus lost: phone (pause), frame {frame}"));
        return;
    }

    // The game's action icon (doors, ladders...) takes the aim button's
    // place: while it is offered aim sends no touch there (the user,
    // 2026-12-13: holding aim at a ladder climbed it); only E / A act.
    let offered = gamestate::action(frame);
    // B closes the controls picture, and while that is up nothing else.
    if controls::shown() && down(s, &[], &[Button::B]) {
        controls::hide();
        s.stale_pad.insert(Button::B);
    }
    if std::mem::take(&mut s.lower_back) {
        (s.lower, s.lower_tap) = (true, 0);
    }
    // Aim: the crosshair raises the gun; the walk button lowers it.
    let aim = SETS.into_iter().any(|set| aims(s, set));
    if pressed(s, "aim", aim) {
        s.lower = false;
        // (Switched on with the knife out: the gun instead, it stays up. With
        // a held aim the game keeps the knife, as it always did.)
        let swap = std::mem::take(&mut s.knife_up) && SETS.into_iter().any(|set| s.toggle.on(set));
        if offered && !aiming {
            // Held: it aims once the icon has gone.
            s.aim_wait = true;
            // The game's "can't" sound, once per press (the user, 2026-12-13).
            crate::sound::play(crate::sound::DUD);
            log_input(|| format!("aim held back (action icon), frame {frame}"));
        } else {
            if !aiming || swap {
                tap(h, c, s, AIM_BUTTON);
            }
            s.aim_held = true;
            log_input(|| format!("aim, frame {frame}"));
        }
    }
    if !aim {
        s.aim_wait = false;
    } else if s.aim_wait && !offered {
        s.aim_wait = false;
        if !aiming {
            tap(h, c, s, AIM_BUTTON);
        }
        s.aim_held = true;
        log_input(|| format!("aim, frame {frame}"));
    }
    if !aim && s.aim_held {
        s.aim_held = false;
        s.lower = true;
        s.lower_tap = 0;
    }
    // Knife: a press takes it out; pressed again, it goes away (never a
    // slash: Fire does that).
    if act_pressed(s, "knife", Action::Knife) {
        if s.knife_up {
            s.knife_up = false;
            s.lower = true;
            s.lower_tap = 0;
            log_input(|| format!("knife: put away, frame {frame}"));
        } else {
            s.knife_up = true;
            s.knife_raised = now;
            s.lower = false;
            // (An aim switched on is over; one that is held goes on after.)
            if s.toggle.off() {
                s.aim_held = false;
                s.was.remove("aim");
            }
            // The game's knife button also slashes once the knife is up:
            // player.rs drops that (the user, 2026-12-12 and 12-14).
            crate::player::draw_only();
            tap(h, c, s, KNIFE_BUTTON);
            log_input(|| format!("knife: out, frame {frame}"));
        }
    }
    // The game put the knife away (a hit, a cutscene): it knows.
    if s.knife_up && game_aiming == Some(false) && now - s.knife_raised > 0.5 {
        s.knife_up = false;
    }
    // Fire / slash: held as long as the key (automatic fire).
    let fire = firing(s);
    let slash = s.knife_up && !s.aim_held && fire;
    if fire || !s.knife_up {
        crate::player::draw_done();
    }
    hold(h, c, KNIFE, slash, KNIFE_BUTTON);
    hold(h, c, FIRE, fire && !slash && (s.aim_held || aiming) && !offered, AIM_BUTTON);
    // Lowering: asked until the game says the weapon is down (a tap during
    // a shot's recoil or a reload may be ignored). Without the game's word,
    // once.
    if s.lower && !fire {
        match game_aiming {
            Some(false) => s.lower = false,
            Some(true) => {
                if s.lower_tap == 0 || s.passes >= s.lower_tap + 15 {
                    s.lower_tap = s.passes;
                    tap(h, c, s, WALK_BUTTON);
                    log_input(|| format!("lower, frame {frame}"));
                }
            }
            None => {
                s.lower = false;
                tap(h, c, s, WALK_BUTTON);
            }
        }
    }
    // Interact: the game's action icon (doors, ladders...) sits where the
    // aim button is; a tap there does the action, a second tap while a door
    // swings kicks it. Only while the game offers it (else the tap would aim).
    if offered != s.action_shown {
        s.action_shown = offered;
        log_input(|| format!("action icon {}, frame {frame}", if offered { "shown" } else { "gone" }));
    }
    let item = crate::player::item_recent(h);
    let id = crate::action::id();
    let urgent = offered && crate::interact::look(id).is_some_and(|l| l.urgent);
    if interact_press(s, controls::shown()) && interact_counts(urgent, offered || item, s.aim_held || s.knife_up) {
        // A grab is the icon's, whatever lies in reach.
        if !urgent && crate::player::act(h) {
            // An object in reach: done on the game's next step (player.rs).
            log_input(|| format!("interact, frame {frame}"));
        } else if id != 0 {
            tap(h, c, s, AIM_BUTTON);
            log_input(|| format!("interact (touch), frame {frame}"));
            // Not for a grab: E is pressed again and again to struggle.
            if !urgent {
                s.used = Some((id, frame));
            }
        }
    }
    // The prompt fades as used only when the game did it.
    if crate::player::act_done() {
        s.used = Some((crate::action::id(), frame));
    }
    // Reload: the game's shake (player.rs calls what the shake does).
    if reload_press(s, controls::shown()) {
        crate::player::reload();
    }
    // The phone: Tab / Y / Start, and Esc (the user, 2026-12-20: "Yes, ESC
    // opens it"). Esc closes the controls
    // picture first when it is up; one press does one thing (held, it opens
    // nothing more: the phone's screen makes it stale, menu `presses_done`).
    let esc = pressed(s, "phone esc", down(s, &[K::Escape], &[]));
    let esc_phone = esc && !controls::shown();
    if esc && !esc_phone {
        controls::hide();
        log_input(|| format!("controls picture closed (Esc), frame {frame}"));
    }
    let phone = {
        let b = bindings::now();
        let own = b.keyboard.places(Action::Phone)[0];
        own.into_iter().chain(b.controller.places(Action::Phone).into_iter().flatten()).any(|b| s.holds(b))
    };
    if bindings::now().keyboard.places(Action::Phone)[0].is_some_and(|b| matches!(b, Bind::WheelUp | Bind::WheelDown) && s.holds(b)) {
        s.was.remove("phone");
    }
    if pressed(s, "phone", phone) || esc_phone {
        tap(h, c, s, PHONE_BUTTON);
        log_input(|| format!("phone{}, frame {frame}", if esc_phone { " (Esc)" } else { "" }));
    }
    if act_pressed(s, "help", Action::Picture) {
        controls::toggle();
    }
}

// ---------------------------------------------------------------- menus

/// A screen up now waits for the player: one the port knows, or another
/// (take.rs `waits`). Not the climbs, drops and jumps, movies, loading.
fn waiting(frame: u64) -> bool {
    gamestate::screen(frame).is_some() || crate::take::waits(frame)
}

/// Frames without a screen between two that show the pointer.
const POINTER_GAP: u64 = 15;
/// Seconds the pointer stays on a story page or cutscene without moving.
const POINTER_REST: f64 = 2.0;

/// The pointer may show in this frame.
fn pointer_allowed(s: &mut State, frame: u64) -> bool {
    if waiting(frame) {
        s.pointer_at = frame + 1;
        return true;
    }
    s.pointer_at != 0 && frame < s.pointer_at + POINTER_GAP
}

/// Gives the frame's drawing to gfx.rs: `ui` (the notice last, from
/// `notice`), what it was built for, the box, the interact prompt's part;
/// and the pointer.
fn show(h: &mut Host, s: &State, ui: Vec<Ui>, notice: usize, ui_for: UiFor, focus: Option<[f32; 4]>, prompt: std::ops::Range<usize>, pointer: bool) {
    let at = s.mouse_at.filter(|_| pointer && s.cursor && !s.unfocused).and_then(|p| touch::landscape_to_window(h, p.0, p.1));
    if let Some(g) = h.gfx.as_mut() {
        if std::env::var_os("RED_INPUTLOG").is_some() && g.pointer.is_some() != at.is_some() {
            println!("input: pointer {}, frame {}", if at.is_some() { "shown" } else { "hidden" }, g.frames);
        }
        g.ui = ui;
        g.ui_notice = notice;
        g.ui_for = ui_for;
        g.ui_prompt = prompt;
        g.focus = focus;
        g.scheme = s.scheme;
        g.pointer = at;
        g.pointer_live = !s.by_stick;
        // The system's own only while another window has the focus.
        g.window.set_cursor(s.unfocused);
    }
}

/// The take screen: a key for each button, a click on one; directions and
/// everything else do nothing. take.rs draws it and does the choice.
fn take_screen(h: &mut Host, s: &mut State, frame: u64) {
    use crate::take::{self, Act as T, State as Offer};
    let (offer, serial) = (take::state(h), take::serial());
    if s.take_seen != serial {
        // Opened: what is held (the E that picked it up, the last "Take",
        // fire) does nothing until let go and pressed again.
        s.take_seen = serial;
        s.all_stale();
        s.low_click = None;
        s.right_click = false;
    }
    // (The player's Interact takes too, his Reload uses: `Table::takes`, `uses`.)
    let any = |f: fn(&bindings::Table) -> Vec<Bind>| SETS.into_iter().any(|set| f(bindings::now().of(set)).into_iter().any(|b| s.holds(b)));
    let (takes, hand) = (any(bindings::Table::takes), any(bindings::Table::uses));
    let confirm = takes || down(s, &[K::E, K::Return, K::KpEnter, K::Space], &[Button::A]);
    let confirm = pressed(s, "take", confirm);
    let hand = pressed(s, "take: use", hand);
    let leave = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    let leave = pressed(s, "take: leave", leave) | std::mem::take(&mut s.right_click);
    let click = s.low_click.take().and_then(|p| take::at(offer, s.scheme, p));
    let choice = click.or(match offer {
        Offer::Got => (confirm || leave).then_some(T::Ok),
        Offer::Ask { .. } if confirm => Some(T::Take),
        Offer::Ask { hand: true } if hand => Some(T::Use),
        Offer::Ask { .. } => leave.then_some(T::Leave),
    });
    // Once an opening (again if nothing came of it in half a second).
    let done = s.take_done.is_some_and(|(n, f)| n == serial && frame < f + 30);
    if let Some(a) = choice.filter(|_| !done) {
        s.take_done = Some((serial, frame));
        take::choose(a);
        crate::sound::play(if a == T::Leave { crate::sound::BACK } else { crate::sound::SELECT });
        log_input(|| format!("take screen: {a:?}, frame {frame}"));
    }
    take::set_hover(s.mouse_at.filter(|_| s.cursor).and_then(|p| take::at(offer, s.scheme, p)));
    let ui = notice::frame(h.ui.now(), pads(h));
    show(h, s, ui, 0, UiFor::Take, None, 0..0, true);
}

/// "You do not have enough room...": the same. casefull.rs draws it and does
/// the choice.
fn case_full_screen(h: &mut Host, s: &mut State, frame: u64) {
    use crate::casefull;
    let serial = casefull::serial();
    if s.case_seen != serial {
        // Opened: the press that said Take does nothing more.
        s.case_seen = serial;
        case_opened(s);
    }
    let click = s.low_click.take().and_then(|p| casefull::at(s.scheme, p));
    let key = case_keys(s);
    // One choice an opening (again if nothing came of it in half a second).
    let done = s.case_done.is_some_and(|(n, f)| n == serial && frame < f + 30);
    if let Some(a) = click.or(key).filter(|_| !done) {
        s.case_done = Some((serial, frame));
        casefull::choose(a);
        crate::sound::play(crate::sound::SELECT);
        log_input(|| format!("case full: {a:?}, frame {frame}"));
    }
    casefull::set_hover(s.mouse_at.filter(|_| s.cursor).and_then(|p| casefull::at(s.scheme, p)));
    let ui = notice::frame(h.ui.now(), pads(h));
    show(h, s, ui, 0, UiFor::CaseFull, None, 0..0, true);
}

/// "You Are Dead": a key for each button, a click on one; everything else
/// does nothing. The choice presses the game's own button (not drawn) once
/// the game takes it. dead.rs draws it.
fn dead_screen(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    use crate::dead;
    if s.dead_seen != dead::serial() {
        s.dead_seen = dead::serial();
        dead_opened(s);
    }
    let click = s.low_click.take().and_then(|p| dead::at(s.scheme, p));
    let key = dead_keys(s);
    if s.dead_choice.is_none() {
        if let Some(a) = click.or(key) {
            s.dead_choice = Some(a);
            log_input(|| format!("dead screen: {a:?}, frame {frame}"));
        }
    }
    if let Some(a) = s.dead_choice.filter(|_| dead::ready(h) && !s.dead_pressed.is_some_and(|f| frame < f + 30)) {
        s.dead_pressed = Some(frame);
        // The game looks at the touches every 3 to 4 frames: one of 3 could
        // fall between (2026-12-15).
        queue_hold(s, frame, &dead::press(a), 10);
    }
    play_taps(h, c, s, frame);
    if c.halt != 0 {
        return;
    }
    dead::set_hover(s.mouse_at.filter(|_| s.cursor).and_then(|p| dead::at(s.scheme, p)));
    let ui = notice::frame(h.ui.now(), pads(h));
    show(h, s, ui, 0, UiFor::Dead, None, 0..0, true);
}

/// "Results": as the dead screen, with Scores for Quit (results.rs draws it).
fn results_screen(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    use crate::results;
    if s.results_seen != results::serial() {
        s.results_seen = results::serial();
        dead_opened(s);
    }
    // Only once the buttons are there to see, as in the game: the time runs
    // out in the middle of a fight, and Space, E or A still being pressed for
    // it would start a new run before the results could be read.
    let click = s.low_click.take().filter(|_| results::ready()).and_then(results::at);
    let key = dead_keys(s).filter(|_| results::ready());
    if s.dead_choice.is_none() {
        if let Some(a) = click.or(key) {
            s.dead_choice = Some(a);
            log_input(|| format!("results screen: {}, frame {frame}", if a == crate::dead::Act::Retry { "Retry" } else { "Scores" }));
        }
    }
    if let Some(a) = s.dead_choice.filter(|_| results::ready() && !s.dead_pressed.is_some_and(|f| frame < f + 30)) {
        s.dead_pressed = Some(frame);
        // The game's buttons stand where the dead screen's do.
        queue_hold(s, frame, &crate::dead::press(a), 10);
    }
    play_taps(h, c, s, frame);
    if c.halt != 0 {
        return;
    }
    results::set_hover(s.mouse_at.filter(|_| s.cursor).and_then(results::at));
    let ui = notice::frame(h.ui.now(), pads(h));
    show(h, s, ui, 0, UiFor::Results, None, 0..0, true);
}

/// The merchant, the keypad, a memo, the end of a chapter, a message: round.rs says what
/// is there (and draws it), the game does what is asked on its next step.
fn round_screen(h: &mut Host, s: &mut State, frame: u64, now: f64) {
    use crate::round::{self, Act as R, Cmd, Nav};
    if s.round_seen != round::serial() {
        s.round_seen = round::serial();
        // What is held opened it or belongs to the page before.
        s.all_stale();
        s.right_click = false;
        s.low_click = None;
        s.wheel = 0;
        s.arrow = None;
        s.nav_dir = menu_dir(s);
        s.nav_next = f64::MAX;
        s.hover = s.hover.filter(|_| s.cursor);
    }
    let Some(v) = round::view(h, frame) else {
        let ui = notice::frame(now, pads(h));
        show(h, s, ui, 0, UiFor::Round, None, 0..0, true);
        return;
    };
    let grid = v.nav == Nav::Grid;
    let own_box = crate::shop::own_box(frame);
    let set = |n: usize| if grid { crate::keypad::set_focus(n) } else { crate::shop::set_focus(n) };
    let cur = if grid { crate::keypad::focus() } else { crate::shop::focus() };
    let mut asked = None;
    // The pointer: the box goes where it moves (not onto a list's row: a
    // click selects there).
    if let Some(n) = s.hover.take().filter(|_| v.hover).and_then(|p| v.rows.iter().position(|r| inside(*r, p))) {
        if n != cur {
            set(n);
            crate::sound::play(crate::sound::HIGHLIGHT);
        }
    }
    if let Some(p) = s.low_click.take() {
        if let Some(a) = v.button_at(p) {
            asked = Some(Cmd::Act(a));
        } else if let Some(n) = v.rows.iter().position(|r| inside(*r, p)) {
            if v.hover {
                set(n);
            }
            asked = Some(Cmd::Row(n));
        } else if let Some(by) = items_arrow(p).filter(|_| v.touch.is_some()) {
            asked = Some(Cmd::Move(by));
            s.arrow = Some((by, now + NAV_DELAY));
        }
    }
    if v.touch.is_none() {
        s.arrow = None;
    } else if let Some((by, at)) = s.arrow.filter(|a| now >= a.1) {
        if s.mouse_at.and_then(items_arrow) == Some(by) {
            asked = Some(Cmd::Move(by));
        }
        s.arrow = Some((by, at + NAV_REPEAT));
    }
    let wheel = std::mem::take(&mut s.wheel);
    if wheel != 0 && matches!(v.nav, Nav::Rows | Nav::Pages) && !own_box {
        asked = Some(Cmd::Move(-wheel.signum()));
    }
    // Directions: a press moves once, holding repeats (a memo: no repeat, and
    // not what walks: it opens while the player still moves).
    let dir = if v.nav == Nav::Turn { turn_dir(s) } else { menu_dir(s) };
    let fresh = dir != s.nav_dir;
    if dir == (0, 0) {
        s.nav_dir = dir;
    } else if fresh || now >= s.nav_next {
        s.nav_next = now + if fresh { NAV_DELAY } else { NAV_REPEAT };
        s.nav_dir = dir;
        s.cursor = false;
        match v.nav {
            Nav::Turn if fresh && dir.0 != 0 => asked = Some(Cmd::Act(if dir.0 > 0 { R::Next } else { R::Prev })),
            Nav::Rows | Nav::Pages if dir.1 != 0 && !own_box => asked = Some(Cmd::Move(dir.1)),
            Nav::Rows | Nav::Grid => {
                let to = if grid { crate::keypad::step(cur, dir) } else { (cur as i32 + dir.1).clamp(0, v.rows.len().max(1) as i32 - 1) as usize };
                if to != cur {
                    set(to);
                    crate::sound::play(crate::sound::HIGHLIGHT);
                }
            }
            _ => {}
        }
    }
    let (up, dn) = pages_on(s, v.nav);
    for (on, which, by) in [(up, "page back", -crate::shop::PAGE), (dn, "page on", crate::shop::PAGE)] {
        let hit = pressed(s, which, on);
        if hit && v.nav == Nav::Pages {
            s.cursor = false;
            asked = Some(Cmd::Move(by));
        } else if hit && v.nav == Nav::Turn {
            // A memo's pages: Q / E, LB / RB, as its hints show.
            s.cursor = false;
            asked = Some(Cmd::Act(if by > 0 { R::Next } else { R::Prev }));
        }
    }
    let confirm = down(s, confirm_keys(v.confirm), &[Button::A]);
    if pressed(s, "confirm", confirm) {
        s.cursor = false;
        if v.hover {
            asked = Some(Cmd::Row(if grid { crate::keypad::focus() } else { crate::shop::focus() }));
        } else if v.has(R::Go) {
            asked = Some(Cmd::Act(R::Go));
        }
    }
    // Backspace goes back too, but on the keypad it empties the field.
    let clear = down(s, &[K::Backspace], &[printed(Button::X)]);
    if pressed(s, "clear", clear) && v.has(R::Clear) {
        s.cursor = false;
        asked = Some(Cmd::Act(R::Clear));
    }
    let back = down(s, if grid { &[K::Escape] } else { &[K::Escape, K::Backspace] }, &[Button::B]);
    if pressed(s, "back", back) | std::mem::take(&mut s.right_click) {
        if v.any {
            asked = Some(Cmd::Act(R::Go));
        } else if v.has(R::Back) {
            asked = Some(Cmd::Act(R::Back));
        }
    }
    if let Some(a) = asked {
        log_input(|| format!("{}: {a:?}, frame {frame}", gamestate::screen(frame).map_or("", |x| x.name)));
        round::ask(a);
    }
    // Typed digits go straight in, every one of them.
    for n in typed(s) {
        if grid {
            s.cursor = false;
            set(n);
            log_input(|| format!("keypad: typed key {n}, frame {frame}"));
            round::ask(Cmd::Row(n));
        }
    }
    round::set_hover(s.mouse_at.filter(|_| s.cursor).and_then(|p| v.button_at(p)));
    let ui = notice::frame(now, pads(h));
    show(h, s, ui, 0, UiFor::Round, None, 0..0, true);
}

/// The keypad's keys typed this pass: both number rows, * (Shift+8, the
/// numpad's) and # (Shift+3).
fn typed(s: &mut State) -> Vec<usize> {
    const DIGITS: [(K, K, &str, u8); 10] = [
        (K::_0, K::Kp0, "type 0", b'0'),
        (K::_1, K::Kp1, "type 1", b'1'),
        (K::_2, K::Kp2, "type 2", b'2'),
        (K::_3, K::Kp3, "type 3", b'3'),
        (K::_4, K::Kp4, "type 4", b'4'),
        (K::_5, K::Kp5, "type 5", b'5'),
        (K::_6, K::Kp6, "type 6", b'6'),
        (K::_7, K::Kp7, "type 7", b'7'),
        (K::_8, K::Kp8, "type 8", b'8'),
        (K::_9, K::Kp9, "type 9", b'9'),
    ];
    let shift = s.keys.contains(&K::LShift) || s.keys.contains(&K::RShift);
    let mut out = Vec::new();
    for (row, pad, name, ch) in DIGITS {
        let on = down(s, &[row, pad], &[]);
        if pressed(s, name, on) {
            let ch = match ch {
                b'8' if shift => b'*',
                b'3' if shift => b'#',
                c => c,
            };
            out.extend(crate::keypad::key_of(ch));
        }
    }
    let star = down(s, &[K::KpMultiply], &[]);
    if pressed(s, "type *", star) {
        out.extend(crate::keypad::key_of(b'*'));
    }
    out
}

/// The one thing the Credits and the unlock notices do.
fn bar_button(x: &Screen) -> Option<Btn> {
    match x.kind {
        Kind::Credits => x.back,
        Kind::Unlocked => x.next,
        _ => None,
    }
}

fn bar_acts(x: &Screen) -> [Act; 1] {
    [if x.kind == Kind::Credits { Act::Skip } else { Act::Continue }]
}

fn bar_rect(x: Option<&Screen>, scheme: Scheme) -> Option<[f32; 4]> {
    actions::rail_rect(scheme, &bar_acts(x?), actions::BOTTOM)
}

/// The Credits (Esc / B, a right click: Skip) and the notices after them
/// (E / Enter / Space / A: Continue); nothing else does anything there.
fn bar_screen(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64, scr: Option<&'static Screen>, pointer: bool) {
    let Some(x) = scr else { return };
    s.wheel = 0;
    s.hover = None;
    let confirm = down(s, confirm_keys(Confirm::E), &[Button::A]);
    let confirm = pressed(s, "confirm", confirm);
    let back = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    let back = pressed(s, "back", back) | std::mem::take(&mut s.right_click);
    if if x.kind == Kind::Credits { back } else { confirm } {
        if let Some(b) = bar_button(x) {
            log_input(|| format!("menu: {}, frame {frame}", b.name));
            queue_hold(s, frame, &b, 6);
        }
    }
    play_taps(h, c, s, frame);
    let mut ui = actions::rail(s.scheme, &bar_acts(x), actions::BOTTOM);
    let notice_at = ui.len();
    ui.extend(notice::frame(h.ui.now(), pads(h)));
    crate::menus::built(scr, None);
    show(h, s, ui, notice_at, UiFor::Menu, None, 0..0, pointer);
}

/// A cutscene with timed circles (qte.rs, mock B 2026-12-17): the player's
/// move keys, the arrows, the D-pad or the stick that moves Leon (a clear
/// direction) send that direction once a circle is up, one press per circle; what was held when
/// it came counts only after being let go. Enter, Esc and right click do
/// nothing; the mouse click on the circle reaches the game as everywhere.
fn qte_scene(h: &mut Host, s: &mut State, frame: u64, scr: Option<&'static Screen>, pointer: bool) {
    use crate::qte;
    s.wheel = 0;
    s.hover = None;
    s.right_click = false;
    let k = qte::prompt_object(h);
    if k != s.qte_seen {
        s.qte_seen = k;
        // (The same circle object comes again when the scene is played again.)
        s.qte_sent = 0;
        if k != 0 {
            // A new circle: what was held before this pass is from before
            // it (what went down in this very pass is for the circle).
            s.stale_before(|b| menu_way(b) || moves(b));
            // (The stick needs no reset: one that went out before the circle
            // has used its turn and counts again after the middle.)
        }
    }
    let mut way = None;
    for (code, a, arrow, b, name) in [
        (qte::UP, Action::MoveForward, K::Up, Button::DPadUp, "qte up"),
        (qte::DOWN, Action::MoveBack, K::Down, Button::DPadDown, "qte down"),
        (qte::LEFT, Action::MoveLeft, K::Left, Button::DPadLeft, "qte left"),
        (qte::RIGHT, Action::MoveRight, K::Right, Button::DPadRight, "qte right"),
    ] {
        // (An arrow works too, unless the player gave it another direction.)
        let on = act(s, a) || down(s, &[], &[b]) || !moves(Bind::Key(arrow)) && down(s, &[arrow], &[]);
        if pressed(s, name, on) && way.is_none() {
            way = Some(code);
        }
    }
    // The stick: once in a clear direction, then back to the middle.
    let (x, y) = s.move_raw();
    if dead_zone((x, y)) == (0.0, 0.0) {
        s.qte_stick_free = true;
    } else if s.qte_stick_free {
        if let Some(w) = qte::stick_way(x, y) {
            s.qte_stick_free = false;
            way = way.or(Some(w));
        }
    }
    if let (Some(code), Some(_)) = (way, qte::prompt(h)) {
        if s.qte_sent != k {
            s.qte_sent = k;
            qte::press(code);
            log_input(|| format!("qte: press {code}, frame {frame}"));
        }
    }
    let ui = Vec::new();
    let notice_at = ui.len();
    let mut ui = ui;
    ui.extend(notice::frame(h.ui.now(), pads(h)));
    crate::menus::built(scr, None);
    show(h, s, ui, notice_at, UiFor::Menu, None, 0..0, pointer);
}

/// A left press, move or release on a save list: moved, it scrolls the list
/// (and never chooses, the user, 2026-12-15); let go where it went down, it
/// chooses that row. Nothing of it reaches the game. False: not for the list.
fn list_mouse(s: &mut State, saves: &Screen, p: u32, at: (f32, f32), frame: u64) -> bool {
    use crate::menus;
    match p {
        0 if menus::on_list(at) => {
            let row = menus::buttons(saves).unwrap_or_default().iter().find(|b| inside(b.rect, at)).map(|b| b.name);
            s.list_press = Some(ListPress { at, scroll: menus::scroll(), row, moved: false });
            true
        }
        // Beside the list only the game's back button takes a press.
        0 => at.0 >= 62.0,
        1 => {
            let Some(d) = s.list_press.as_mut() else { return false };
            d.moved |= (at.0 - d.at.0).abs() > DRAG || (at.1 - d.at.1).abs() > DRAG;
            if d.moved {
                menus::scroll_to(d.scroll - (at.1 - d.at.1).round() as i32);
            }
            true
        }
        _ => {
            let Some(d) = s.list_press.take() else { return false };
            if let Some(row) = d.row.filter(|_| !d.moved) {
                log_input(|| format!("menu: click {row}, frame {frame}"));
                menus::choose(saves, row);
            }
            true
        }
    }
}

/// Just died: what is held (E, Space, the aim...) does nothing until let go
/// and pressed again.
fn dead_opened(s: &mut State) {
    s.all_stale();
    s.right_click = false;
    s.low_click = None;
    s.dead_choice = None;
    s.dead_pressed = None;
    s.taps.clear();
    s.was.remove("dead: retry");
    s.was.remove("dead: quit");
}

fn case_opened(s: &mut State) {
    s.all_stale();
    s.right_click = false;
    s.low_click = None;
    s.was.remove("case: ok");
    s.was.remove("case: items");
}

/// The button pressed this pass: Items is the phone's key, everything else
/// that chooses or goes back OK.
fn case_keys(s: &mut State) -> Option<crate::casefull::Act> {
    let ok = down(s, &[K::E, K::Return, K::KpEnter, K::Space, K::Escape, K::Backspace], &[Button::A, Button::B]);
    let ok = pressed(s, "case: ok", ok) | std::mem::take(&mut s.right_click);
    let items = down(s, &[], &[Button::Start]) || SETS.into_iter().any(|set| s.holds(bindings::now().of(set).items()));
    let items = pressed(s, "case: items", items);
    if ok {
        Some(crate::casefull::Act::Ok)
    } else {
        items.then_some(crate::casefull::Act::Items)
    }
}

/// The button pressed this pass by a key, the pad or a right click.
fn dead_keys(s: &mut State) -> Option<crate::dead::Act> {
    let retry = down(s, &[K::Return, K::KpEnter, K::Space, K::E], &[Button::A]);
    let retry = pressed(s, "dead: retry", retry);
    let quit = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    let quit = pressed(s, "dead: quit", quit) | std::mem::take(&mut s.right_click);
    if retry {
        Some(crate::dead::Act::Retry)
    } else {
        quit.then_some(crate::dead::Act::Quit)
    }
}

fn inside(r: [f32; 4], p: (f32, f32)) -> bool {
    p.0 >= r[0] && p.1 >= r[1] && p.0 < r[0] + r[2] && p.1 < r[1] + r[3]
}

/// The direction held in menus (D-pad, arrows, W A S D, the left stick).
fn menu_dir(s: &State) -> (i32, i32) {
    let on = |b: Button, k: K, w: K| down(s, &[k, w], &[b]);
    let (sx, sy) = s.left_stick();
    let x = (on(Button::DPadRight, K::Right, K::D) || sx > 0.6) as i32 - (on(Button::DPadLeft, K::Left, K::A) || sx < -0.6) as i32;
    let y = (on(Button::DPadDown, K::Down, K::S) || sy > 0.6) as i32 - (on(Button::DPadUp, K::Up, K::W) || sy < -0.6) as i32;
    (x, y)
}

/// The direction that turns a memo's pages: the arrows and the D-pad. W A S D
/// and the left stick walk, and a memo opens in the middle of that: they turned
/// pages unasked (the user, 2026-12-27).
fn turn_dir(s: &State) -> (i32, i32) {
    let on = |b: Button, k: K| down(s, &[k], &[b]) as i32;
    (on(Button::DPadRight, K::Right) - on(Button::DPadLeft, K::Left), 0)
}

/// The next button from `cur` in direction (dx, dy): ahead of it, scored by
/// the distance ahead plus twice the distance aside.
fn step(list: &[Btn], cur: (f32, f32), dx: i32, dy: i32) -> Option<Btn> {
    let (dx, dy) = (dx as f32, dy as f32);
    list.iter()
        .filter(|b| crate::screens::enabled(b))
        .filter_map(|b| {
            let (vx, vy) = (b.centre().0 - cur.0, b.centre().1 - cur.1);
            let ahead = vx * dx + vy * dy;
            let aside = (vx * dy - vy * dx).abs();
            (ahead > 1.0).then_some((ahead + 2.0 * aside, *b))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|e| e.1)
}

/// The row `by` further down (up: negative) than `from`, or the last (first)
/// one; None at that end already.
fn jump(list: &[Btn], from: &str, by: i32) -> Option<Btn> {
    let n = list.iter().position(|b| b.name == from)?;
    let to = (n as i32 + by).clamp(0, list.len() as i32 - 1) as usize;
    (to != n).then(|| list[to])
}

/// The buttons of a phone list as the game has it (phone.rs): Items, the Log
/// and Key Items give their one stop (the selected row: the middle slot, or the one a touch
/// chose), or none if there is no item; the others all their rows.
fn live_rows(x: &Screen, r: crate::phone::Rows) -> Vec<Btn> {
    if crate::phone::is_list_screen(x) {
        return x.buttons.iter().filter(|_| r.count > 0).map(|b| Btn { rect: [b.rect[0], b.rect[1] + r.offset, b.rect[2], b.rect[3]], ..*b }).collect();
    }
    // The row's frame, as the box sits on the port's other lists: 1 inside.
    x.buttons.iter().zip(r.rects).map(|(b, [x, y, w, h])| Btn { rect: [x, y + 1.0, w, h - 2.0], ..*b }).collect()
}

/// A left click on the phone's lists that doesn't go to the game as a touch:
/// a row of the item's actions or a dialog is chosen in the game itself (a
/// touch there is often lost, phone.rs), and the hand of the Items page,
/// which isn't drawn, does nothing (the Log's opens the note).
fn phone_click(at: Option<(f32, f32)>, frame: u64) -> bool {
    let (Some(at), Some(x)) = (at, gamestate::screen(frame)) else { return false };
    if crate::phone::is_list_screen(x) {
        let hand = inside(crate::screens::HAND.rect, at);
        if hand && std::ptr::eq(x, &crate::screens::PHONE_LOG) {
            log_input(|| format!("menu: click the hand's corner, frame {frame}"));
            crate::phone::choose(0);
        }
        // Over and under the three slots the game still has the rows scrolled
        // out of sight, and a touch would select one.
        return hand || hidden_row(at);
    }
    let Some(rows) = crate::phone::rows(x) else { return false };
    match live_rows(x, rows).iter().position(|b| inside(b.rect, at)) {
        Some(row) => {
            crate::phone::choose(row);
            log_input(|| format!("menu: click row {}, frame {frame}", row + 1));
            true
        }
        None => false,
    }
}

/// A point of the Items page over or under the list's slots, where only rows
/// out of sight would take a touch.
fn hidden_row(at: (f32, f32)) -> bool {
    let [x, y, w, h] = crate::screens::ITEMS_SLOTS;
    (x..x + w).contains(&at.0) && !(y..y + h).contains(&at.1)
}

/// The way an arrow of the Items page points: -1 up, 1 down.
fn items_arrow(at: (f32, f32)) -> Option<i32> {
    use crate::screens::{ITEMS_DOWN, ITEMS_UP};
    if inside(ITEMS_UP, at) { Some(-1) } else { inside(ITEMS_DOWN, at).then_some(1) }
}

/// A point on the selected row of the Items page or the Log (the whole row:
/// 2 more than the box all round). Nothing opens in Key Items.
fn on_selected_item(x: &Screen, at: (f32, f32)) -> bool {
    let row = |b: &Btn| [b.rect[0] - 2.0, b.rect[1] - 2.0, b.rect[2] + 4.0, b.rect[3] + 4.0];
    crate::phone::is_list_screen(x)
        && inside(crate::screens::ITEMS_SLOTS, at)
        && !std::ptr::eq(x, &crate::screens::PHONE_KEYS)
        && crate::phone::rows(x).is_some_and(|r| r.selected.is_some() && live_rows(x, r).iter().any(|b| inside(row(b), at)))
}

/// Which way the keys, the D-pad or the left stick move the Map, at most 1
/// long; the stick by how far it is held.
fn map_way(s: &State) -> (f32, f32) {
    let on = |b: Button, k: K, w: K| down(s, &[k, w], &[b]) as i32 as f32;
    let x = on(Button::DPadRight, K::Right, K::D) - on(Button::DPadLeft, K::Left, K::A);
    let y = on(Button::DPadDown, K::Down, K::S) - on(Button::DPadUp, K::Up, K::W);
    if (x, y) != (0.0, 0.0) {
        let l = x.hypot(y);
        return (x / l, y / l);
    }
    let (x, y) = dead_zone(s.left_stick());
    let m = x.hypot(y);
    if m == 0.0 {
        return (0.0, 0.0);
    }
    let k = ((m - DEAD_ZONE) / (FULL_TILT - DEAD_ZONE)).clamp(0.0, 1.0) / m;
    (x * k, y * k)
}

/// Whether the Items page's selection can go a row up (-1) or down (1).
fn can_move(by: i32, r: &crate::phone::Rows) -> bool {
    r.selected.is_some_and(|n| if by > 0 { n + 1 < r.count } else { n > 0 })
}

/// Queues a tap on finger PRESS.
fn queue_press(s: &mut State, frame: u64, b: &Btn) {
    queue_hold(s, frame, b, 3);
}

/// The same, held for `n` frames.
fn queue_hold(s: &mut State, frame: u64, b: &Btn, n: u64) {
    if !s.taps.is_empty() {
        return;
    }
    let (cx, cy) = b.press_at();
    s.taps.push((frame, 0, cx, cy));
    s.taps.push((frame + n, 3, cx, cy));
}

fn play_taps(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    while let Some(&(f, phase, x, y)) = s.taps.first() {
        if frame < f {
            break;
        }
        s.taps.remove(0);
        touch::finger_at(h, c, PRESS, phase, x, y);
        if c.halt != 0 {
            return;
        }
    }
}

/// The arms of the D-pad / arrow keys that move the box on this list.
fn move_arms(list: &[Btn]) -> &'static str {
    let spread = |f: fn(&Btn) -> f32| {
        let (lo, hi) = list.iter().map(f).fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        hi - lo > 8.0
    };
    match (spread(|b| b.centre().0), spread(|b| b.centre().1)) {
        (true, true) => "udlr",
        (true, false) => "lr",
        _ => "ud",
    }
}

/// Moves the OS cursor to landscape point `p` (the right stick's pointer).
fn warp(h: &mut Host, s: &mut State, p: (f32, f32)) {
    if let Some(w) = touch::landscape_to_window(h, p.0, p.1) {
        s.warped = Some(w);
        if let Some(g) = h.gfx.as_mut() {
            g.window.warp(w.0, w.1);
        }
    }
}

/// Menus and the other screens out of gameplay.
fn menu(h: &mut Host, c: &mut Cpu, s: &mut State, frame: u64) {
    let now = h.ui.now();
    let dt = if s.last == 0.0 { 0.0 } else { (now - s.last).clamp(0.0, 0.1) as f32 };
    s.last = now;
    let scr: Option<&'static Screen> = gamestate::screen(frame);
    // The phone's lists: the rows the game has now (phone.rs).
    // So are those of Load Game, Mercenary and High scores (menus.rs).
    let own = scr.and_then(crate::menus::buttons);
    let own_rows = own.is_some();
    let live = own.or_else(|| scr.and_then(|x| Some(live_rows(x, crate::phone::rows(x)?))));
    // Rows the game has now are chosen in the game itself; all others get a tap.
    let game_rows = live.is_some();
    // A label wider than its box, in the language on screen (screens.rs).
    let live = live.or_else(|| crate::screens::fitted(scr?, crate::tutorial::language(h)?));
    let saves = scr.filter(|x| crate::menus::is_saves(x));
    let list: &[Btn] = live.as_deref().unwrap_or(scr.map_or(&[], |x| x.buttons));
    let is = |t: &Screen| scr.is_some_and(|x| std::ptr::eq(x, t));
    // Items, the Log and Key Items: one stop, the game's selected row.
    let items = scr.is_some_and(crate::phone::is_list_screen);
    let (log, keys) = (is(&crate::screens::PHONE_LOG), is(&crate::screens::PHONE_KEYS));
    let (map, note) = (is(&crate::screens::PHONE_MAP), is(&crate::screens::PHONE_NOTE));
    let item_rows = scr.filter(|_| items).and_then(crate::phone::rows).unwrap_or_default();
    let confirm_dialog = scr.is_some_and(|x| std::ptr::eq(x, &crate::screens::PHONE_CONFIRM) || std::ptr::eq(x, &crate::screens::CONFIRM));
    let kind = scr.map(|x| x.kind);
    hud::set_mode(if matches!(kind, Some(Kind::Menu | Kind::Title)) { hud::Mode::Menu } else { hud::Mode::None });
    let pointer = pointer_allowed(s, frame);
    if kind == Some(Kind::Story) && now - s.moved > POINTER_REST {
        s.cursor = false;
    }
    // Out of gameplay: no interact prompt offered. One that was up when the
    // game left gameplay without a screen the port knows (the ladder's climb,
    // the hatch's drop, the window's jump, a cutscene: the player's update
    // stops a few frames after E) finishes its fade-out as it was; on a known
    // screen (phone, radio, story, title...) it is gone at once.
    hud::set_action_prompt(false);
    s.used = None;
    let prompt_ui = {
        let mut fade = INTERACT.lock().unwrap();
        if scr.is_some() {
            *fade = crate::interact::Fade::new();
            Vec::new()
        } else {
            let scheme = s.scheme;
            fade.frame(now, None, false, glyphs::action(scheme, Action::Interact).as_ref())
        }
    };
    // What the game has greyed (screens::Cond), read every pass.
    crate::screens::refresh(h);
    // A new screen: the box goes to its first button the game has enabled;
    // with a controller the cursor hides.
    let name = scr.map(|x| x.name);
    if name != s.screen {
        s.presses_done();
        // The key that pressed "Take" or "Retry" does nothing on what it led to until
        // it is let go.
        let held = |k: Option<Kind>| matches!(k, Some(Kind::Round | Kind::Credits | Kind::Unlocked));
        let page = crate::screens::ACHIEVEMENTS.name;
        let ours = |n: Option<&str>| n.is_some_and(|n| n == page || n == crate::screens::RECOMP.name || n == crate::screens::PHONE_RECOMP.name);
        if ours(name) || ours(s.screen) || matches!(s.screen, Some("take" | "case full" | "dead" | "results")) || held(kind) || s.held_screen {
            s.all_stale();
        }
        // The phone opened, or its Map did or went: nothing held moves the
        // Map or a list, or changes the floor.
        let phone = name.is_some_and(|n| n.starts_with("phone: "));
        if (phone && s.screen.is_none()) || map || s.screen == Some(crate::screens::PHONE_MAP.name) {
            s.all_stale();
            s.stale_stick = dead_zone(s.stick) != (0.0, 0.0);
        }
        s.held_screen = held(kind);
        let from_page = s.screen == Some(page) && is(&crate::screens::EXTRAS);
        let from_recomp = ours(s.screen) && (is(&crate::screens::OPTIONS) || is(&crate::screens::PHONE_OPTIONS));
        if scr.is_some_and(is_recomp) || from_recomp {
            s.all_stale();
            s.stale_stick = dead_zone(s.stick) != (0.0, 0.0);
            s.page = Page::default();
            s.wheel = 0;
            s.hover = None;
        }
        s.screen = name;
        s.focus = if confirm_dialog {
            // Yes / No: never on Yes by itself.
            list.last().map(|b| b.name)
        } else if from_page {
            Some(crate::achievements_ui::NAME)
        } else if from_recomp {
            Some(crate::settings_ui::NAME)
        } else if let Some(row) = crate::tutorial::language(h).filter(|_| is(&crate::screens::LANGUAGE)).and_then(crate::screens::language_row) {
            // Language: the one the game is in.
            Some(row)
        } else {
            let start = crate::menus::start().filter(|_| own_rows).and_then(|n| list.iter().find(|b| b.name == n));
            start.or(list.iter().find(|b| crate::screens::enabled(b))).or(list.first()).map(|b| b.name)
        };
        if s.scheme == Scheme::Controller {
            s.cursor = false;
        }
        if kind != Some(Kind::Title) {
            s.quit = None;
        }
        log_input(|| format!("menu: screen {}, frame {frame}", name.unwrap_or("(unknown)")));
    }
    // Rows read from the game: the first one, once they are there.
    if own_rows && !s.focus.is_some_and(|n| list.iter().any(|b| b.name == n)) {
        // (Select stage: the one picked before.)
        let start = crate::menus::start().and_then(|n| list.iter().find(|b| b.name == n));
        s.focus = start.or(list.first()).map(|b| b.name);
    }
    if saves.is_none() {
        s.list_press = None;
    } else if crate::menus::scroll() != s.list_scroll {
        // Scrolled under a resting pointer: the box goes to the row there.
        s.list_scroll = crate::menus::scroll();
        if s.cursor {
            s.hover = s.mouse_at;
        }
    }
    // Never on a button the game has greyed (it can grey one after the
    // screen opened): the first enabled one instead.
    if let Some(b) = s.focus.and_then(|n| list.iter().find(|b| b.name == n)) {
        if !crate::screens::enabled(b) {
            if let Some(first) = list.iter().find(|b| crate::screens::enabled(b)) {
                s.focus = Some(first.name);
            }
        }
    }
    // Items: the box is on the game's own selection, wherever that is (none
    // while the list is dragged, or with no items).
    if items {
        s.focus = list.first().map(|b| b.name);
    }
    // The box moving makes the game's list sound (ui_highlight), as its
    // own lists do (0xa6cae); a press that can't move it makes none (sound.rs `DUD`).
    let was = s.focus;
    // The right stick moves the pointer (the OS cursor), from the box's
    // right end when it was hidden.
    let (rx, ry) = s.rstick;
    let far = (rx * rx + ry * ry).sqrt() > DEAD_ZONE;
    s.page.stick_waits &= far;
    if far && !s.page.stick_waits && !waits(s) {
        let cur = s.focus.and_then(|n| list.iter().find(|b| b.name == n));
        let mut p = match (s.cursor, s.mouse_at, cur) {
            (true, Some(p), _) => p,
            (_, _, Some(b)) => (b.rect[0] + b.rect[2] - 10.0, b.centre().1),
            (_, Some(p), None) => p,
            _ => (240.0, 160.0),
        };
        if s.cursor {
            p = ((p.0 + rx * POINTER_SPEED * dt).clamp(0.0, 479.0), (p.1 + ry * POINTER_SPEED * dt).clamp(0.0, 319.0));
        }
        s.cursor = true;
        s.by_stick = true;
        s.moved = now;
        s.mouse_at = Some(p);
        s.hover = Some(p);
        warp(h, s, p);
    }
    if s.quit.is_some() {
        quit_dialog(h, s, frame, now);
        return;
    }
    if kind == Some(Kind::Take) {
        take_screen(h, s, frame);
        return;
    }
    if kind == Some(Kind::CaseFull) {
        case_full_screen(h, s, frame);
        return;
    }
    if kind == Some(Kind::Dead) {
        dead_screen(h, c, s, frame);
        return;
    }
    if kind == Some(Kind::Results) {
        results_screen(h, c, s, frame);
        return;
    }
    if kind == Some(Kind::Round) {
        round_screen(h, s, frame, now);
        return;
    }
    if let Some(Kind::Credits | Kind::Unlocked) = kind {
        bar_screen(h, c, s, frame, scr, pointer);
        return;
    }
    if is(&crate::screens::ACHIEVEMENTS) {
        achievements_page(h, s, frame, now, pointer);
        return;
    }
    if scr.is_some_and(is_recomp) {
        recomp_page(h, s, frame, now, pointer);
        return;
    }
    // A cutscene with timed circles: no Next / Skip (it can't be skipped);
    // the directions hit the circles.
    if kind == Some(Kind::Story) && crate::qte::scene_has_circles(h) {
        qte_scene(h, s, frame, scr, pointer);
        return;
    }
    // A cutscene's Next / Skip: the game's skip arrow is up.
    let story_arrow = kind == Some(Kind::Story) && crate::qte::skip_arrow(h);
    // The pointer moved over a button: the box goes there (only while it
    // moves: a D-pad choice stands with the pointer resting elsewhere).
    if let Some(p) = s.hover.take() {
        if let Some(b) = list.iter().find(|b| inside(b.rect, p) && crate::screens::enabled(b)) {
            s.focus = Some(b.name);
        }
    }
    // A save list: the wheel scrolls it; the box stays on a row in sight.
    if saves.is_some() && !list.is_empty() {
        if s.wheel != 0 {
            crate::menus::wheel(-s.wheel);
        }
        if let Some(n) = s.focus.and_then(|n| list.iter().position(|b| b.name == n)) {
            s.focus = Some(list[crate::menus::in_sight(n)].name);
        }
    }
    let cur = s.focus.and_then(|n| list.iter().find(|b| b.name == n)).copied();
    // Direction: a press moves once, holding repeats; it hides the cursor.
    let dir = menu_dir(s);
    // The Map moves as long as they are held; a note turns a page a press.
    crate::pda::set_way(if map { map_way(s) } else { (0.0, 0.0) });
    crate::pda::set_pointer(s.mouse_at.filter(|_| map && s.cursor));
    if map || note {
        let (back, on) = if map {
            let (up, dn) = (act(s, Action::FloorUp), act(s, Action::FloorDown));
            (pressed(s, "floor down", dn), pressed(s, "floor up", up))
        } else {
            let back = act(s, Action::PrevPage);
            let on = act(s, Action::NextPage);
            let (back, on) = (pressed(s, "page back", back), pressed(s, "page on", on));
            (back || (dir.0 < 0 && dir != s.nav_dir), on || (dir.0 > 0 && dir != s.nav_dir))
        };
        s.nav_dir = dir;
        if back || on {
            log_input(|| format!("menu: {} {}, frame {frame}", if map { "floor" } else { "note page" }, if on { "up" } else { "down" }));
            s.cursor = false;
            crate::pda::turn(if on { 1 } else { -1 });
        }
    } else if dir == (0, 0) {
        s.nav_dir = dir;
    } else if dir != s.nav_dir || now >= s.nav_next {
        s.nav_next = now + if dir != s.nav_dir { NAV_DELAY } else { NAV_REPEAT };
        s.nav_dir = dir;
        s.cursor = false;
        let next = match saves {
            // By its order: the rows out of sight count too.
            Some(_) => cur.filter(|_| dir.1 != 0).and_then(|b| jump(list, b.name, dir.1)),
            None => cur.and_then(|b| step(list, b.centre(), dir.0, dir.1)),
        };
        // Items: the game's own selection moves, with its sound (not asked past
        // an end: that is its "can't" sound).
        if items && dir.1 != 0 && can_move(dir.1, &item_rows) {
            log_input(|| format!("menu: items {}, frame {frame}", if dir.1 > 0 { "down" } else { "up" }));
            crate::phone::move_selection(dir.1);
        }
        // Settings: Left / Right on a slider move it a level.
        let slider = cur.filter(|_| dir.0 != 0 && scr.is_some_and(|x| x.adjust)).and_then(|b| crate::sliders::of(b.name));
        if let Some(i) = slider.filter(|&i| crate::sliders::can_move(i, dir.0)) {
            crate::sliders::move_by(i, dir.0);
        }
        s.focus = match (next, cur) {
            (Some(b), _) | (None, Some(b)) => Some(b.name),
            (None, None) => list.iter().find(|b| crate::screens::enabled(b)).map(|b| b.name),
        };
    }
    // A save list's Q / E, LB / RB: five rows, to its ends.
    let long = saves.is_some() && list.len() > crate::menus::SHOWN;
    if saves.is_some() {
        let up = act(s, Action::PrevPage);
        let dn = act(s, Action::NextPage);
        for (on, which, by) in [(up, "page back", -1), (dn, "page on", 1)] {
            if pressed(s, which, on) && long {
                s.cursor = false;
                if let Some(b) = s.focus.and_then(|n| jump(list, n, by * crate::menus::SHOWN as i32)) {
                    log_input(|| format!("menu: page to {}, frame {frame}", b.name));
                    s.focus = Some(b.name);
                }
            }
        }
        // Moved by a key: the row comes wholly into sight.
        if s.focus != was && !s.cursor {
            if let Some(n) = s.focus.and_then(|n| list.iter().position(|b| b.name == n)) {
                crate::menus::show(n);
                s.list_scroll = crate::menus::scroll();
            }
        }
    }
    if s.focus != was && was.is_some() && !items {
        crate::sound::play(crate::sound::HIGHLIGHT);
    }
    // An arrow of the Items page held with the mouse: on it, and while there
    // are rows that way.
    if !items {
        s.arrow = None;
    } else if let Some((by, at)) = s.arrow {
        if now >= at && s.mouse_at.and_then(items_arrow) == Some(by) && can_move(by, &item_rows) {
            crate::phone::move_selection(by);
            s.arrow = Some((by, now + NAV_REPEAT));
        }
    }
    if items && s.wheel != 0 && can_move(-s.wheel.signum(), &item_rows) {
        crate::phone::move_selection(-s.wheel.signum());
    }
    s.wheel = 0;
    if let (true, Some(at)) = (s.speed_drag && scr.is_some_and(|x| x.adjust), s.mouse_at) {
        crate::mouse_speed::drag_to(at.0);
    }
    let cur = s.focus.and_then(|n| list.iter().find(|b| b.name == n)).copied();
    let pages = scr.and_then(|x| x.pages);
    // E is Select except where it turns pages (the phone, the save lists).
    let shown = if pages.is_some() || saves.is_some() { Confirm::Enter } else { Confirm::E };
    let confirm = down(s, confirm_keys(shown), &[Button::A]);
    if pressed(s, "confirm", confirm) {
        s.cursor = false;
        // A cutscene: only while the game's skip arrow is up (no Next / Skip
        // when Leon takes the radio out, for one).
        let target = cur.filter(|_| !keys).or(scr.and_then(|x| x.next)).filter(|_| kind != Some(Kind::Story) || story_arrow);
        if let Some(b) = target {
            log_input(|| format!("menu: press {}, frame {frame}", b.name));
            match list.iter().position(|x| game_rows && x.name == b.name) {
                Some(_) if own_rows => {
                    if let Some(x) = scr {
                        crate::menus::choose(x, b.name);
                    }
                }
                _ if b.name == crate::achievements_ui::NAME => open_achievements(),
                _ if b.name == crate::settings_ui::NAME => open_recomp(h, s),
                // A slider of the port's: Left / Right only, as the game's.
                _ if b.name == crate::mouse_speed::NAME => {}
                // The phone's lists: chosen in the game itself (phone.rs).
                Some(row) => crate::phone::choose(row),
                None => {
                    if matches!(kind, Some(Kind::Radio | Kind::Story)) {
                        crate::sound::play(crate::sound::SELECT);
                    }
                    queue_press(s, frame, &b)
                }
            }
        }
    }
    // Back: Esc / Backspace / B, a right click; the phone also Tab / Y /
    // Start (they opened it).
    // Over the Items page (its actions, a dialog) Tab closes the phone: the
    // game only goes back a page at a time, so each page in turn.
    let phone_page = name.is_some_and(|n| n.starts_with("phone: "));
    let shut = phone_page && pages.is_none() && {
        let on = phone_closes(s);
        pressed(s, "shut", on)
    };
    if let (Some((page, f)), Some(n)) = (s.closing, name.filter(|_| phone_page)) {
        if frame > f + 120 {
            s.closing = None;
        } else if n != page && s.taps.is_empty() {
            if let Some(b) = scr.and_then(|x| x.back) {
                queue_press(s, frame, &b);
                s.closing = Some((n, frame));
            }
        }
    } else {
        s.closing = None;
    }
    if shut {
        if let Some(b) = scr.and_then(|x| x.back) {
            log_input(|| format!("menu: close the phone, frame {frame}"));
            queue_press(s, frame, &b);
            s.closing = name.map(|n| (n, frame));
        }
    }
    let back = down(s, &[K::Escape, K::Backspace], &[Button::B]) || pages.is_some() && phone_closes(s);
    let right_click = std::mem::take(&mut s.right_click);
    if pressed(s, "back", back) || right_click {
        if kind == Some(Kind::Title) {
            // The title: "Quit game?" (keys only; a right click never opens it).
            if !right_click {
                log_input(|| format!("menu: quit dialog, frame {frame}"));
                s.quit = Some(Quit { yes: false, open: true, since: now, leave: false });
                s.dialog_click = None;
                quit_dialog(h, s, frame, now);
                return;
            }
        } else if kind == Some(Kind::Story) && !story_arrow {
            // No skip arrow up: nothing to skip.
        } else if let Some(b) = scr.and_then(|x| x.back) {
            log_input(|| format!("menu: back {}, frame {frame}", b.name));
            if kind == Some(Kind::Radio) {
                crate::sound::play(crate::sound::BACK);
            }
            // The cutscene's arrow is one button: it sounds as Next does.
            if kind == Some(Kind::Story) {
                crate::sound::play(crate::sound::SELECT);
            }
            queue_press(s, frame, &b);
        }
    }
    if let Some((prev, next)) = pages {
        let back_page = act(s, Action::PrevPage);
        let fwd_page = act(s, Action::NextPage);
        for (on, which, b) in [(back_page, "page back", prev), (fwd_page, "page on", next)] {
            if pressed(s, which, on) {
                log_input(|| format!("menu: {}, frame {frame}", b.name));
                queue_press(s, frame, &b);
            }
        }
    }
    play_taps(h, c, s, frame);
    // The actions rail: what this screen has.
    let mut acts = Vec::new();
    let enabled = if items { item_rows.count } else { list.iter().filter(|b| crate::screens::enabled(b)).count() };
    match kind {
        Some(Kind::Menu) | Some(Kind::Title) => {
            if enabled >= 2 || map {
                acts.push(Act::Move(if items { "ud" } else if map { "udlr" } else { move_arms(list) }));
            }
            if pages.is_some() || long {
                acts.push(Act::Page);
            }
            if scr.is_some_and(|x| x.adjust) {
                acts.push(Act::Adjust);
            }
            if enabled > 0 && !keys {
                acts.push(if log { Act::Read } else { Act::Select(shown) });
            }
            if kind == Some(Kind::Title) {
                acts.push(Act::Quit);
            } else if note {
                acts.push(Act::Close);
            } else if scr.is_some_and(|x| x.back.is_some()) {
                acts.push(Act::Back);
            }
        }
        // The radio's keys are under its buttons (take.rs `radio`).
        Some(Kind::Radio | Kind::Take | Kind::CaseFull | Kind::Dead | Kind::Results | Kind::Round | Kind::Credits | Kind::Unlocked) => {}
        // A cutscene's row is built at present (gfx.rs, `story_row`), with
        // the game's skip arrow as it draws it.
        Some(Kind::Story) => {}
        None => {}
    }
    let mut ui = prompt_ui;
    let prompt = 0..ui.len();
    ui.extend(actions::rail(s.scheme, &acts, actions::BOTTOM));
    let notice_at = ui.len();
    ui.extend(notice::frame(now, pads(h)));
    let radio = kind == Some(Kind::Radio);
    let focus = if radio {
        s.mouse_at.filter(|_| s.cursor).and_then(|p| crate::take::radio_at(p, frame)).map(crate::take::radio_box)
    } else {
        cur.map(|b| b.rect)
    };
    crate::menus::built(scr, s.focus);
    show(h, s, ui, notice_at, if radio { UiFor::Radio } else { UiFor::Menu }, focus, prompt, pointer);
}

/// The page opens on the game's next step.
fn open_achievements() {
    crate::sound::play(crate::sound::SELECT);
    crate::achievements_ui::open();
}

/// The achievements page (mock approved 2026-12-19): no box, its rows do
/// nothing. Up / Down scroll a row, Q / E (the bumpers) five, the wheel and
/// the bar too; Esc, B or a right click goes back to Extras.
fn achievements_page(h: &mut Host, s: &mut State, frame: u64, now: f64, pointer: bool) {
    use crate::achievements_ui as page;
    s.hover = None;
    // A drag of the bar.
    if let (Some(grip), Some(at)) = (s.bar_grip, s.mouse_at) {
        page::scroll_to(page::dragged(at.1, grip));
    }
    let wheel = std::mem::take(&mut s.wheel);
    let dir = menu_dir(s).1;
    let fresh = dir != 0 && (0, dir) != s.nav_dir;
    let mut by = -wheel;
    if fresh || (dir != 0 && now >= s.nav_next) {
        s.nav_next = now + if fresh { NAV_DELAY } else { NAV_REPEAT };
        by = dir;
    }
    s.nav_dir = (0, dir);
    let back = act(s, Action::PrevPage);
    let on = act(s, Action::NextPage);
    let (back, on) = (pressed(s, "page back", back), pressed(s, "page on", on));
    if back || on {
        by = if on { page::SHOWN } else { -page::SHOWN };
    }
    if by != 0 && page::scroll_to(page::top() + by) {
        log_input(|| format!("menu: achievements from {}, frame {frame}", page::top() + 1));
        crate::sound::play(crate::sound::HIGHLIGHT);
    }
    let leave = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    if pressed(s, "back", leave) | std::mem::take(&mut s.right_click) {
        log_input(|| format!("menu: achievements closed, frame {frame}"));
        crate::sound::play(crate::sound::BACK);
        s.bar_grip = None;
        page::close();
    }
    let mut ui = actions::rail(s.scheme, &[Act::Scroll, Act::Page, Act::Back], actions::BOTTOM);
    let notice_at = ui.len();
    ui.extend(notice::frame(now, pads(h)));
    crate::menus::built(None, None);
    show(h, s, ui, notice_at, UiFor::Menu, None, 0..0, pointer);
}

/// The Recomp settings page's input.
#[derive(Default)]
struct Page {
    /// The row with the box.
    sel: Option<usize>,
    /// A click on it (outside the picture: -1).
    press: Option<(f32, f32)>,
    /// The slider's knob is held.
    drag: bool,
    /// Left / right as last pass, when it repeats, and one held through a
    /// move of the box: nothing until it is let go.
    way: i32,
    next: f64,
    spent: bool,
    /// When the slider last sounded.
    sounded: f64,
    /// A went down with the right stick's pointer up (the press hides it).
    pointed: bool,
    /// The left mouse button is down.
    left_down: bool,
    /// The right stick was chosen as a button: it doesn't move the pointer
    /// before it was at rest.
    stick_waits: bool,
    /// The Controls page: a press was used up (when): `quiet_page`.
    quiet: Option<f64>,
}

/// The slider sounds at most this often while it is held or dragged (s).
const SLIDER_SOUND: f64 = 0.15;

fn is_recomp(x: &Screen) -> bool {
    std::ptr::eq(x, &crate::screens::RECOMP) || std::ptr::eq(x, &crate::screens::PHONE_RECOMP)
}

/// The Controls page waits for a button.
fn waits(s: &State) -> bool {
    s.custom.as_ref().is_some_and(|p| p.waits())
}

/// Something went down while it does (its key, a click, a notch).
fn note_press(s: &mut State, b: Bind) {
    if waits(s) {
        s.fresh.push(b);
    }
}

/// One pass of the Controls page's input.
fn controls_step(s: &mut State, connected: bool, now: f64) -> customize::Did {
    let Some(mut page) = s.custom.take() else { return customize::Did::default() };
    let fresh = std::mem::take(&mut s.fresh);
    if page.waits() {
        let (other, moving) = (s.other_raw(), s.move_raw());
        let mut got: Vec<Got> = fresh.into_iter().map(Got::Button).collect();
        got.extend(page.trigger(s.lt, s.rt));
        got.extend(page.stick(other, moving));
        let gone = page.tab() == Set::Controller && !connected;
        if gone || page.late(now) {
            got.push(Got::Cancel);
        }
        let far = |(x, y): (f32, f32)| x.abs().max(y.abs());
        // (Misc1: on a Deck a thumb resting on a stick.)
        let buttons = match page.tab() {
            Set::Controller => s.pad.iter().filter(|b| !matches!(b, Button::Misc1 | Button::Guide)).count(),
            Set::Keyboard => s.keys.len() + s.mouse.len() + s.page.left_down as usize,
        };
        // One press per pass: the first that does something.
        let did = got.into_iter().map(|g| page.got(g, now)).find(|d| *d != customize::Did::default()).unwrap_or_default();
        page.held(buttons, s.lt.max(s.rt), far(other).max(far(moving)));
        // What the press would do elsewhere in the menus.
        (s.page.press, s.right_click, s.wheel, s.hover) = (None, false, 0, None);
        s.custom = Some(page);
        if did.spend {
            s.page.quiet = Some(now);
            spend_all(s);
        }
        return did;
    }
    quiet_page(s, now);
    // Up and down win over left and right.
    let (x, y) = menu_dir(s);
    s.page.spent = x != 0 && (s.page.spent || y != 0);
    let fresh = y != 0 && s.nav_dir != (0, y);
    let dy = if fresh || (y != 0 && now >= s.nav_next) {
        s.nav_next = now + if fresh { NAV_DELAY } else { NAV_REPEAT };
        y
    } else {
        0
    };
    s.nav_dir = (0, y);
    let x = if s.page.spent { 0 } else { x };
    let dx = if x != s.page.way { x } else { 0 };
    s.page.way = x;
    let asks = page.asks();
    let mut press = |name, keys: &[K], pad: &[Bind]| {
        let is = down(s, keys, &[]) || pad.iter().any(|&b| s.holds(b));
        pressed(s, name, is)
    };
    let b = Bind::Button;
    // (E: only in the question, where it says so; else it turns to a tab.)
    let confirm = press("confirm", confirm_keys(if asks { Confirm::E } else { Confirm::Enter }), &[b(Button::A)]);
    let backspace = press("controls: backspace", &[K::Backspace], &[]);
    // A Mac's "delete" clears, but it says No in the question.
    let clears = glyphs::mac_keys() && !asks;
    let clear = press("controls: clear", &[K::Delete], &[b(Button::X)]) | (backspace && clears);
    let default = press("controls: default", &[K::R], &[b(Button::Y)]);
    let on = press("page on", if asks { &[] } else { &[K::E] }, &[b(Button::RightShoulder)]);
    let to = press("page back", &[K::Q], &[b(Button::LeftShoulder)]);
    let back = press("back", &[K::Escape], &[b(Button::B)]) | (backspace && !clears);
    let pointed = std::mem::take(&mut s.page.pointed);
    // The controller's pointer clicks what it is on with A.
    let under = s.mouse_at.filter(|_| confirm && pointed);
    if under.is_some() {
        s.cursor = true;
    } else if dx != 0 || dy != 0 || confirm || clear || default || on || to {
        s.cursor = false;
    }
    let click = s.page.press.take().or(under);
    let ask = customize::Asks {
        x: dx,
        y: dy,
        confirm: confirm && under.is_none(),
        clear,
        default,
        tab: on as i32 - to as i32,
        back: back | std::mem::take(&mut s.right_click),
        wheel: -std::mem::take(&mut s.wheel),
        hover: s.hover.take(),
        pointer: s.mouse_at.filter(|_| s.cursor),
        click,
        pads: connected,
    };
    let did = page.input(&ask, now);
    s.custom = Some(page);
    if did.spend {
        s.page.quiet = Some(now);
        spend_all(s);
    }
    did
}

/// For this long after a press was used up, others that come while something is
/// still held belong to it. (Not for ever: a button that is stuck must not lock
/// the page.)
const QUIET: f64 = 0.5;

/// Buttons pressed together are one press on this page: what comes in the pass
/// in which one was used up, and until all are let go, does nothing until it is
/// let go itself (X with a new button would clear it at once).
fn quiet_page(s: &mut State, now: f64) {
    // (A stick that rests a little off its middle counts as let go.)
    let near = |(x, y): (f32, f32)| x.abs().max(y.abs()) < 0.4;
    s.stale_stick &= !near(s.stick);
    let Some(since) = s.page.quiet else { return };
    // (Misc1: on a Deck a thumb resting on a stick.)
    let buttons = !s.keys.is_empty() || !s.mouse.is_empty() || s.page.left_down || s.pad.iter().any(|b| !matches!(b, Button::Misc1 | Button::Guide));
    let held = buttons || s.lt.max(s.rt) > TRIGGER_OFF || !near(s.stick) || !near(s.rstick) || s.wheel != 0;
    spend_all(s);
    (s.page.press, s.right_click, s.wheel, s.hover) = (None, false, 0, None);
    s.page.pointed = false;
    if !held || now - since > QUIET {
        s.page.quiet = None;
    }
}

/// What is held does nothing until it is let go.
fn spend_all(s: &mut State) {
    s.all_stale();
    s.stale_stick = dead_zone(s.stick) != (0.0, 0.0);
    s.page.stick_waits = true;
    s.page.spent = true;
}

/// "Controls": every action's buttons (customize.rs).
fn controls_page(h: &mut Host, s: &mut State, frame: u64, now: f64, pointer: bool) {
    use crate::settings_ui as under;
    let phone = under::in_phone();
    let connected = pads(h) > 0 || actions::forced_device().is_some();
    let was = s.custom.as_ref().map(|p| p.waits());
    let did = controls_step(s, connected, now);
    if did.pressed {
        crate::sound::play(crate::sound::SELECT);
    } else if did.back {
        crate::sound::play(crate::sound::BACK);
    } else if did.moved {
        crate::sound::play(crate::sound::HIGHLIGHT);
    }
    if did.spend {
        log_input(|| format!("controls: {}, frame {frame}", match (was, waits(s)) {
            (_, true) => "press a button",
            (Some(true), _) => "stopped waiting",
            _ => "question",
        }));
    }
    // Start closes the phone, as on its other pages (not the phone's own
    // button: that is Default here).
    let start = down(s, &[], &[Button::Start]);
    let shut = pressed(s, "shut", start) && phone && !waits(s);
    if shut {
        log_input(|| format!("menu: controls closed with the phone, frame {frame}"));
        s.closing = Some((crate::screens::PHONE_RECOMP.name, frame));
        settings::write_now();
        s.custom = None;
        under::close();
        return;
    }
    if did.close {
        log_input(|| format!("menu: controls closed, frame {frame}"));
        settings::write_now();
        s.custom = None;
        under::set_controls(false);
        s.page.sel = Some(under::CONTROLS);
        spend_all(s);
        return recomp_show(h, s, now, pointer);
    }
    controls_show(h, s, now, pointer);
}

fn controls_show(h: &mut Host, s: &mut State, now: f64, pointer: bool) {
    let Some(page) = &s.custom else { return };
    crate::settings_ui::build_controls(page, now);
    let mut ui = actions::rail(s.scheme, &page.acts(), actions::BOTTOM);
    let notice_at = ui.len();
    ui.extend(notice::frame(now, pads(h)));
    crate::menus::built(None, None);
    show(h, s, ui, notice_at, UiFor::Menu, None, 0..0, pointer);
}

/// The page opens on the game's next step.
fn open_recomp(h: &Host, s: &State) {
    crate::sound::play(crate::sound::SELECT);
    let view = recomp_view(h);
    crate::settings_ui::build(&view, view.first(), s.scheme == Scheme::Controller, crate::settings_ui::in_phone());
    crate::settings_ui::open();
}

/// The settings as the page shows them now.
fn recomp_view(h: &Host) -> crate::settings_ui::View {
    crate::settings_ui::View::now(h.gfx.as_ref().is_some_and(|g| g.window.fullscreen()), actions::gaming_mode(), crate::gfx::auto_now())
}

/// A setting gets another value, used at once where it can be. False: it has
/// it already.
fn choose(h: &mut Host, key: Key, value: i32, now: f64) -> bool {
    if key == Key::FullScreen {
        // (`note_full_screen` keeps it, as for Alt+Enter.)
        let Some(g) = h.gfx.as_mut().filter(|g| g.window.fullscreen() != (value != 0)) else { return false };
        g.window.set_fullscreen(value != 0);
        return true;
    }
    if !settings::set(key, value, now) {
        return false;
    }
    match key {
        Key::Laser => crate::laser::choose(value),
        Key::Volume => h.audio.volume = value as u32,
        Key::FullScreen | Key::Graphics | Key::Sharpness => {}
    }
    true
}

/// The window went to full screen or back, however it was asked: the settings
/// keep it (not when a start option has it, nor in Gaming Mode).
fn note_full_screen(h: &Host, s: &mut State, now: f64) {
    let Some(full) = h.gfx.as_ref().map(|g| g.window.fullscreen()) else { return };
    if s.full.is_some_and(|was| was != full) && !actions::gaming_mode() {
        settings::set(Key::FullScreen, full as i32, now);
    }
    s.full = Some(full);
}

/// The Recomp settings page (mocks approved 2026-12-21). Up / Down move the
/// box, Left / Right change the row it is on, E (A) flips the switch and
/// presses Reset; the mouse works the parts themselves. Esc, B, a right click
/// or a click outside the rows goes back to Options.
fn recomp_page(h: &mut Host, s: &mut State, frame: u64, now: f64, pointer: bool) {
    use crate::settings_ui::{self as page, Part, CONTROLS, RESET, VOLUME};
    if page::choosing() {
        return controls_page(h, s, frame, now, pointer);
    }
    let phone = page::in_phone();
    let view = recomp_view(h);
    if !s.page.sel.is_some_and(|r| view.enabled(r)) {
        s.page.sel = view.first();
        s.page.spent = true;
    }
    let was = s.page.sel;
    let (mut leave, mut reset, mut controls) = (false, false, false);
    // A row to another value, and whether that was a press (not held on).
    let mut to: Option<(usize, i32, bool)> = None;
    // The pointer over a row that can be changed (only while it moves).
    if let Some(r) = s.hover.take().filter(|_| !s.page.drag).and_then(|p| page::row_at(p, phone)).filter(|&r| view.enabled(r)) {
        s.page.sel = Some(r);
    }
    // Up and down win over left and right, and moving never changes a value.
    let (x, y) = menu_dir(s);
    s.page.spent = x != 0 && (s.page.spent || y != 0 || s.page.sel != was);
    let fresh = y != 0 && s.nav_dir != (0, y);
    if fresh || (y != 0 && now >= s.nav_next) {
        s.nav_next = now + if fresh { NAV_DELAY } else { NAV_REPEAT };
        s.cursor = false;
        if let Some(r) = s.page.sel.and_then(|r| view.next(r, y)) {
            s.page.sel = Some(r);
        }
    }
    s.nav_dir = (0, y);
    let x = if s.page.spent { 0 } else { x };
    let fresh = x != 0 && x != s.page.way;
    s.page.way = x;
    if let Some(r) = s.page.sel.filter(|&r| fresh || (x != 0 && r == VOLUME && now >= s.page.next)) {
        s.page.next = now + if fresh { NAV_DELAY } else { NAV_REPEAT };
        s.cursor = false;
        if r < CONTROLS {
            to = Some((r, view.stepped(r, x), fresh));
        } else if let Some(r) = view.beside(r, x) {
            s.page.sel = Some(r);
        }
    }
    let notches = std::mem::take(&mut s.wheel);
    if let Some(r) = s.mouse_at.filter(|_| notches != 0 && s.cursor).and_then(|p| page::row_at(p, phone)).filter(|&r| r != 0 && r < CONTROLS && view.enabled(r)) {
        s.page.sel = Some(r);
        to = Some((r, view.stepped(r, notches), true));
    }
    // A click; the controller's pointer clicks what it is on with A.
    let confirm = down(s, confirm_keys(Confirm::E), &[Button::A]);
    let confirm = pressed(s, "confirm", confirm);
    let pointed = std::mem::take(&mut s.page.pointed);
    let under = s.mouse_at.filter(|_| confirm && pointed).filter(|&p| page::row_at(p, phone).is_some_and(|r| page::part_at(r, p, phone).is_some()));
    if under.is_some() {
        s.cursor = true;
    }
    if let Some(p) = s.page.press.take().or(under) {
        match page::row_at(p, phone) {
            None => leave = true,
            Some(r) if !view.enabled(r) => {}
            Some(r) => {
                s.page.sel = Some(r);
                match page::part_at(r, p, phone) {
                    Some(Part::Arrow(n)) => to = Some((r, view.stepped(r, n), true)),
                    Some(Part::Side(v)) if v != view.values[r] => to = Some((r, v, true)),
                    Some(Part::Track) if under.is_some() => to = Some((r, page::volume_at(p.0, phone), true)),
                    Some(Part::Track) => s.page.drag = true,
                    Some(Part::Button) if r == CONTROLS => controls = true,
                    Some(Part::Button) => reset = true,
                    _ => {}
                }
            }
        }
    } else if confirm {
        s.cursor = false;
        match s.page.sel {
            Some(0) => to = Some((0, 1 - view.values[0], true)),
            Some(CONTROLS) => controls = true,
            Some(RESET) => reset = true,
            _ => {}
        }
    }
    if let Some(p) = s.mouse_at.filter(|_| s.page.drag) {
        s.page.sel = Some(VOLUME);
        to = Some((VOLUME, page::volume_at(p.0, phone), false));
    }
    if controls {
        log_input(|| format!("menu: controls opened, frame {frame}"));
        crate::sound::play(crate::sound::SELECT);
        page::set_controls(true);
        s.custom = Some(customize::Page::new(s.scheme, phone));
        s.fresh.clear();
        s.page.quiet = Some(now);
        spend_all(s);
        return controls_show(h, s, now, pointer);
    }
    if s.page.sel != was {
        crate::sound::play(crate::sound::HIGHLIGHT);
    }
    if reset {
        log_input(|| format!("menu: settings back to their defaults, frame {frame}"));
        crate::sound::play(crate::sound::SELECT);
        for (r, key) in settings::KEYS.into_iter().enumerate() {
            if view.resets(r) {
                choose(h, key, key.default(), now);
            }
        }
        s.page.sel = view.first();
        s.page.spent = true;
    } else if let Some((r, v, press)) = to {
        if v != view.values[r] && choose(h, settings::KEYS[r], v, now) {
            log_input(|| format!("menu: {:?} {v}, frame {frame}", settings::KEYS[r]));
            if r == 0 {
                crate::sound::play(crate::sound::SELECT);
            } else if r != VOLUME || press || now - s.page.sounded >= SLIDER_SOUND {
                s.page.sounded = now;
                crate::sound::play(crate::sound::HIGHLIGHT);
            }
        }
    }
    // Tab (Y, Start) closes the phone, as on the game's own Settings.
    let shut = phone && {
        let on = phone_closes(s);
        pressed(s, "shut", on)
    };
    let back = down(s, &[K::Escape, K::Backspace], &[Button::B]);
    leave |= pressed(s, "back", back) | std::mem::take(&mut s.right_click);
    if leave || shut {
        log_input(|| format!("menu: recomp settings closed, frame {frame}"));
        if shut {
            s.closing = Some((crate::screens::PHONE_RECOMP.name, frame));
        } else {
            crate::sound::play(crate::sound::BACK);
        }
        settings::write_now();
        page::close();
    }
    recomp_show(h, s, now, pointer);
}

/// The page as it is now, and its rail.
fn recomp_show(h: &mut Host, s: &mut State, now: f64, pointer: bool) {
    use crate::settings_ui::{self as page, CONTROLS};
    let phone = page::in_phone();
    let view = recomp_view(h);
    if !s.page.sel.is_some_and(|r| view.enabled(r)) {
        s.page.sel = view.first();
    }
    let sel = s.page.sel;
    page::build(&view, sel, s.scheme == Scheme::Controller, phone);
    let mut acts = Vec::new();
    if view.several() {
        let both = sel.is_some_and(|r| view.beside(r, 1).or(view.beside(r, -1)).is_some());
        acts.push(Act::Move(if both { "udlr" } else { "ud" }));
    }
    if sel.is_some_and(|r| r < CONTROLS) {
        acts.push(Act::Adjust);
    }
    if sel.is_some_and(|r| r == 0 || r >= CONTROLS) {
        acts.push(Act::Select(Confirm::E));
    }
    acts.push(Act::Back);
    let mut ui = actions::rail(s.scheme, &acts, actions::BOTTOM);
    let notice_at = ui.len();
    ui.extend(notice::frame(now, pads(h)));
    crate::menus::built(None, None);
    show(h, s, ui, notice_at, UiFor::Menu, None, 0..0, pointer);
}

/// The "Quit game?" dialog over the title (mock 3): its keys and drawing.
fn quit_dialog(h: &mut Host, s: &mut State, frame: u64, now: f64) {
    let Some(q) = s.quit.as_mut() else { return };
    let fade = ((now - q.since) / QUIT_FADE).clamp(0.0, 1.0) as f32;
    let a = if q.open { fade } else { 1.0 - fade };
    if !q.open && fade >= 1.0 {
        if q.leave {
            if let Some(g) = h.gfx.as_mut() {
                g.window.quit = true;
            }
        }
        s.quit = None;
        s.taps.clear();
        menu_ui_only(h, s, now);
        return;
    }
    let mut choose: Option<bool> = None;
    if q.open {
        // Left / right move the box (a press each: no repeats).
        let dir = menu_dir(s);
        let q = s.quit.as_mut().unwrap();
        let before = q.yes;
        if dir.0 != 0 && dir.0 != s.nav_dir.0 {
            q.yes = dir.0 < 0;
            s.cursor = false;
        }
        s.nav_dir = dir;
        // The mouse takes the box only when it moves over a button.
        if let Some(p) = s.hover.take() {
            if inside(QUIT_YES, p) {
                q.yes = true;
            } else if inside(QUIT_NO, p) {
                q.yes = false;
            }
        }
        if let Some(p) = s.dialog_click.take() {
            if inside(QUIT_YES, p) {
                choose = Some(true);
            } else if inside(QUIT_NO, p) {
                choose = Some(false);
            }
        }
        let yes = q.yes;
        if yes != before {
            crate::sound::play(crate::sound::HIGHLIGHT);
        }
        let confirm = down(s, confirm_keys(Confirm::E), &[Button::A]);
        if pressed(s, "confirm", confirm) {
            choose = Some(yes);
        }
        let back = down(s, &[K::Escape, K::Backspace], &[Button::B]);
        if pressed(s, "back", back) || std::mem::take(&mut s.right_click) {
            choose = Some(false);
        }
    }
    match choose {
        Some(true) => {
            log_input(|| format!("menu: quit (Yes), frame {frame}"));
            crate::sound::play(crate::sound::SELECT);
            let q = s.quit.as_mut().unwrap();
            q.open = false;
            q.since = now;
            q.leave = true;
        }
        Some(false) => {
            log_input(|| format!("menu: quit dialog closed (No), frame {frame}"));
            crate::sound::play(crate::sound::BACK);
            let q = s.quit.as_mut().unwrap();
            q.open = false;
            q.since = now;
        }
        None => {}
    }
    let q = s.quit.as_ref().unwrap();
    let mut ui = Vec::new();
    ui.push(Ui::Rect([0.0, 0.0, 480.0, 320.0], rgba(INK, 0.66 * a)));
    let [x, y, w, hh] = QUIT_PANEL;
    ui.push(Ui::Rect(QUIT_PANEL, rgba(INK, 0.95 * a)));
    for r in [[x, y, w, 0.8], [x, y + hh - 0.8, w, 0.8], [x, y, 0.8, hh], [x + w - 0.8, y, 0.8, hh]] {
        ui.push(Ui::Rect(r, rgba(ACCENT, 0.9 * a)));
    }
    // Corner tabs.
    for (cx, cy, sx, sy) in [(x, y, 1.0, 1.0), (x + w, y, -1.0, 1.0), (x, y + hh, 1.0, -1.0), (x + w, y + hh, -1.0, -1.0)] {
        let hx = if sx > 0.0 { cx } else { cx - 8.0 };
        let hy = if sy > 0.0 { cy } else { cy - 2.0 };
        ui.push(Ui::Rect([hx, hy, 8.0, 2.0], rgba(ACCENT_HI, a)));
        let vx = if sx > 0.0 { cx } else { cx - 2.0 };
        let vy = if sy > 0.0 { cy } else { cy - 5.0 };
        ui.push(Ui::Rect([vx, vy, 2.0, 5.0], rgba(ACCENT_HI, a)));
    }
    let centred = |ui: &mut Vec<Ui>, text: &str, cy: f32, size: f32, col: [f32; 3]| {
        let lw = crate::gfx::label_width(text, size);
        ui.push(Ui::Label((240.0 - lw / 2.0, cy), text.into(), size, rgba(col, a)));
    };
    centred(&mut ui, Word::QuitTitle.text(), y + 16.0, 16.0, ACCENT_HI);
    ui.push(Ui::Rect([x + 14.0, y + 27.0, w - 28.0, 0.8], rgba(ACCENT_HI, 0.5 * a)));
    centred(&mut ui, Word::QuitQuestion.text(), y + 46.0, 22.0, WHITE);
    for (r, text) in [(QUIT_YES, Word::Yes.text()), (QUIT_NO, Word::No.text())] {
        ui.push(Ui::Rect(r, rgba(BODY, 0.9 * a)));
        for e in [[r[0], r[1], r[2], 0.8], [r[0], r[1] + r[3] - 0.8, r[2], 0.8], [r[0], r[1], 0.8, r[3]], [r[0] + r[2] - 0.8, r[1], 0.8, r[3]]] {
            ui.push(Ui::Rect(e, rgba(ACCENT, 0.85 * a)));
        }
        let lw = crate::gfx::label_width(text, 18.0);
        ui.push(Ui::Label((r[0] + r[2] / 2.0 - lw / 2.0, r[1] + r[3] / 2.0), text.into(), 18.0, rgba(WHITE, a)));
    }
    let acts = [Act::Move("lr"), Act::Select(Confirm::E), Act::Back];
    ui.extend(actions::rail(s.scheme, &acts, actions::BOTTOM).into_iter().map(|u| u.faded(a)));
    let focus = (a > 0.5).then_some(if q.yes { QUIT_YES } else { QUIT_NO });
    let notice_at = ui.len();
    ui.extend(notice::frame(now, pads(h)));
    show(h, s, ui, notice_at, UiFor::Menu, focus, 0..0, true);
}

/// The frame the dialog closed on: the notice alone until the next pass
/// draws the title's rail and box again.
fn menu_ui_only(h: &mut Host, s: &State, now: f64) {
    let ui = notice::frame(now, pads(h));
    show(h, s, ui, 0, UiFor::Menu, None, 0..0, true);
}

fn pads(h: &Host) -> usize {
    h.gfx.as_ref().map_or(0, |g| g.window.pad_count())
}

/// Gameplay's own drawing: the game's "?" and its prompt in the top left
/// corner, the interact prompt, the controls picture and the notice.
fn gameplay_ui(h: &mut Host, s: &mut State, frame: u64) {
    let now = h.ui.now();
    hud::set_mode(hud::Mode::Gameplay);
    let mut ui = Vec::new();
    // The notice's icon is drawn in the same corner: the "?" gives way to it
    // (gone by half its fade), its key stays.
    let help_a = (1.0 - 2.0 * notice::icon_shown(now)).max(0.0);
    // (No key for the picture: no "?" either.)
    let key = glyphs::action(s.scheme, Action::Picture);
    if help_a > 0.0 && key.is_some() {
        ui.push(Ui::Icon(HELP_ICON, HELP_CELL, rgba(WHITE, 0.8 * help_a)));
    }
    if let Some(key) = key {
        let x = HELP_PROMPT_AT.0.max(2.0 + key.w(actions::PROMPT) / 2.0);
        key.draw(&mut ui, (x, HELP_PROMPT_AT.1), actions::PROMPT);
    }
    // Interact (mock 7): the game's icon centred low with "label [key]"
    // under it; the game's right-edge icon is hidden meanwhile (hud.rs).
    // Only while the game names the action: when it stops (the action used,
    // walked away) the signal still holds for a few frames with no id, and
    // the prompt fades out as it was (label, layout).
    let id = crate::action::id();
    let offered = (gamestate::action(frame) && id != 0)
        .then(|| crate::interact::look(id).unwrap_or(crate::interact::Look { cell: hud::action_cell().unwrap_or((1, 0)), label: None, urgent: false }));
    hud::set_action_prompt(offered.is_some());
    // The game's in-level message ("The door appears to be locked...") sits
    // where the prompt is: no prompt while it is up (also dropped at draw
    // time, gfx.rs, as this pass lags the game's draw), then it fades in.
    let message = gamestate::message_up(frame);
    // E / A did the action: the prompt fades out from the press while the
    // game still offers the same one. It may come back: the game offered
    // something else, opened its message (a locked door: the prompt returns
    // when the message closes), or still offers the same action after
    // USED_HOLD frames (nothing happened).
    if let Some((uid, f)) = s.used {
        if offered.is_none() || id != uid || message || frame > f + USED_HOLD {
            s.used = None;
        }
    }
    let offered = offered.filter(|_| s.used.is_none());
    // The controls picture (F1) is drawn over the running game: the prompt
    // would show faintly through its dim. Gone at once while it is up (as on
    // the phone), fading in afresh when it closes with the action offered.
    // The same pass toggles F1 before this, so the first picture frame has
    // no prompt.
    // The take screen's buttons fade out at the same place.
    let hidden = message || controls::shown() || crate::take::visible() || crate::casefull::visible();
    let scheme = s.scheme;
    let mut fade = INTERACT.lock().unwrap();
    let start = ui.len();
    ui.extend(fade.frame(now, offered, hidden, glyphs::action(scheme, Action::Interact).as_ref()));
    let prompt = start..ui.len();
    ui.extend(controls::frame(now, s.scheme));
    let notice_at = ui.len();
    ui.extend(notice::frame(now, pads(h)));
    drop(fade);
    show(h, s, ui, notice_at, UiFor::Gameplay, None, prompt, false);
}

/// Frames the prompt stays faded out after E / A while the game still offers
/// the same action (0.5 s; the ladder's climb started 5 frames after E).
const USED_HOLD: u64 = 30;

/// The centred interact prompt's fades (interact.rs).
static INTERACT: Mutex<crate::interact::Fade> = Mutex::new(crate::interact::Fade::new());

/// A mouse button goes down or up. True: it went down just now.
fn mouse_button(s: &mut State, m: Mouse, is_down: bool, in_game: bool, now: f64) -> bool {
    let fresh = is_down && !s.mouse.contains(&m);
    if fresh {
        went_down(s, Bind::Mouse(m), in_game, now);
    }
    if is_down {
        s.mouse.insert(m);
    } else {
        s.mouse.remove(&m);
    }
    fresh
}

/// Window events and scripted input: called by the run loop on every pass.
pub fn pump(h: &mut Host, c: &mut Cpu, mut events: Vec<Input>) {
    let mut guard = STATE.lock().unwrap();
    let s = guard.get_or_insert_with(State::default);
    let frame = h.gfx.as_ref().map_or(0, |g| g.frames);
    let now = h.ui.now();
    crate::ctl::pump(h, frame);
    bindings::test_change(frame);
    let in_game = gamestate::in_gameplay(frame) && !crate::take::up(frame) && !crate::casefull::up(frame) && !crate::dead::up(frame) && !crate::results::up(frame) && !crate::round::up(frame);
    let captured = h.gfx.as_ref().is_some_and(|g| g.window.relative());
    s.keys_before = s.keys.clone();
    s.pad_before = s.pad.clone();
    s.mouse_before = s.mouse.clone();
    (s.lt_before, s.rt_before) = (s.lt > 0.5, s.rt > 0.5);
    s.notch = 0;
    if h.gfx.is_some() {
        events.extend(due_script(h, frame));
    }
    for e in events {
        match e {
            Input::Key(k, true, _) => {
                INPUT_LOG.lock().unwrap().keys += 1;
                notice::used(Scheme::Keyboard, now);
                log_input(|| format!("key {} down, frame {frame}", k.name()));
                s.cursor = false;
                if !s.keys.contains(&k) {
                    note_press(s, Bind::Key(k));
                }
                went_down(s, Bind::Key(k), in_game, now);
                s.keys.insert(k);
            }
            Input::Key(k, false, _) => {
                s.keys.remove(&k);
            }
            Input::Pad(b, true) => {
                INPUT_LOG.lock().unwrap().buttons += 1;
                s.page.pointed = b == Button::A && s.cursor && s.by_stick;
                s.cursor = false;
                notice::used(Scheme::Controller, now);
                log_input(|| format!("controller {b:?} down, frame {frame}"));
                note_press(s, Bind::Button(printed(b)));
                went_down(s, Bind::Button(printed(b)), in_game, now);
                s.pad.insert(b);
            }
            Input::Pad(b, false) => {
                s.pad.remove(&b);
            }
            Input::Axis(a, v) => {
                let f = (v as f32 / 32767.0).abs();
                let trigger = matches!(a, Axis::TriggerLeft | Axis::TriggerRight);
                if (trigger && f > 0.5) || (!trigger && f > DEAD_ZONE) {
                    notice::used(Scheme::Controller, now);
                }
                // The left stick hides the pointer, as the D-pad (the right
                // one moves it).
                if f > DEAD_ZONE && !matches!(a, Axis::RightX | Axis::RightY) {
                    s.cursor = false;
                }
                let was = (s.lt > 0.5, s.rt > 0.5);
                axis(s, a, v);
                let left = bindings::now().controller.stick() == Stick::Left;
                if matches!(a, Axis::LeftX | Axis::LeftY) == left && !trigger && s.flick.sample(s.move_raw(), DEAD_ZONE, now) {
                    s.turn = true;
                }
                let mut fresh = other_stick(s);
                fresh.extend((s.lt > 0.5 && !was.0 && !s.stale_lt).then_some(Bind::LeftTrigger));
                fresh.extend((s.rt > 0.5 && !was.1 && !s.stale_rt).then_some(Bind::RightTrigger));
                for b in fresh {
                    went_down(s, b, in_game, now);
                }
            }
            Input::RightMouse(d) => {
                // A click is the button going down, not still down.
                let fresh = mouse_button(s, Mouse::Right, d, in_game, now);
                if fresh && !in_game {
                    s.right_click = true;
                    note_press(s, Bind::Mouse(Mouse::Right));
                }
                notice::used(Scheme::Keyboard, now);
            }
            Input::MouseButton(m, d) => {
                log_input(|| format!("mouse {m:?} {}, frame {frame}", if d { "down" } else { "up" }));
                if mouse_button(s, m, d, in_game, now) {
                    note_press(s, Bind::Mouse(m));
                }
                notice::used(Scheme::Keyboard, now);
            }
            Input::Hover(x, y) => {
                // The port's own cursor move (right stick) is not the user's.
                if s.warped.take().is_some_and(|w| (w.0 - x).abs() < 1.5 && (w.1 - y).abs() < 1.5) {
                    continue;
                }
                // Captured, or the moves of letting the mouse go.
                if captured {
                    continue;
                }
                if let Some((t, (cx, cy))) = s.freed {
                    if now - t < 0.1 || ((x - cx).abs() < 3.0 && (y - cy).abs() < 3.0) {
                        continue;
                    }
                    s.freed = None;
                }
                s.by_stick = false;
                s.moved = now;
                s.hover = touch::window_to_landscape(h, x, y);
                s.mouse_at = s.hover;
                s.cursor = true;
            }
            Input::MouseDelta(x, y) => {
                s.mouse_delta.0 += x;
                s.mouse_delta.1 += y;
            }
            Input::Swipe(x, y) => {
                s.swipe.0 += x;
                s.swipe.1 += y;
                notice::used(Scheme::Controller, now);
            }
            Input::Wheel(n) => {
                notice::used(Scheme::Keyboard, now);
                s.wheel += n;
                s.notch = n.signum();
                note_press(s, if n > 0 { Bind::WheelUp } else { Bind::WheelDown });
                went_down(s, if n > 0 { Bind::WheelUp } else { Bind::WheelDown }, in_game, now);
            }
            Input::Mouse(p, x, y) => {
                notice::used(Scheme::Keyboard, now);
                let at = touch::window_to_landscape(h, x, y);
                if p == 3 || p == 0 && in_game {
                    mouse_button(s, Mouse::Left, p == 0, in_game, now);
                }
                if p == 0 {
                    note_press(s, Bind::Mouse(Mouse::Left));
                }
                s.page.left_down = p != 3 && (p == 0 || s.page.left_down);
                if !in_game && !captured {
                    // (Letting go is no move: the page a click opened keeps
                    // its box on the first row.)
                    if p != 3 {
                        s.hover = at;
                    }
                    s.mouse_at = at;
                    s.cursor = true;
                    s.by_stick = false;
                    s.moved = now;
                }
                // A touch the game has always ends, whatever is up by then: a
                // click that closed a screen on its press never did, and the
                // next one was lost (the take screen's X, the phone,
                // 2026-12-14).
                let saves = gamestate::screen(frame).filter(|x| crate::menus::is_saves(x));
                if let (Some(t), Some(a), None) = (saves, at, &s.quit) {
                    if !in_game && list_mouse(s, t, p, a, frame) {
                        continue;
                    }
                }
                // The port's achievements page: only its scroll bar takes
                // presses, the game's hidden rows under it none.
                if p != 3 && s.quit.is_none() && gamestate::screen(frame).is_some_and(|x| std::ptr::eq(x, &crate::screens::ACHIEVEMENTS)) {
                    use crate::achievements_ui as page;
                    if p == 0 {
                        match at.and_then(page::bar_at) {
                            Some(page::Bar::Thumb(grip)) => s.bar_grip = Some(grip),
                            Some(page::Bar::Page(by)) => {
                                page::scroll_to(page::top() + by);
                            }
                            None => {}
                        }
                    }
                    continue;
                }
                // The port's settings page takes them all (the game's rows
                // under it none).
                if p != 3 && s.quit.is_none() && gamestate::screen(frame).is_some_and(is_recomp) {
                    if p == 0 {
                        s.page.press = Some(at.unwrap_or((-1.0, -1.0)));
                    }
                    continue;
                }
                // The Story scores: the game would select an empty row too and
                // leave it red (2026-12-16), so it gets no touch on the list.
                if !in_game && s.quit.is_none() && p == 0 {
                    if let (Some(x), Some(a)) = (gamestate::screen(frame), at) {
                        if std::ptr::eq(x, &crate::screens::STORY_SCORES) && a.0 >= 62.0 {
                            if let Some(b) = crate::menus::buttons(x).unwrap_or_default().iter().find(|b| inside(b.rect, a)) {
                                log_input(|| format!("menu: click {}, frame {frame}", b.name));
                                crate::menus::choose(x, b.name);
                            }
                            continue;
                        }
                    }
                }
                if p == 3 {
                    s.mouse_fire = false;
                    s.arrow = None;
                    s.bar_grip = None;
                    s.speed_drag = false;
                    s.page.drag = false;
                    if let Some(p) = &mut s.custom {
                        p.let_go();
                    }
                    if let (Some(d), Some(a)) = (s.row_press.take(), at) {
                        if (d.0 - a.0).abs() < 6.0 && (d.1 - a.1).abs() < 6.0 && gamestate::screen(frame).is_some_and(crate::phone::is_list_screen) {
                            log_input(|| format!("menu: click the selected item, frame {frame}"));
                            crate::phone::choose(0);
                        }
                    }
                    touch::mouse(h, c, p, x, y);
                    continue;
                }
                let screen = gamestate::screen(frame);
                let is = |t: &Screen| screen.is_some_and(|x| std::ptr::eq(x, t));
                // Left click while aiming (or with the knife out): fire /
                // slash.
                if p == 0 && mouse_aiming(s) && in_game && bindings::now().keyboard.has(Action::Fire, Bind::Mouse(Mouse::Left)) {
                    s.mouse_fire = true;
                } else if s.mouse_fire {
                } else if in_game || (captured && crate::take::hud_frame(frame)) {
                    // Captured (no pointer): a click doesn't touch the HUD.
                } else if s.quit.is_some() {
                    // The quit dialog takes the clicks (the title under it doesn't).
                    if p == 0 {
                        s.dialog_click = touch::window_to_landscape(h, x, y);
                    }
                } else if is(&crate::screens::TAKE) || is(&crate::screens::CASE_FULL) || is(&crate::screens::DEAD) || is(&crate::screens::RESULTS) {
                    // Only the port's buttons take clicks there.
                    if p == 0 {
                        s.low_click = at;
                    }
                } else if screen.is_some_and(|x| x.kind == Kind::Round) {
                    // The port's buttons and rows; the game gets the touches
                    // on its scrolling list only.
                    let list = crate::round::view(h, frame).and_then(|v| v.touch);
                    if p != 0 || at.zip(list).is_some_and(|(a, r)| inside(r, a)) {
                        touch::mouse(h, c, p, x, y);
                    } else {
                        s.low_click = at;
                    }
                } else if let Some(b) = screen.filter(|_| p == 0).and_then(|x| bar_button(x)) {
                    // Credits, the unlock notices: the bar's one entry.
                    if at.is_some_and(|a| bar_rect(screen, s.scheme).is_some_and(|r| inside(r, a))) {
                        log_input(|| format!("menu: click {}, frame {frame}", b.name));
                        queue_hold(s, frame, &b, 6);
                    }
                } else if p == 0 && !at.is_some_and(|a| inside([0.0, 0.0, 480.0, 320.0], a)) {
                    // On the black bars.
                } else if p == 0 && is(&crate::screens::EXTRAS) && at.is_some_and(|a| crate::screens::EXTRAS.buttons.iter().any(|b| b.name == crate::achievements_ui::NAME && inside(b.rect, a))) {
                    log_input(|| format!("menu: click {}, frame {frame}", crate::achievements_ui::NAME));
                    open_achievements();
                } else if p == 0 && at.is_some_and(|a| (is(&crate::screens::OPTIONS) && inside(crate::settings_ui::TITLE_ENTRY, a)) || (is(&crate::screens::PHONE_OPTIONS) && inside(crate::settings_ui::PHONE_ENTRY, a))) {
                    log_input(|| format!("menu: click {}, frame {frame}", crate::settings_ui::NAME));
                    open_recomp(h, s);
                } else if let Some(i) = at.filter(|_| p == 0 && is(&crate::screens::RADIO)).and_then(|a| crate::take::radio_at(a, frame)) {
                    let r = &crate::screens::RADIO;
                    if let Some(b) = if i == crate::take::SKIP { r.back } else { r.next } {
                        log_input(|| format!("menu: click {}, frame {frame}", b.name));
                        crate::sound::play(if i == crate::take::SKIP { crate::sound::BACK } else { crate::sound::SELECT });
                        queue_press(s, frame, &b);
                    }
                } else if p == 0 && is(&crate::screens::STORY) && crate::qte::skip_arrow(h) && at.zip(crate::screens::STORY.next).is_some_and(|(a, b)| inside(b.rect, a)) {
                    // The game's skip arrow, clicked: the game takes the
                    // touch, the port gives the sound.
                    log_input(|| format!("menu: click skip, frame {frame}"));
                    crate::sound::play(crate::sound::SELECT);
                    touch::mouse(h, c, p, x, y);
                } else if let Some(track) = at.filter(|_| p == 0 && (is(&crate::screens::SETTINGS) || is(&crate::screens::PHONE_SETTINGS))).and_then(crate::mouse_speed::at) {
                    // The port's slider: the knob goes to the press and
                    // follows the mouse until it is let go.
                    s.speed_drag = track;
                } else if let Some(b) = screen.filter(|_| p == 0 && (is(&crate::screens::SETTINGS) || is(&crate::screens::PHONE_SETTINGS))).and_then(|t| {
                    let a = at.filter(|a| a.0 < 300.0)?;
                    t.buttons.iter().find(|b| b.press.is_some_and(|q| q.0 > 300.0) && inside(b.rect, a))
                }) {
                    // On the name of Invert Y-Axis / Mirror Controls: the
                    // game only takes the value.
                    log_input(|| format!("menu: click {}, frame {frame}", b.name));
                    queue_press(s, frame, b);
                } else if let Some(by) = at.filter(|_| p == 0 && (is(&crate::screens::PHONE_MAP) || is(&crate::screens::PHONE_NOTE))).and_then(|a| crate::pda::click(h, frame, a)) {
                    // The Map's + / - and a note's arrows; 0: nothing there.
                    log_input(|| format!("menu: click {by:+}, frame {frame}"));
                    if by != 0 {
                        crate::pda::turn(by);
                    }
                } else if let Some(by) = at.filter(|_| p == 0 && screen.is_some_and(crate::phone::is_list_screen)).and_then(items_arrow) {
                    // A row up / down, and again while held (`menus`).
                    log_input(|| format!("menu: items arrow {}, frame {frame}", if by > 0 { "down" } else { "up" }));
                    crate::phone::move_selection(by);
                    s.arrow = Some((by, now + NAV_DELAY));
                } else if p == 0 && screen.zip(at).is_some_and(|(x, a)| on_selected_item(x, a)) {
                    // A click on the row selected already opens its actions
                    // (as it ends: it may be a drag of the list).
                    s.row_press = at;
                    touch::mouse(h, c, p, x, y);
                } else if p == 0 && phone_click(touch::window_to_landscape(h, x, y), frame) {
                    // Taken (the phone's lists).
                } else {
                    touch::mouse(h, c, p, x, y);
                }
            }
            Input::Leave => {
                if !captured {
                    s.cursor = false;
                }
            }
            Input::Focus(on) => {
                log_input(|| format!("window {} the keyboard focus, frame {frame}", if on { "got" } else { "lost" }));
                s.unfocused = !on;
                s.toggle.off();
                if !on {
                    s.cursor = false;
                    s.page.drag = false;
                    s.page.left_down = false;
                    if let Some(p) = &mut s.custom {
                        p.let_go();
                        p.got(Got::Cancel, now);
                    }
                    // Nothing stays held while another window has the keys.
                    s.keys.clear();
                    s.pad.clear();
                    s.mouse.clear();
                    s.other = [false; 4];
                    s.mouse_fire = false;
                    s.stick = (0.0, 0.0);
                    s.rstick = (0.0, 0.0);
                    s.lt = 0.0;
                    s.rt = 0.0;
                    s.taps.clear();
                    // The pad's finger lifts at its centre (no quick turn).
                    if touch::is_down(h, STICK) {
                        touch::finger_at(h, c, STICK, 1, STICK_CENTRE.0, STICK_CENTRE.1);
                    }
                    touch::lift_all(h, c);
                    if let Some(g) = h.gfx.as_mut() {
                        g.window.set_relative(false);
                    }
                    // In gameplay: the phone, so the game waits.
                    if in_game {
                        s.pause = true;
                    }
                }
            }
            Input::PadPlugged(false) => {
                if s.toggle.on(Set::Controller) {
                    s.toggle.off();
                }
                notice::disconnected(pads(h), now);
                if let Some(p) = s.custom.as_mut().filter(|p| p.tab() == Set::Controller) {
                    p.got(Got::Cancel, now);
                }
                s.pad.clear();
                s.stick = (0.0, 0.0);
                s.rstick = (0.0, 0.0);
                s.other = [false; 4];
                s.lt = 0.0;
                s.rt = 0.0;
            }
            _ => {}
        }
        if c.halt != 0 {
            return;
        }
    }
    s.scheme = notice::scheme(pads(h));
    touch::pump_script(h, c);
    if c.halt != 0 || h.gfx.is_none() {
        return;
    }
    s.stale_keys.retain(|k| s.keys.contains(k));
    s.stale_pad.retain(|b| s.pad.contains(b));
    s.stale_lt &= s.lt > TRIGGER_OFF;
    s.stale_rt &= s.rt > TRIGGER_OFF;
    s.stale_stick &= dead_zone(s.stick) != (0.0, 0.0);
    s.stale_rstick &= dead_zone(s.rstick) != (0.0, 0.0);
    s.stale_other &= dead_zone(s.other_raw()) != (0.0, 0.0);
    s.stale_mouse.retain(|m| s.mouse.contains(m));
    if in_game != s.in_game {
        s.in_game = in_game;
        // A press that led into play (Mercenary's Retry) ends now: only the
        // menus play the queue.
        if in_game {
            if let Some(&(_, 3, x, y)) = s.taps.first() {
                touch::finger_at(h, c, PRESS, 3, x, y);
            }
            s.taps.clear();
            if c.halt != 0 {
                return;
            }
        }
        log_input(|| format!("{} gameplay, frame {frame}", if in_game { "into" } else { "out of" }));
        controls::hide();
        if in_game {
            // (An aim held into it too: the right click that left the merchant
            // raised the gun, 2026-12-16.)
            let phone = s.screen.is_some_and(|n| n.starts_with("phone: "));
            s.into_play(phone);
        } else {
            s.all_stale();
        }
        s.screen = None;
        s.quit = None;
        s.right_click = false;
        // Out of gameplay the captured mouse comes back at the window's
        // centre (window.rs `set_relative`), hidden until it moves.
        s.pointer_at = 0;
        if !in_game {
            s.mouse_at = None;
            s.cursor = false;
        }
    }
    if in_game {
        s.closing = None;
    }
    crate::menus::built(None, None);
    // (The game went elsewhere under the page.)
    if !crate::settings_ui::choosing() {
        s.custom = None;
    }
    note_full_screen(h, s, now);
    crate::settings::tick(now);
    gameplay(h, c, s, frame, in_game);
    if c.halt != 0 {
        return;
    }
    if in_game {
        gameplay_ui(h, s, frame);
    } else {
        menu(h, c, s, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dodge_key(s: &State, k: K) -> Option<u32> {
        dodge(s, Bind::Key(k))
    }

    #[test]
    fn items_moves_stay_on_the_list() {
        let at = |n: usize, count: usize| crate::phone::Rows { rects: vec![], count, selected: Some(n), offset: 0.0 };
        assert!(can_move(1, &at(0, 4)) && !can_move(-1, &at(0, 4)));
        assert!(!can_move(1, &at(3, 4)) && can_move(-1, &at(3, 4)));
        assert!(!can_move(1, &at(0, 1)) && !can_move(1, &Default::default()));
    }

    #[test]
    fn phone_rows_come_from_the_game() {
        use crate::phone::Rows;
        let items = &crate::screens::PHONE_ITEMS;
        assert_eq!(live_rows(items, Rows { rects: vec![], count: 4, selected: Some(2), offset: 0.0 }).len(), 1);
        assert!(live_rows(items, Rows::default()).is_empty());
        // Three actions (no Use): three rows, the first is the first stop.
        let rects = vec![[58.0, 70.0, 364.0, 40.0], [58.0, 110.0, 364.0, 40.0], [58.0, 150.0, 364.0, 40.0]];
        let v = live_rows(&crate::screens::PHONE_ACTIONS, Rows { rects, count: 3, selected: None, offset: 0.0 });
        assert_eq!(v.len(), 3);
        assert_eq!(v[1].rect, [58.0, 111.0, 364.0, 38.0]);
    }

    /// The full case: the press that said Take does nothing there until it
    /// is let go; every way back is OK, the phone's key Items.
    #[test]
    fn case_full_takes_new_presses_only() {
        use crate::casefull::Act::{Items, Ok};
        let mut s = State::default();
        s.keys.extend([K::E, K::Tab]);
        s.right_click = true;
        case_opened(&mut s);
        assert_eq!(case_keys(&mut s), None);
        for (k, want) in [(K::E, Ok), (K::Return, Ok), (K::KpEnter, Ok), (K::Space, Ok), (K::Escape, Ok), (K::Backspace, Ok), (K::Tab, Items)] {
            s.keys.clear();
            s.stale_keys.clear();
            assert_eq!(case_keys(&mut s), None);
            s.keys.insert(k);
            assert_eq!(case_keys(&mut s), Some(want), "{}", k.name());
            assert_eq!(case_keys(&mut s), None);
        }
        s.keys.clear();
        for (b, want) in [(Button::A, Ok), (Button::B, Ok), (Button::Y, Items), (Button::Start, Items)] {
            s.pad.clear();
            assert_eq!(case_keys(&mut s), None);
            s.pad.insert(b);
            assert_eq!(case_keys(&mut s), Some(want));
        }
        s.pad.clear();
        assert_eq!(case_keys(&mut s), None);
        // Directions, fire, reload, F, F1: nothing. A right click: OK.
        s.keys.extend([K::W, K::Down, K::R, K::F, K::F1, K::Q]);
        assert_eq!(case_keys(&mut s), None);
        s.right_click = true;
        assert_eq!(case_keys(&mut s), Some(Ok));
    }

    /// Reload: once a press, never under the controls picture, nor from a
    /// press held through its close.
    #[test]
    fn reload_once_a_press() {
        let mut s = State::default();
        s.keys.insert(K::R);
        assert!(reload_press(&mut s, false));
        assert!(!reload_press(&mut s, false));
        s.keys.clear();
        assert!(!reload_press(&mut s, false));
        s.keys.insert(K::R);
        assert!(!reload_press(&mut s, true));
        assert!(!reload_press(&mut s, false));
    }

    /// E confirms wherever it is the key shown and nowhere else; the others
    /// always do.
    #[test]
    fn e_confirms_where_shown() {
        for (shown, e) in [(Confirm::E, true), (Confirm::Enter, false)] {
            let keys = confirm_keys(shown);
            assert_eq!(keys.contains(&K::E), e);
            assert_eq!(shown.key() == "E", e);
            assert!([K::Return, K::KpEnter, K::Space].iter().all(|k| keys.contains(k)));
        }
    }

    /// On the merchant's lists E buys, sells and selects, and only that.
    #[test]
    fn e_never_pages_the_merchants_lists() {
        use crate::round::Nav;
        for (k, list, memo) in [
            (K::Q, (false, false), (true, false)),
            (K::E, (false, false), (false, true)),
            (K::PageUp, (true, false), (true, false)),
            (K::PageDown, (false, true), (false, true)),
        ] {
            let mut s = State::default();
            s.keys.insert(k);
            assert_eq!((pages_on(&s, Nav::Pages), pages_on(&s, Nav::Turn)), (list, memo), "{k:?}");
        }
        assert!(confirm_keys(crate::round::View::new().confirm).contains(&K::E));
    }

    /// W held through a climb or a jump walks on; E held does nothing more,
    /// and out of the phone W waits for a new press too.
    #[test]
    fn walking_goes_on_after_a_climb() {
        let held = || {
            let mut s = State::default();
            s.keys.extend([K::W, K::E, K::LShift]);
            s.stick = (0.0, -1.0);
            s.all_stale();
            s
        };
        let mut s = held();
        s.into_play(false);
        assert_eq!(s.stale_keys, [K::E, K::LShift].into());
        assert_eq!(direction(&mut s, false, 0.0), (0.0, -1.0));
        assert!(!s.stale_stick);
        let mut s = held();
        s.into_play(true);
        assert!(s.stale_keys.contains(&K::W) && s.stale_stick);
        assert_eq!(direction(&mut s, false, 0.0), (0.0, 0.0));
    }

    /// What walks turns no page of a memo; the arrows and the D-pad do.
    #[test]
    fn walking_turns_no_memo_page() {
        let mut s = State::default();
        s.keys.extend([K::D, K::W]);
        assert_ne!(menu_dir(&s), (0, 0));
        assert_eq!(turn_dir(&s), (0, 0));
        s.keys.insert(K::Right);
        assert_eq!(turn_dir(&s), (1, 0));
        let mut s = State::default();
        s.pad.insert(Button::DPadLeft);
        assert_eq!(turn_dir(&s), (-1, 0));
    }

    /// The press that chose "Equip" doesn't turn the page it leads to, held or
    /// not; a new one does. One that comes with the new screen counts at once.
    #[test]
    fn one_press_one_screen() {
        for (k, b) in [(K::E, Button::A), (K::Q, Button::LeftShoulder), (K::Tab, Button::Y), (K::Return, Button::RightShoulder), (K::Escape, Button::B), (K::Space, Button::Start)] {
            let mut s = State::default();
            let is_down = |s: &State| (down(s, &[k], &[]), down(s, &[], &[b]));
            (s.keys, s.pad) = ([k].into(), [b].into());
            (s.keys_before, s.pad_before) = (s.keys.clone(), s.pad.clone());
            assert_eq!(is_down(&s), (true, true));
            s.presses_done();
            assert_eq!(is_down(&s), (false, false));
            s.stale_keys.clear();
            s.stale_pad.clear();
            (s.keys_before, s.pad_before) = Default::default();
            s.presses_done();
            assert_eq!(is_down(&s), (true, true));
        }
        // The directions are not cut.
        let mut s = State::default();
        (s.keys, s.pad) = ([K::Down].into(), [Button::DPadUp].into());
        (s.keys_before, s.pad_before) = (s.keys.clone(), s.pad.clone());
        s.presses_done();
        assert!(s.stale_keys.is_empty() && s.stale_pad.is_empty());
    }

    /// Held while dying: nothing; let go and pressed again: once.
    #[test]
    fn dead_screen_needs_a_new_press() {
        use crate::dead::Act::{Quit, Retry};
        for (k, a) in [(K::E, Retry), (K::Space, Retry), (K::Return, Retry), (K::Escape, Quit), (K::Backspace, Quit)] {
            let mut s = State::default();
            s.keys.insert(k);
            s.right_click = true;
            dead_opened(&mut s);
            assert_eq!(dead_keys(&mut s), None);
            s.keys.clear();
            s.stale_keys.clear();
            assert_eq!(dead_keys(&mut s), None);
            s.keys.insert(k);
            assert_eq!(dead_keys(&mut s), Some(a));
            assert_eq!(dead_keys(&mut s), None);
        }
        let mut s = State::default();
        s.pad.insert(Button::A);
        dead_opened(&mut s);
        assert_eq!(dead_keys(&mut s), None);
        s.pad.insert(Button::B);
        assert_eq!(dead_keys(&mut s), Some(Quit));
    }

    #[test]
    fn shift_and_a_direction_step_once() {
        let mut s = State::default();
        // Direction pressed with Shift held, either Shift.
        for (sh, k, a) in [(K::LShift, K::W, 11), (K::RShift, K::S, 12), (K::LShift, K::A, 13), (K::LShift, K::D, 14)] {
            s.keys = [sh].into();
            assert_eq!(dodge_key(&s, k), Some(a));
        }
        // Shift pressed with the direction held.
        s.keys = [K::A].into();
        assert_eq!(dodge_key(&s, K::LShift), Some(13));
        // No Shift, the arrows, a second Shift: nothing.
        s.keys.clear();
        assert_eq!(dodge_key(&s, K::W), None);
        s.keys = [K::LShift].into();
        assert_eq!(dodge_key(&s, K::Up), None);
        s.keys = [K::LShift, K::D].into();
        assert_eq!(dodge_key(&s, K::RShift), None);
        // Held from before (another screen): no step.
        s.keys = [K::LShift].into();
        s.stale_keys = [K::LShift].into();
        assert_eq!(dodge_key(&s, K::S), None);
        s.keys = [K::S].into();
        s.stale_keys = [K::S].into();
        assert_eq!(dodge_key(&s, K::LShift), None);
        // With Shift W A S D don't move; the arrows still do.
        let mut s = State::default();
        s.keys = [K::LShift, K::W].into();
        assert_eq!(direction(&mut s, false, 0.0), (0.0, 0.0));
        s.keys.insert(K::Up);
        assert_eq!(direction(&mut s, false, 0.0), (0.0, -1.0));
    }

    #[test]
    fn step_goes_down_the_title_menu() {
        let list = crate::screens::TITLE.buttons;
        let from = list[1].centre();
        assert_eq!(step(list, from, 0, 1).map(|b| b.name), Some(list[2].name));
        assert_eq!(step(list, from, 0, -1).map(|b| b.name), Some(list[0].name));
        assert!(step(list, list[4].centre(), 0, 1).is_none());
    }

    #[test]
    fn interact_ignored_under_the_controls_picture() {
        let mut s = State::default();
        // Pressed with the picture up: nothing, held on, nothing.
        s.keys.insert(K::E);
        assert!(!interact_press(&mut s, true));
        assert!(!interact_press(&mut s, true));
        // Still held after the picture closes: nothing until let go.
        assert!(!interact_press(&mut s, false));
        s.keys.remove(&K::E);
        assert!(!interact_press(&mut s, false));
        // A fresh press acts, once.
        s.keys.insert(K::E);
        assert!(interact_press(&mut s, false));
        assert!(!interact_press(&mut s, false));
        // The pad's A the same.
        s.keys.remove(&K::E);
        interact_press(&mut s, false);
        s.pad.insert(Button::A);
        assert!(!interact_press(&mut s, true));
        assert!(!interact_press(&mut s, false));
        s.pad.remove(&Button::A);
        interact_press(&mut s, false);
        s.pad.insert(Button::A);
        assert!(interact_press(&mut s, false));
    }

    #[test]
    fn a_grab_takes_the_press_with_the_weapon_up() {
        let id = crate::sound::hash;
        let urgent = |t: &str| crate::interact::look(id(t)).is_some_and(|l| l.urgent);
        // (urgent, offered or an item near, aim held or the knife out)
        for up in [false, true] {
            assert!(interact_counts(urgent("ID_Ingame_ShakeOff"), true, up));
            // Doors, items, kicks: with the weapon down only.
            for t in ["ID_Ingame_Open", "ID_Ingame_Take", "ID_Ingame_Kick", "ID_Ingame_ClimbUp", "ID_Ingame_Use"] {
                assert_eq!(interact_counts(urgent(t), true, up), !up, "{t}");
            }
            assert!(!interact_counts(false, false, up));
        }
        // Under the controls picture there is no press at all (above).
    }

    #[test]
    fn save_list_jumps_stop_at_the_ends() {
        let list: Vec<Btn> = ["1", "2", "3", "4", "5", "6", "7"].into_iter().map(|name| Btn { name, rect: [0.0; 4], press: None, when: None }).collect();
        let to = |from: &str, by: i32| jump(&list, from, by).map(|b| b.name);
        assert_eq!((to("1", 5), to("6", 5), to("7", 5)), (Some("6"), Some("7"), None));
        assert_eq!((to("7", -5), to("2", -5), to("1", -1)), (Some("2"), Some("1"), None));
    }

    #[test]
    fn rail_arms() {
        assert_eq!(move_arms(crate::screens::TITLE.buttons), "ud");
        assert_eq!(move_arms(crate::screens::PHONE_ITEMS.buttons), "ud");
    }

    // ---- The Controls page (customize.rs) with the buttons as they come.

    fn page_with(scheme: Scheme, text: &str) -> State {
        bindings::set_now(bindings::Bindings::default().with_test(text));
        State { scheme, custom: Some(customize::Page::new(scheme, true)), ..Default::default() }
    }

    /// One pass: `e` go down or up, then the page's own part.
    fn pass(s: &mut State, now: f64, e: &[(Bind, bool)]) -> customize::Did {
        for &(b, is_down) in e {
            if is_down {
                note_press(s, b);
            }
            match (b, is_down) {
                (Bind::Key(k), true) => drop(s.keys.insert(k)),
                (Bind::Key(k), false) => drop(s.keys.remove(&k)),
                (Bind::Button(b), true) => drop(s.pad.insert(printed(b))),
                (Bind::Button(b), false) => drop(s.pad.remove(&printed(b))),
                (Bind::LeftTrigger, on) => s.lt = on as i32 as f32,
                (Bind::RightTrigger, on) => s.rt = on as i32 as f32,
                (Bind::Mouse(Mouse::Right), true) => s.right_click = true,
                _ => {}
            }
        }
        // (As `pump` does.)
        s.stale_keys.retain(|k| s.keys.contains(k));
        s.stale_pad.retain(|b| s.pad.contains(b));
        s.stale_lt &= s.lt > TRIGGER_OFF;
        s.stale_rt &= s.rt > TRIGGER_OFF;
        controls_step(s, true, now)
    }

    /// Pressed and let go, a pass each.
    fn tap_(s: &mut State, now: &mut f64, b: Bind) -> customize::Did {
        *now += 0.05;
        let did = pass(s, *now, &[(b, true)]);
        *now += 0.05;
        pass(s, *now, &[(b, false)]);
        did
    }

    const fn pad(b: Button) -> Bind {
        Bind::Button(b)
    }

    #[test]
    fn a_button_is_chosen_not_obeyed() {
        let mut s = page_with(Scheme::Controller, "");
        let mut t = 1.0;
        // To Fire (Move with, Aim, Aim mode, Fire); A opens it and stays down.
        for _ in 0..3 {
            assert!(tap_(&mut s, &mut t, pad(Button::DPadDown)).moved);
        }
        assert!(pass(&mut s, 2.0, &[(pad(Button::A), true)]).spend && waits(&s));
        for i in 0..5 {
            assert_eq!(pass(&mut s, 2.1 + i as f64 / 60.0, &[]), customize::Did::default());
        }
        pass(&mut s, 2.3, &[(pad(Button::A), false)]);
        // B: chosen, and the page stays; held on it does nothing.
        assert!(pass(&mut s, 2.4, &[(pad(Button::B), true)]).pressed && !waits(&s));
        assert_eq!(bindings::now().controller.places(Action::Fire)[0], Some(pad(Button::B)));
        for i in 0..30 {
            assert_eq!(pass(&mut s, 2.5 + i as f64 / 60.0, &[]), customize::Did::default());
        }
        pass(&mut s, 3.1, &[(pad(Button::B), false)]);
        assert!(pass(&mut s, 3.2, &[(pad(Button::B), true)]).close);
    }

    /// X, Y or B in the same instant as the new button, or a moment after it
    /// while that is held: not Clear, Default or Back on it.
    #[test]
    fn pressed_together_is_one_press() {
        let (lb, a) = (pad(Button::LeftShoulder), pad(Button::A));
        for other in [Button::X, Button::Y, Button::B, Button::RightShoulder, Button::DPadDown].map(pad) {
            for gap in 0..4 {
                let mut s = page_with(Scheme::Controller, "");
                let mut t = 1.0;
                for _ in 0..3 {
                    tap_(&mut s, &mut t, pad(Button::DPadDown));
                }
                tap_(&mut s, &mut t, a);
                assert!(waits(&s));
                let mut taken = customize::Did::default();
                let mut after = Vec::new();
                for i in 0..30 {
                    let mut e = Vec::new();
                    if i == 0 {
                        e.push((lb, true));
                    }
                    if i == gap {
                        e.push((other, true));
                    }
                    if i == 20 {
                        e.extend([(lb, false), (other, false)]);
                    }
                    let did = pass(&mut s, t + 0.1 + i as f64 / 60.0, &e);
                    if i == 0 { taken = did } else { after.push(did) }
                }
                assert!(taken.pressed && after.iter().all(|d| *d == customize::Did::default()), "{other:?} {gap}: {after:?}");
                assert_eq!(bindings::now().controller.places(Action::Fire)[0], Some(lb));
                // Then all of it works again.
                assert_ne!(tap_(&mut s, &mut (t + 1.0), other), customize::Did::default(), "{other:?}");
            }
        }
        // A key held for long doesn't lock the page.
        let mut s = page_with(Scheme::Keyboard, "");
        let mut t = 1.0;
        tap_(&mut s, &mut t, Bind::Key(K::Return));
        pass(&mut s, 2.0, &[(Bind::Key(K::G), true)]);
        for i in 1..40 {
            pass(&mut s, 2.0 + i as f64 / 60.0, &[]);
        }
        assert!(pass(&mut s, 2.8, &[(Bind::Key(K::Down), true)]).moved);
    }

    #[test]
    fn a_trigger_held_before_doesnt_count() {
        let mut s = page_with(Scheme::Controller, "");
        let mut t = 1.0;
        for _ in 0..3 {
            tap_(&mut s, &mut t, pad(Button::DPadDown));
        }
        pass(&mut s, 2.0, &[(Bind::LeftTrigger, true)]);
        pass(&mut s, 2.1, &[(pad(Button::A), true)]);
        pass(&mut s, 2.2, &[(pad(Button::A), false)]);
        assert!(waits(&s));
        pass(&mut s, 2.3, &[(Bind::LeftTrigger, false)]);
        assert!(pass(&mut s, 2.4, &[(Bind::LeftTrigger, true)]).pressed);
        assert_eq!(bindings::now().controller.places(Action::Fire)[0], Some(Bind::LeftTrigger));
        // Aim got what Fire had.
        assert_eq!(bindings::now().controller.places(Action::Aim)[0], Some(Bind::RightTrigger));
    }

    #[test]
    fn keys_and_clicks_are_chosen_too() {
        for b in [Bind::Key(K::Return), Bind::Key(K::Q), Bind::Key(K::Delete), Bind::Key(K::W), Bind::Mouse(Mouse::Right), Bind::WheelUp] {
            let mut s = page_with(Scheme::Keyboard, "");
            let mut t = 1.0;
            // Interact's row.
            for _ in 0..7 {
                tap_(&mut s, &mut t, Bind::Key(K::Down));
            }
            tap_(&mut s, &mut t, Bind::Key(K::Return));
            assert!(waits(&s));
            assert!(tap_(&mut s, &mut t, b).pressed && !waits(&s), "{b:?}");
            assert_eq!(bindings::now().keyboard.places(Action::Interact)[0], Some(b));
            assert_eq!(pass(&mut s, t + 0.1, &[]), customize::Did::default());
        }
        // Esc and the time end it; nothing changed.
        let mut s = page_with(Scheme::Keyboard, "");
        let mut t = 1.0;
        tap_(&mut s, &mut t, Bind::Key(K::Return));
        assert!(tap_(&mut s, &mut t, Bind::Key(K::Escape)).back && !waits(&s) && s.custom.is_some());
        tap_(&mut s, &mut t, Bind::Key(K::Return));
        assert!(waits(&s) && pass(&mut s, t + 5.1, &[]).back && !waits(&s));
        assert!(bindings::now().keyboard.is_default());
    }

    /// Everything cleared or moved anyhow: with one device alone the page takes
    /// its own keys, and "Reset these buttons" puts it all back.
    #[test]
    fn any_set_can_be_undone_with_one_device() {
        let cleared = |set: &str, names: &[Action]| names.iter().map(|a| format!("{set}.{}=-", a.name())).collect::<Vec<_>>().join(";");
        for (scheme, set, name, down_, ok, left) in [
            (Scheme::Controller, Set::Controller, "controller", pad(Button::DPadDown), pad(Button::A), pad(Button::DPadLeft)),
            (Scheme::Keyboard, Set::Keyboard, "keyboard", Bind::Key(K::Down), Bind::Key(K::Return), Bind::Key(K::Left)),
        ] {
            let all: Vec<Action> = bindings::ACTIONS.into_iter().filter(|a| a.is_on(set)).collect();
            let mut s = page_with(scheme, &cleared(name, &all));
            assert!(bindings::now().of(set).shown(Action::Interact).is_none());
            let mut t = 1.0;
            for _ in 0..30 {
                tap_(&mut s, &mut t, down_);
            }
            tap_(&mut s, &mut t, ok);
            assert!(s.custom.as_ref().unwrap().asks());
            tap_(&mut s, &mut t, left);
            tap_(&mut s, &mut t, ok);
            assert!(bindings::now().of(set).is_default(), "{name}");
        }
    }
}
