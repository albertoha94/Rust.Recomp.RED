//! The timed circles (quick time events) in cutscenes: a key for each.
//!
//! Approved mock B (2026-12-17, build/review-2026-12-14/mocks-qte): a plate
//! with the key on the circle's ring, towards the middle of the screen. The
//! player's move keys (and the arrows), the D-pad or the stick that moves Leon send the game's own press for
//! that direction; the mouse click on the circle still works.
//!
//! The game: the cutscene manager M = *(0x238d48) plays the cutscene object
//! M+0x24 (M+0x74 its name's hash while it plays, 0 after), whose events (list at +0x14, count +0x18) include the circles,
//! `CKeyInteract` objects (their class table 0x1217a8). One is up while
//! M+0x60 = K != 0, K+0x10 its direction (5 up, 6 down, 7 left, 8 right).
//! A wrong press sets byte M+0x7c (the prompt is then lost), a time out byte
//! M+0x78. A press is 0x8af88(*(0x235abc), code): the key binder sends it to
//! M, which takes it (docs/design/playtest-2026-12-16.md section A).

use crate::actions::{self, Scheme};
use crate::bindings::{self, Action, Bind, Dir};
use crate::gfx::Ui;
use crate::glyphs::{self, Glyph, CIRCLE};
use crate::palette::{rgba, ACCENT_HI, INK};
use crate::window::Scancode as K;
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;

const MANAGER: u32 = 0x238d48;
const BINDER: u32 = 0x235abc;
/// The binder's "player action" (binder, code).
const SEND: u32 = 0x8af88;
/// The manager's step, every frame of a cutscene (game thread).
const STEP: u32 = 0xa7934;
/// `CKeyInteract`'s class table.
const KEY_CLASS: u32 = 0x1217a8;
const SCENE: u32 = 0x24;
/// The playing cutscene's name hash; 0 once it ended (M+0x24 stays set).
const PLAYING: u32 = 0x74;
const PROMPT: u32 = 0x60;
const FAILED: u32 = 0x78;
const WRONG: u32 = 0x7c;
const CODE: u32 = 0x10;
/// The scene can be skipped: set by its `CKeySkippable` event (0x947ec, class
/// table 0x1233b0), cleared as a scene starts (0xa7758). The game's skip key
/// (event 0x8000, code 0xf, handler 0xa76e0) does something only while it is
/// set; it then sets SKIP_ASKED. The game shows its skip arrow (soft key
/// "ID_SoftKeyLabel_Skip" / "skipCutscene", 0x86d9c) while SKIPPABLE is set
/// and SKIP_ASKED is not (2026-12-20).
const SKIPPABLE: u32 = 0x79;
const SKIP_ASKED: u32 = 0x7a;

/// The four directions: the game's code, the circle's centre (game points),
/// where the key goes (34 points in, towards the middle), the move whose key
/// it is, and the arm.
pub const UP: u32 = 5;
pub const DOWN: u32 = 6;
pub const LEFT: u32 = 7;
pub const RIGHT: u32 = 8;
const PLACES: [(u32, (f32, f32), Action, Dir); 4] =
    [(RIGHT, (402.0, 160.0), Action::MoveRight, Dir::Right), (LEFT, (78.0, 160.0), Action::MoveLeft, Dir::Left), (UP, (240.0, 78.0), Action::MoveForward, Dir::Up), (DOWN, (240.0, 242.0), Action::MoveBack, Dir::Down)];
/// The plate and the key on it.
const PLATE: f32 = 38.0;
const KEY: f32 = 30.0;
/// A plate wider than that, beside a circle at the left or right: under it,
/// and this far inside the picture.
const UNDER: f32 = 214.0;
const EDGE: f32 = 3.0;

/// A circle hit right / missed (wrong key or too late): the game has no
/// sound of its own for either (its sound list, `JukeboxSounds`, has none).
const HIT_SOUND: &str = crate::sound::SELECT;
const MISS_SOUND: &str = crate::sound::DUD;

/// A press to send at the next step (code, 0 none).
static PENDING: AtomicU32 = AtomicU32::new(0);

pub fn hooks() -> [u32; 1] {
    [STEP]
}

fn manager(h: &Host) -> u32 {
    h.rd32(MANAGER)
}

/// The direction of the circle up now, while it can still be hit.
pub fn prompt(h: &Host) -> Option<u32> {
    let m = manager(h);
    if m == 0 {
        return None;
    }
    let k = h.rd32(m + PROMPT);
    if k == 0 || h.rd8(m + WRONG) != 0 || h.rd8(m + FAILED) != 0 {
        return None;
    }
    Some(h.rd32(k + CODE)).filter(|c| (UP..=RIGHT).contains(c))
}

