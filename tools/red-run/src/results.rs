//! "Results" after a Mercenary run (approved 2026-12-15, option A): the
//! game's two round buttons, smaller and higher, with a key under each. Retry
//! plays the stage again; the X opens the Mercenary scores, so it says
//! "Scores".
//!
//! The screen is in-game frame 5, handler 0xb0b50(R, msg): message kind 1
//! opens it, 2 closes it, 3 comes every step. The game shows its buttons once
//! its delay is over (0xdca78(0) gives 0; 2 s, "MercFinishKeyDelayMS"), and
//! takes no press before; the port's fade in then, and a press made before is
//! lost too. The game's own are not drawn (hud.rs) and take no clicks: their
//! touch areas reach into the port's plates. input.rs reads the keys.

use crate::actions::{self, Pad, Scheme};
use crate::dead::Act;
use crate::gfx::{label_width, Ui};
use crate::labels::{self, Word};
use crate::palette::{rgba, ACCENT_HI, INK, WHITE};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

const HANDLER: u32 = 0xb0b50;
/// Still waiting (r0: which timer).
const WAITING: u32 = 0xdca78;
const FADE: f64 = 0.2;

const CX: f32 = 435.0;
const D: f32 = 45.3;
const PLATE_H: f32 = 40.0;
const LABEL: f32 = 16.0;

struct Button {
    act: Act,
    word: Word,
    key: &'static str,
    pad: &'static str,
    cell: (f32, f32),
    /// The icon's centre; the plate's top and width (in English).
    cy: f32,
    plate: (f32, f32),
}

const BUTTONS: [Button; 2] = [
    Button { act: Act::Retry, word: Word::Retry, key: "E", pad: "A", cell: (3.0, 3.0), cy: 146.0, plate: (172.0, 42.0) },
    Button { act: Act::Quit, word: Word::Scores, key: "Esc", pad: "B", cell: (7.0, 2.0), cy: 246.0, plate: (272.0, D) },
];

static OPEN: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);
static SERIAL: AtomicU32 = AtomicU32::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static CLOSED: AtomicU64 = AtomicU64::new(0);
static HOVER: AtomicU32 = AtomicU32::new(0);
static SHOWN: Mutex<(f32, f64)> = Mutex::new((0.0, 0.0));

pub fn hooks() -> [u32; 1] {
    [HANDLER]
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    if addr != HANDLER {
        return;
    }
    let msg = c.r[1];
    match crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]) {
        1 => {
            READY.store(false, Relaxed);
            HOVER.store(0, Relaxed);
            SERIAL.fetch_add(1, Relaxed);
            LAST.store(frame + 1, Relaxed);
            OPEN.store(true, Relaxed);
            crate::input::log_line(&format!("results screen opens, frame {frame}"));
        }
        2 => {
            if OPEN.swap(false, Relaxed) {
                CLOSED.store(frame + 1, Relaxed);
                crate::input::log_line(&format!("results screen closes, frame {frame}"));
            }
        }
        3 if OPEN.load(Relaxed) => {
            LAST.store(frame + 1, Relaxed);
            if !READY.load(Relaxed) && crate::guest_call(c, WAITING, &[0]) == 0 {
                READY.store(true, Relaxed);
                crate::input::log_line(&format!("results screen ready, frame {frame}"));
            }
        }
        _ => {}
    }
}

pub fn up(frame: u64) -> bool {
    OPEN.load(Relaxed) && LAST.load(Relaxed) + 10 > frame
}

/// Which opening of the screen this is.
pub fn serial() -> u32 {
    SERIAL.load(Relaxed)
}

/// The game takes a choice now.
pub fn ready() -> bool {
    READY.load(Relaxed)
}

/// The game's own buttons aren't drawn: while it is up and as it closes.
pub fn hide_buttons(frame: u64) -> bool {
    let closed = CLOSED.load(Relaxed);
    up(frame) || (closed != 0 && closed + 30 > frame)
}

