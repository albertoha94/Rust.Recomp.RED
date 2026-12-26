//! The "You Are Dead" screen, drawn the port's way (approved 2026-12-15:
//! layout B, the buttons centred low as on the take screen) with a key for
//! each of the game's two buttons.
//!
//! The screen is the in-game frame "GameOverFrame" `G`, handler
//! 0xb04a4(G, msg): message kind 1 opens it, 2 closes it, 3 comes every
//! step. Byte G+0xad is set once it takes a choice (0xb06fc, its steps) and
//! cleared by the first one. The game names its buttons "retry" (id 4: the
//! level starts again, 0x94bc8) and "quit" (id 5: 0x950a0, to the title,
//! nothing asked, nothing saved). The same frame serves every game over, also
//! "You Have Failed". The port touches the game's own buttons, which are not
//! drawn (hud.rs) and take no clicks; input.rs reads the keys.

use crate::actions::{Pad, Scheme};
use crate::gfx::Ui;
use crate::labels::{self, Word};
use crate::screens::Btn;
use crate::take::{Low, ROOM, ROOM_ESC};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const HANDLER: u32 = 0xb04a4;
const FADE: f64 = 0.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Retry = 0,
    Quit = 1,
}

/// The buttons: what each does, its x centre, its look.
fn buttons() -> [(Act, f32, Low); 2] {
    let size = labels::size(16.0, &[(Word::Retry, ROOM), (Word::Quit, ROOM_ESC)]);
    [
        (Act::Retry, 188.0, Low { word: Word::Retry, size, key: "E", pad: Pad::Face("A"), cell: (3.0, 3.0), glow: false }),
        (Act::Quit, 292.0, Low { word: Word::Quit, size, key: "Esc", pad: Pad::Face("B"), cell: (7.0, 2.0), glow: false }),
    ]
}

static OBJECT: AtomicU32 = AtomicU32::new(0);
static OPEN: AtomicBool = AtomicBool::new(false);
/// Times it opened.
static SERIAL: AtomicU32 = AtomicU32::new(0);
/// Frame (+1) of its last message; of its close.
static LAST: AtomicU64 = AtomicU64::new(0);
static CLOSED: AtomicU64 = AtomicU64::new(0);
/// The button under the pointer (+1), from input.rs.
static HOVER: AtomicU32 = AtomicU32::new(0);
/// The buttons' fade (0..1) and the time of the last frame.
static SHOWN: Mutex<(f32, f64)> = Mutex::new((0.0, 0.0));

pub fn hooks() -> [u32; 1] {
    [HANDLER]
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if addr != HANDLER {
        return;
    }
    let (object, msg) = (c.r[0], c.r[1]);
    match crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]) {
        1 => {
            OBJECT.store(object, Relaxed);
            HOVER.store(0, Relaxed);
            SERIAL.fetch_add(1, Relaxed);
            LAST.store(frame + 1, Relaxed);
            OPEN.store(true, Relaxed);
            crate::input::log_line(&format!("dead screen opens, frame {frame}"));
        }
        2 => {
            if OPEN.swap(false, Relaxed) {
                CLOSED.store(frame + 1, Relaxed);
                crate::input::log_line(&format!("dead screen closes, frame {frame}"));
            }
        }
        3 if OPEN.load(Relaxed) => LAST.store(frame + 1, Relaxed),
        _ => {}
    }
}

/// The screen is up (its last step was in the last few frames).
pub fn up(frame: u64) -> bool {
    OPEN.load(Relaxed) && LAST.load(Relaxed) + 10 > frame
}

/// Which opening of the screen this is.
pub fn serial() -> u32 {
    SERIAL.load(Relaxed)
}

/// The game takes a choice now.
pub fn ready(h: &Host) -> bool {
    h.rd8(OBJECT.load(Relaxed) + 0xad) != 0
}

/// The game's own buttons aren't drawn: while it is up and as it closes.
pub fn hide_buttons(frame: u64) -> bool {
    let closed = CLOSED.load(Relaxed);
    up(frame) || (closed != 0 && closed + 30 > frame)
}

/// One of the game's two buttons (cell of the icon sheet, place).
pub fn game_button(cell: (i32, i32), at: (f32, f32)) -> bool {
    matches!(cell, (3, 3) | (7, 2)) && at.0 > 390.0 && at.1 > 150.0
}

/// The game's button that does it.
pub fn press(a: Act) -> Btn {
    let (name, y) = match a {
        Act::Retry => ("Retry", 194.0),
        Act::Quit => ("Quit", 275.0),
    };
    Btn { name, rect: [399.0, y - 36.0, 72.0, 72.0], press: None, when: None }
}

pub fn set_hover(a: Option<Act>) {
    HOVER.store(a.map_or(0, |a| a as u32 + 1), Relaxed);
}

/// The button at a point: icon and plate together.
pub fn at(scheme: Scheme, (x, y): (f32, f32)) -> Option<Act> {
    buttons()
        .iter()
        .find(|(_, cx, b)| {
            let r = b.target(*cx, scheme);
            x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
        })
        .map(|b| b.0)
}

/// The buttons for the frame being presented, and the box under the pointer.
pub fn frame(now: f64, frame: u64, scheme: Scheme) -> (Vec<Ui>, Option<[f32; 4]>) {
    let open = up(frame);
    let mut g = SHOWN.lock().unwrap();
    let dt = if g.1 == 0.0 { 0.0 } else { (now - g.1).clamp(0.0, 0.1) };
    let step = (dt / FADE) as f32;
    *g = ((if open { g.0 + step } else { g.0 - step }).clamp(0.0, 1.0), now);
    let mut ui = Vec::new();
    if g.0 > 0.0 {
        for (_, cx, b) in &buttons() {
            b.draw(&mut ui, *cx, scheme);
        }
    }
    let hover = HOVER.load(Relaxed);
    let focus = buttons().iter().find(|b| open && b.0 as u32 + 1 == hover).map(|(_, cx, b)| b.target(*cx, scheme));
    (ui.into_iter().map(|u| u.faded(g.0)).collect(), focus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_where_the_mock_has_them() {
        let k = Scheme::Keyboard;
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1.5);
        assert!(near(buttons()[0].2.target(188.0, k), [152.7, 236.0, 70.6, 72.0]), "{:?}", buttons()[0].2.target(188.0, k));
        assert!(near(buttons()[1].2.target(292.0, k), [257.5, 236.0, 68.9, 72.0]), "{:?}", buttons()[1].2.target(292.0, k));
        assert_eq!(at(k, (188.0, 258.0)), Some(Act::Retry));
        assert_eq!(at(k, (292.0, 300.0)), Some(Act::Quit));
        // Between them, and the game's own places: nothing.
        for p in [(240.0, 258.0), (435.0, 194.0), (435.0, 275.0)] {
            assert_eq!(at(k, p), None);
        }
    }

    #[test]
    fn the_games_buttons() {
        assert!(game_button((3, 3), (423.0, 182.0)) && game_button((7, 2), (447.0, 287.0)));
        // The phone's X, the action icon.
        assert!(!game_button((7, 2), (24.0, 295.0)) && !game_button((1, 0), (435.0, 194.0)));
        assert_eq!(press(Act::Quit).press_at(), (435.0, 275.0));
        assert_eq!(press(Act::Retry).press_at(), (435.0, 194.0));
    }
}