/// The circle up now (its object), for "new circle" checks.
pub fn prompt_object(h: &Host) -> u32 {
    let m = manager(h);
    if m == 0 { 0 } else { h.rd32(m + PROMPT) }
}

/// Whether the cutscene playing has circles (any time in it).
pub fn scene_has_circles(h: &Host) -> bool {
    static SEEN: Mutex<(u32, bool)> = Mutex::new((0, false));
    let m = manager(h);
    if m == 0 {
        return false;
    }
    let scene = h.rd32(m + SCENE);
    if scene == 0 || h.rd32(m + PLAYING) == 0 {
        return false;
    }
    let mut seen = SEEN.lock().unwrap();
    if seen.0 != scene {
        let (list, n) = (h.rd32(scene + 0x14), h.rd32(scene + 0x18).min(1000));
        let has = list != 0 && (0..n).any(|i| {
            let e = h.rd32(list + 4 * i);
            e != 0 && h.rd32(e) == KEY_CLASS
        });
        *seen = (scene, has);
    }
    seen.1
}

/// The playing cutscene's name hash (0: none).
pub fn playing(h: &Host) -> u32 {
    let m = manager(h);
    if m == 0 { 0 } else { h.rd32(m + PLAYING) }
}

/// The game's skip arrow is up: the cutscene playing can be skipped (or its
/// page turned) and no skip was asked yet.
pub fn skip_arrow(h: &Host) -> bool {
    let m = manager(h);
    m != 0 && h.rd32(m + PLAYING) != 0 && h.rd8(m + SKIPPABLE) != 0 && h.rd8(m + SKIP_ASKED) == 0
}

/// The circle followed for its sound: its object, the fail bytes as it came,
/// and whether its sound was played.
struct Track {
    k: u32,
    failed: bool,
    wrong: bool,
    done: bool,
}
static TRACK: Mutex<Track> = Mutex::new(Track { k: 0, failed: false, wrong: false, done: false });

/// A circle's end, read at the manager's step: hit (it went with no fail
/// byte newly set: 0xa76e0 sets M+0x64 on the right press and the step clears
/// M+0x60) or missed (a wrong press sets M+0x7c; a time out sets M+0x78 in
/// 0xa78a8 and plays the failure scene). One per circle; the bytes set before
/// the circle came (they outlive a replay) don't count.
fn judge(t: &mut Track, k: u32, failed: bool, wrong: bool) -> Option<bool> {
    let mut out = None;
    if t.k != 0 && !t.done {
        if (failed && !t.failed) || (wrong && !t.wrong) {
            out = Some(false);
            t.done = true;
        } else if k != t.k {
            out = Some(true);
            t.done = true;
        }
    }
    if k != t.k {
        *t = Track { k, failed, wrong, done: false };
    }
    out
}

/// Sends this direction at the next step (a wrong one too: the game then
/// loses the circle, as with a wrong touch).
pub fn press(code: u32) {
    PENDING.store(code, Relaxed);
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    if addr != STEP {
        return;
    }
    let m = manager(h);
    if m != 0 {
        let hit = judge(&mut TRACK.lock().unwrap(), h.rd32(m + PROMPT), h.rd8(m + FAILED) != 0, h.rd8(m + WRONG) != 0);
        if let Some(hit) = hit {
            crate::sound::play(if hit { HIT_SOUND } else { MISS_SOUND });
            crate::input::log_line(&format!("qte: {}", if hit { "hit" } else { "missed" }));
        }
    }
    let code = PENDING.swap(0, Relaxed);
    if code == 0 || prompt(h).is_none() {
        return;
    }
    crate::guest_call(c, SEND, &[h.rd32(BINDER), code]);
    crate::input::log_line(&format!("qte: sent {code}, wanted {}", prompt(h).map_or(0, |w| w)));
}

/// The key on the circle, in the frame the circle comes and gone in the frame
/// it goes; never after a wrong press or a time out, nor on "You Are Dead".
/// The game draws a frame from the state its step left in the frame before
/// (seen frame by frame: K set at this present = circle drawn next frame), so
/// the key follows the state read at the previous present.
pub fn frame(h: &Host, frame: u64, scheme: Scheme) -> Vec<Ui> {
    static DRAWN: AtomicU32 = AtomicU32::new(0);
    let code = DRAWN.swap(prompt(h).unwrap_or(0), Relaxed);
    if code == 0 || crate::dead::up(frame) {
        return Vec::new();
    }
    let Some(&(_, c, a, arm)) = PLACES.iter().find(|p| p.0 == code) else { return Vec::new() };
    plate(scheme, c, a, arm)
}

