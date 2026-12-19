//! The right trackpad of Valve's controllers (Steam Deck) turns the aim while
//! L2 is held or the knife is out (input.rs `gameplay`): as far as the finger
//! moved, like the mouse (`MouseAim::swipe`). SDL opens the controller itself and
//! gives the finger's place on the pad.
//!
//! Steam makes the same trackpad a mouse on the Deck's desktop, which goes on
//! rolling after the finger is lifted. Those moves don't turn the aim too
//! (`takes_mouse`). When Steam keeps the controller (Gaming Mode), SDL sees a
//! pad with no trackpads, and mouse moves are all there is: then they aim while
//! L2 is held (`by_mouse`).
//!
//! `RED_KBM_TRACE=1` prints the touches, and the moves of finger and mouse.

use std::sync::atomic::{AtomicBool, Ordering};

/// SDL's number of the right trackpad (`SDL_hidapi_steamdeck.c`; 0: left).
pub const RIGHT: i32 = 1;

/// The mouse has stopped once it sent nothing for this long (seconds).
const MOUSE_STOPPED: f64 = 0.25;

/// SDL reads the trackpads of the controller that sent the last input.
static DIRECT: AtomicBool = AtomicBool::new(false);

pub fn set_direct(on: bool) {
    DIRECT.store(on, Ordering::Relaxed);
}

/// Mouse moves stand for the trackpad: a Deck, whose trackpads SDL doesn't see.
pub fn by_mouse() -> bool {
    crate::actions::device() == crate::actions::Device::Deck && !DIRECT.load(Ordering::Relaxed)
}

#[derive(Default)]
pub struct Trackpad {
    /// Trackpads with a finger on them.
    touched: Vec<i32>,
    /// Where the right one's finger was (0 to 1, from the top left). None:
    /// its next place only sets this.
    at: Option<(f32, f32)>,
    /// When a finger, or the mouse it moves, last did something.
    used: Option<f64>,
}

impl Trackpad {
    /// A finger touched trackpad `pad` or moved on it: how far it moved on the
    /// right one, in parts of the pad (right, down).
    pub fn moved(&mut self, pad: i32, at: (f32, f32), now: f64) -> (f32, f32) {
        self.used = Some(now);
        if !self.touched.contains(&pad) {
            self.touched.push(pad);
        }
        if pad != RIGHT {
            return (0.0, 0.0);
        }
        let was = self.at.replace(at).unwrap_or(at);
        (at.0 - was.0, at.1 - was.1)
    }

    pub fn lifted(&mut self, pad: i32, now: f64) {
        self.used = Some(now);
        self.touched.retain(|&p| p != pad);
        if pad == RIGHT {
            self.at = None;
        }
    }

    /// SDL sends no moves without the focus: the finger may be elsewhere after.
    pub fn focus_lost(&mut self) {
        self.at = None;
    }

    /// The mouse moved: is it Steam's, moved by a finger on a trackpad or
    /// still rolling since?
    pub fn takes_mouse(&mut self, now: f64) -> bool {
        let takes = !self.touched.is_empty() || self.used.is_some_and(|t| now - t < MOUSE_STOPPED);
        if takes {
            self.used = Some(now);
        }
        takes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole way, whatever the number of moves; none for touching down,
    /// also after a lift.
    #[test]
    fn as_far_as_the_finger() {
        for n in [1, 3, 60] {
            let mut t = Trackpad::default();
            assert_eq!(t.moved(RIGHT, (0.2, 0.9), 0.0), (0.0, 0.0));
            let (mut x, mut y) = (0.0, 0.0);
            for i in 1..=n {
                let k = i as f32 / n as f32;
                let d = t.moved(RIGHT, (0.2 + 0.5 * k, 0.9 - 0.3 * k), 0.0);
                (x, y) = (x + d.0, y + d.1);
            }
            assert!((x - 0.5).abs() < 1e-5 && (y + 0.3).abs() < 1e-5, "{n} moves: {x}, {y}");
            t.lifted(RIGHT, 0.0);
            assert_eq!(t.moved(RIGHT, (0.1, 0.1), 0.0), (0.0, 0.0));
        }
    }

    #[test]
    fn no_jump_after_the_focus() {
        let mut t = Trackpad::default();
        t.moved(RIGHT, (0.1, 0.1), 0.0);
        t.focus_lost();
        assert_eq!(t.moved(RIGHT, (0.9, 0.9), 1.0), (0.0, 0.0));
    }

    #[test]
    fn left_pad_does_not_aim() {
        let mut t = Trackpad::default();
        t.moved(RIGHT, (0.5, 0.5), 0.0);
        t.moved(0, (0.1, 0.1), 0.0);
        assert_eq!(t.moved(0, (0.9, 0.9), 0.0), (0.0, 0.0));
        assert_eq!(t.moved(RIGHT, (0.5, 0.5), 0.0), (0.0, 0.0));
    }

    /// Steam's mouse: while the finger is on the pad, and until it stops
    /// rolling. A mouse of its own otherwise.
    #[test]
    fn steams_mouse_is_the_finger() {
        let mut t = Trackpad::default();
        assert!(!t.takes_mouse(0.0));
        t.moved(RIGHT, (0.5, 0.5), 1.0);
        assert!(t.takes_mouse(9.0));
        t.lifted(RIGHT, 9.0);
        assert!(t.takes_mouse(9.2) && t.takes_mouse(9.4) && t.takes_mouse(9.6));
        assert!(!t.takes_mouse(9.9) && !t.takes_mouse(9.95));
    }
}