pub fn set_hover(a: Option<Act>) {
    HOVER.store(a.map_or(0, |a| a as u32 + 1), Relaxed);
}

/// The words' size, and the plates' width in the other languages: both the
/// same, as wide as the longer word needs.
fn words() -> (f32, Option<f32>) {
    let both = BUTTONS.each_ref().map(|b| b.word);
    let size = labels::size(LABEL, &both.map(|w| (w, 62.0)));
    let longest = both.map(|w| label_width(w.text(), size)).into_iter().fold(0.0, f32::max);
    (size, (!labels::english()).then(|| D.max(longest + 8.0)))
}

impl Button {
    fn plate_w(&self) -> f32 {
        words().1.unwrap_or(self.plate.1)
    }

    /// Icon and plate together: the click area and the mouse's box.
    fn target(&self) -> [f32; 4] {
        let top = self.cy - D / 2.0;
        let w = D.max(self.plate_w());
        [CX - w / 2.0, top, w, self.plate.0 + PLATE_H - top]
    }

    fn draw(&self, ui: &mut Vec<Ui>, scheme: Scheme) {
        let (y, w, size) = (self.plate.0, self.plate_w(), words().0);
        ui.push(Ui::Icon([CX - D / 2.0, self.cy - D / 2.0, D, D], [self.cell.0 * 64.0, self.cell.1 * 64.0, 64.0, 64.0], rgba(WHITE, 1.0)));
        ui.push(Ui::Rect([CX - w / 2.0, y, w, PLATE_H], rgba(INK, 0.5)));
        ui.push(Ui::Rect([CX - w / 2.0, y + PLATE_H - 1.0, w, 1.0], rgba(ACCENT_HI, 1.0)));
        ui.extend(actions::prompt(scheme, self.key, Pad::Face(self.pad), (CX, y + 13.0), actions::PROMPT));
        let lw = label_width(self.word.text(), size);
        ui.push(Ui::Label((CX - lw / 2.0, y + 28.0), self.word.text().into(), size, rgba(WHITE, 1.0)));
    }
}

/// The button at a point, once they are there.
pub fn at((x, y): (f32, f32)) -> Option<Act> {
    let hit = |b: &&Button| {
        let r = b.target();
        x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]
    };
    BUTTONS.iter().find(hit).map(|b| b.act)
}

/// The buttons for the frame being presented, and the box under the pointer.
pub fn frame(now: f64, frame: u64, scheme: Scheme) -> (Vec<Ui>, Option<[f32; 4]>) {
    let open = up(frame) && ready();
    let mut g = SHOWN.lock().unwrap();
    let dt = if g.1 == 0.0 { 0.0 } else { (now - g.1).clamp(0.0, 0.1) };
    let step = (dt / FADE) as f32;
    *g = ((if open { g.0 + step } else { g.0 - step }).clamp(0.0, 1.0), now);
    let mut ui = Vec::new();
    if g.0 > 0.0 {
        for b in &BUTTONS {
            b.draw(&mut ui, scheme);
        }
    }
    let hover = HOVER.load(Relaxed);
    let focus = BUTTONS.iter().find(|b| open && b.act as u32 + 1 == hover).map(Button::target);
    (ui.into_iter().map(|u| u.faded(g.0)).collect(), focus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_where_the_mock_has_them() {
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.1);
        assert!(near(BUTTONS[0].target(), [412.4, 123.4, 45.3, 88.7]), "{:?}", BUTTONS[0].target());
        assert!(near(BUTTONS[1].target(), [412.4, 223.4, 45.3, 88.7]), "{:?}", BUTTONS[1].target());
        // The game's Retry reaches down to Scores, its X up to Retry's plate.
        assert_eq!(at((435.0, 205.0)), Some(Act::Retry));
        assert_eq!(at((435.0, 230.0)), Some(Act::Quit));
        assert_eq!(at((435.0, 217.0)), None);
        assert_eq!(at((405.0, 194.0)), None);
    }
}
