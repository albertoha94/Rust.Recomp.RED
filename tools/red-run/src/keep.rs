//! The game's settings are written to its save file soon after they change.
//!
//! They live in the save (S = *(0x238d18): S+0x208 the volumes and the
//! brightness, +0x214 Invert Y-Axis, +0x215 Mirror Controls, +0x216 the
//! language) and are read back at start. The Settings page saves when it
//! closes (0xd1b28), the Language page never does: on the phone the rest was
//! left to the save the game makes as its main loop ends (0x776cc, the Home
//! button). The port's process ends without leaving that loop, so a language
//! picked at the title was lost unless something else saved after it, and so
//! was a setting changed on a page still open (2026-12-22).
//!
//! So the port makes that same save (0x8b6c4(S, 0)) on the game thread: the
//! language on the next step, the rest once it stood still for SETTLE (a
//! slider being dragged changes every step). Only the settings start it; the
//! file is the game's own, as after leaving the Settings page.

use crate::sound::UPDATE;
use crate::{Cpu, Host};
use std::sync::Mutex;

const SAVE_MANAGER: u32 = 0x238d18;
const SETTINGS: u32 = 0x208;
const WORDS: usize = 4;
/// Saves (r1 0) or loads (r1 1) everything the save manager (r0) holds.
pub const SAVE: u32 = 0x8b6c4;
const SETTLE: f64 = 0.25;

type Block = [u32; WORDS];

fn language(b: &Block) -> u8 {
    (b[3] >> 16) as u8
}

/// What is in the file, what was seen last and when it changed.
struct Watch {
    kept: Option<Block>,
    seen: Block,
    at: f64,
}

static WATCH: Mutex<Watch> = Mutex::new(Watch { kept: None, seen: [0; WORDS], at: 0.0 });

impl Watch {
    /// The settings as they are at `now`: must they be saved?
    fn step(&mut self, b: Block, now: f64) -> bool {
        // The first look: just read from the file.
        let kept = *self.kept.get_or_insert(b);
        if b != self.seen {
            self.seen = b;
            self.at = now;
        }
        let due = b != kept && (language(&b) != language(&kept) || now - self.at >= SETTLE);
        if due {
            self.kept = Some(b);
        }
        due
    }

    /// The game saves by itself.
    fn saved(&mut self, b: Block) {
        self.kept = Some(b);
    }
}

fn block(h: &Host, s: u32) -> Block {
    std::array::from_fn(|i| h.rd32(s + SETTINGS + 4 * i as u32))
}

pub fn hooks() -> [u32; 1] {
    [SAVE]
}

/// Game thread; UPDATE is sound.rs's hook, once a step.
pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    match addr {
        SAVE if c.r[1] == 0 => WATCH.lock().unwrap().saved(block(h, c.r[0])),
        UPDATE => {
            let s = h.rd32(SAVE_MANAGER);
            if s == 0 {
                return;
            }
            let b = block(h, s);
            // (Not held while the game saves: SAVE comes back here.)
            let due = WATCH.lock().unwrap().step(b, h.ui.now());
            if due {
                crate::guest_call(c, SAVE, &[s, 0]);
                crate::input::log_line(&format!("settings saved: {b:x?}"));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w() -> Watch {
        Watch { kept: None, seen: [0; WORDS], at: 0.0 }
    }

    #[test]
    fn nothing_is_saved_at_start() {
        let mut w = w();
        for k in 0..100 {
            assert!(!w.step([8, 8, 5, 0x0003_0000], k as f64));
        }
    }

    #[test]
    fn a_language_is_saved_at_once_and_only_once() {
        let mut w = w();
        w.step([8, 8, 5, 0], 0.0);
        assert!(w.step([8, 8, 5, 0x0001_0000], 0.02));
        assert!(!w.step([8, 8, 5, 0x0001_0000], 9.0));
    }

    #[test]
    fn a_slider_is_saved_when_it_stands_still() {
        let mut w = w();
        w.step([8, 8, 5, 0], 0.0);
        for k in 1..20 {
            assert!(!w.step([8 - k % 3, 8, 5, 0], k as f64 * 0.1));
        }
        assert!(!w.step([2, 8, 5, 0], 2.0));
        assert!(!w.step([2, 8, 5, 0], 2.1));
        assert!(w.step([2, 8, 5, 0], 2.3));
        // Back before it settled: nothing new to keep.
        assert!(!w.step([3, 8, 5, 0], 3.0));
        assert!(!w.step([2, 8, 5, 0], 3.1));
        assert!(!w.step([2, 8, 5, 0], 9.0));
    }

    #[test]
    fn what_the_game_saved_is_not_saved_again() {
        let mut w = w();
        w.step([8, 8, 5, 0], 0.0);
        assert!(!w.step([2, 8, 5, 0], 1.0));
        w.saved([2, 8, 5, 0]);
        assert!(!w.step([2, 8, 5, 0], 9.0));
    }
}
