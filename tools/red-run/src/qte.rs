//! The timed circles (quick time events) in cutscenes: a key for each.
//!
//! Approved mock B (2026-12-17, build/review-2026-12-14/mocks-qte): a plate
//! with the key on the circle's ring, towards the middle of the screen. W A S D
//! (and the arrows), the D-pad or the left stick send the game's own press for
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
use crate::gfx::Ui;
use crate::palette::{rgba, ACCENT_HI, INK};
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

/// The four directions: the game's code, the circle's centre (game points),
/// where the key goes (34 points in, towards the middle), its key and arm.
pub const UP: u32 = 5;
pub const DOWN: u32 = 6;
pub const LEFT: u32 = 7;
pub const RIGHT: u32 = 8;
const PLACES: [(u32, (f32, f32), &str, &str); 4] =
    [(RIGHT, (402.0, 160.0), "D", "r"), (LEFT, (78.0, 160.0), "A", "l"), (UP, (240.0, 78.0), "W", "u"), (DOWN, (240.0, 242.0), "S", "d")];
/// The plate and the key on it.
const PLATE: f32 = 38.0;
const KEY: f32 = 30.0;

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

/// Sends this direction at the next step (a wrong one too: the game then
/// loses the circle, as with a wrong touch).
pub fn press(code: u32) {
    PENDING.store(code, Relaxed);
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    if addr != STEP {
        return;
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
    let Some(&(_, c, key, arm)) = PLACES.iter().find(|p| p.0 == code) else { return Vec::new() };
    plate(scheme, c, key, arm)
}

fn plate(scheme: Scheme, c: (f32, f32), key: &str, arm: &str) -> Vec<Ui> {
    let r = [c.0 - PLATE / 2.0, c.1 - PLATE / 2.0, PLATE, PLATE];
    let mut ui = vec![Ui::Rect(r, rgba(INK, 0.6)), Ui::Rect([r[0], r[1] + PLATE - 1.0, PLATE, 1.0], rgba(ACCENT_HI, 1.0))];
    match scheme {
        Scheme::Keyboard => actions::keycap(&mut ui, key, [c.0 - KEY / 2.0, c.1 - KEY / 2.0, KEY, KEY], true),
        Scheme::Controller => actions::dpad_dim(&mut ui, c, KEY, arm, 0.8),
    }
    ui
}

/// Which direction the left stick is held clearly in (diagonals: none).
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