/// The key that hits a circle: the player's main one for that move; without
/// one the arrow, if it has nothing else to do.
fn key(a: Action, d: Dir) -> Option<Glyph> {
    let keys = &bindings::now().keyboard;
    let arrow = Bind::Key(match d {
        Dir::Up => K::Up,
        Dir::Down => K::Down,
        Dir::Left => K::Left,
        Dir::Right => K::Right,
    });
    let free = !bindings::MOVES.into_iter().any(|a| keys.has(a, arrow));
    keys.shown(a).or(free.then_some(arrow)).map(glyphs::of)
}

fn plate(scheme: Scheme, c: (f32, f32), a: Action, arm: Dir) -> Vec<Ui> {
    let key = match scheme {
        Scheme::Keyboard => match key(a, arm) {
            Some(k) => Some(k),
            None => return Vec::new(),
        },
        Scheme::Controller => None,
    };
    let w = key.as_ref().map_or(PLATE, |k| (k.w_in(CIRCLE) + PLATE - KEY).max(PLATE));
    let c = match arm {
        Dir::Left if w > PLATE => (44.0_f32.max(w / 2.0 + EDGE), UNDER),
        Dir::Right if w > PLATE => (436.0_f32.min(480.0 - EDGE - w / 2.0), UNDER),
        _ => c,
    };
    let r = [c.0 - w / 2.0, c.1 - PLATE / 2.0, w, PLATE];
    let mut ui = vec![Ui::Rect(r, rgba(INK, 0.6)), Ui::Rect([r[0], r[1] + PLATE - 1.0, w, 1.0], rgba(ACCENT_HI, 1.0))];
    match key {
        Some(k) => k.draw_in(&mut ui, c, CIRCLE),
        None => {
            let lit = match arm {
                Dir::Up => "u",
                Dir::Down => "d",
                Dir::Left => "l",
                Dir::Right => "r",
            };
            actions::dpad_dim(&mut ui, c, KEY, lit, 0.8)
        }
    }
    ui
}

/// Which direction the stick is held clearly in (diagonals: none).
pub fn stick_way(x: f32, y: f32) -> Option<u32> {
    const ON: f32 = 0.6;
    const OFF: f32 = 0.35;
    if x.abs() > ON && y.abs() < OFF {
        Some(if x > 0.0 { RIGHT } else { LEFT })
    } else if y.abs() > ON && x.abs() < OFF {
        Some(if y > 0.0 { DOWN } else { UP })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sound_per_circle() {
        let mut t = Track { k: 0, failed: false, wrong: false, done: false };
        // Hit: the circle goes with no fail byte.
        assert_eq!(judge(&mut t, 0x100, false, false), None);
        assert_eq!(judge(&mut t, 0x100, false, false), None);
        assert_eq!(judge(&mut t, 0, false, false), Some(true));
        assert_eq!(judge(&mut t, 0, false, false), None);
        // Wrong press, then the time out: one miss.
        assert_eq!(judge(&mut t, 0x100, false, false), None);
        assert_eq!(judge(&mut t, 0x100, false, true), Some(false));
        assert_eq!(judge(&mut t, 0x100, true, true), None);
        assert_eq!(judge(&mut t, 0, true, false), None);
        // A time-out byte left set from before the circle doesn't count (the
        // game clears it with the manager, 0xa755c: tests replaying a scene
        // can leave it).
        assert_eq!(judge(&mut t, 0x100, true, false), None);
        assert_eq!(judge(&mut t, 0x200, true, false), Some(true));
        // A time out in one step (circle gone, byte newly set) is a miss.
        let mut t = Track { k: 0, failed: false, wrong: false, done: false };
        assert_eq!(judge(&mut t, 0x100, false, false), None);
        assert_eq!(judge(&mut t, 0, true, false), Some(false));
    }

    #[test]
    fn stick_only_clear_directions() {
        assert_eq!(stick_way(0.9, 0.1), Some(RIGHT));
        assert_eq!(stick_way(-0.7, 0.0), Some(LEFT));
        assert_eq!(stick_way(0.0, -0.8), Some(UP));
        assert_eq!(stick_way(0.2, 0.95), Some(DOWN));
        // Diagonals and small tilts send nothing.
        assert_eq!(stick_way(0.7, 0.7), None);
        assert_eq!(stick_way(0.5, 0.0), None);
        assert_eq!(stick_way(0.65, 0.4), None);
    }

    #[test]
    fn plate_towards_the_middle() {
        for (_, c, _, _) in PLACES {
            // Inside the 480 x 320 screen with the plate.
            assert!(c.0 - PLATE / 2.0 >= 0.0 && c.0 + PLATE / 2.0 <= 480.0);
            assert!(c.1 - PLATE / 2.0 >= 0.0 && c.1 + PLATE / 2.0 <= 320.0);
        }
        // 34 points from the circle's centre, towards the middle.
        assert_eq!(PLACES[0].1, (436.0 - 34.0, 160.0));
        assert_eq!(PLACES[2].1, (240.0, 44.0 + 34.0));
    }
}
