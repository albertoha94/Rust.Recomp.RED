//! The security keypad (approved 2026-12-16): the box over its keys, digits
//! typed on the keyboard, Clear and Leave.
//!
//! State 9 of the game state manager, object `K` (vtable 0x12cd4c): 0xd253c
//! opens it, 0xd22ac closes it, 0xd2264 runs every step. Byte K+0x40 is set
//! once the code is complete (right or wrong, the screen then closes by
//! itself); what is typed is the string at K+0x41. 0xd2180(K, character)
//! types one and checks the code, 0xd2518(K) empties the field; leaving is
//! the manager's state 5 (0xaf8d0).

use crate::actions::{Act as Rail, Confirm};
use crate::labels::Word;
use crate::round::{self, Act, Button, Cmd, Nav, View, MENU};
use crate::screens::{self, Screen};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

const OPEN: u32 = 0xd253c;
const CLOSE: u32 = 0xd22ac;
const STEP: u32 = 0xd2264;
const TYPE: u32 = 0xd2180;
const CLEAR: u32 = 0xd2518;
const GO_TO: u32 = 0xaf8d0;
const MANAGER: u32 = 0x238d4c;
const PLAY: u32 = 5;

/// The keys, left to right, top down.
const KEYS: [u8; 12] = *b"123456789*0#";
const X: [f32; 3] = [148.0, 240.0, 331.0];
const Y: [f32; 4] = [128.0, 177.0, 226.0, 274.0];

static IS_OPEN: AtomicBool = AtomicBool::new(false);
static OBJECT: AtomicU32 = AtomicU32::new(0);
static SERIAL: AtomicU32 = AtomicU32::new(0);
static FOCUS: AtomicUsize = AtomicUsize::new(0);
static LAST: AtomicU64 = AtomicU64::new(0);
static CLOSED: AtomicU64 = AtomicU64::new(0);

pub fn hooks() -> [u32; 3] {
    [OPEN, CLOSE, STEP]
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    match addr {
        OPEN => {
            OBJECT.store(c.r[0], Relaxed);
            FOCUS.store(0, Relaxed);
            SERIAL.store(round::opened(), Relaxed);
            LAST.store(frame + 1, Relaxed);
            IS_OPEN.store(true, Relaxed);
            crate::input::log_line(&format!("keypad opens, frame {frame}"));
        }
        CLOSE => {
            if IS_OPEN.swap(false, Relaxed) {
                CLOSED.store(frame + 1, Relaxed);
                crate::input::log_line(&format!("keypad closes, frame {frame}"));
            }
        }
        STEP if IS_OPEN.load(Relaxed) => {
            LAST.store(frame + 1, Relaxed);
            let k = c.r[0];
            for cmd in round::take(SERIAL.load(Relaxed)) {
                // Complete: the screen is on its way out, nothing counts.
                if complete(h, k) {
                    break;
                }
                match cmd {
                    Cmd::Row(n) if n < KEYS.len() => {
                        crate::guest_call(c, TYPE, &[k, KEYS[n] as u32]);
                    }
                    Cmd::Act(Act::Clear) => {
                        crate::guest_call(c, CLEAR, &[k]);
                        crate::sound::play(crate::sound::SELECT);
                    }
                    Cmd::Act(Act::Back) => {
                        crate::guest_call(c, GO_TO, &[h.rd32(MANAGER), PLAY]);
                        crate::sound::play(crate::sound::BACK);
                        break;
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

fn complete(h: &Host, k: u32) -> bool {
    h.rd8(k + 0x40) != 0
}

fn up(frame: u64) -> bool {
    IS_OPEN.load(Relaxed) && LAST.load(Relaxed) + 10 > frame
}

pub fn screen(frame: u64) -> Option<&'static Screen> {
    up(frame).then_some(&screens::KEYPAD)
}

pub fn lately(frame: u64) -> bool {
    let closed = CLOSED.load(Relaxed);
    up(frame) || (closed != 0 && closed + 30 > frame)
}

/// The key a character is on.
pub fn key_of(ch: u8) -> Option<usize> {
    KEYS.iter().position(|k| *k == ch)
}

pub fn focus() -> usize {
    FOCUS.load(Relaxed)
}

pub fn set_focus(n: usize) {
    FOCUS.store(n.min(KEYS.len() - 1), Relaxed);
}

/// The key next to `n`; the same at an edge.
pub fn step(n: usize, (dx, dy): (i32, i32)) -> usize {
    let (x, y) = ((n % 3) as i32, (n / 3) as i32);
    ((y + dy).clamp(0, 3) * 3 + (x + dx).clamp(0, 2)) as usize
}

fn cell(n: usize) -> [f32; 4] {
    [X[n % 3] - 40.5, Y[n / 3] - 20.0, 81.0, 40.0]
}

pub fn view(h: &Host, frame: u64) -> Option<View> {
    if !up(frame) {
        return None;
    }
    let mut v = View::new();
    if !complete(h, OBJECT.load(Relaxed)) {
        v.buttons = vec![
            round::x_left(Word::Leave, MENU),
            Button { act: Act::Clear, cell: (1.0, 3.0), tint: MENU, at: (457.0, 250.0), w: 44.0, word: Word::Clear, size: 16.0, edge: true },
        ];
        round::pair(&mut v.buttons, &[(Word::Leave, round::ROOM), (Word::Clear, 42.0)]);
        v.rail = vec![Rail::Move("udlr"), Rail::Type, Rail::Select(Confirm::E)];
        v.rows = (0..KEYS.len()).map(cell).collect();
        v.focus = Some(cell(focus()));
        (v.hover, v.nav) = (true, Nav::Grid);
    }
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_and_places() {
        assert_eq!(cell(0), [107.5, 108.0, 81.0, 40.0]);
        assert_eq!(cell(key_of(b'0').unwrap()), [199.5, 254.0, 81.0, 40.0]);
        assert_eq!(key_of(b'7'), Some(6));
    }

    #[test]
    fn the_box_stops_at_the_edges() {
        let k = |c| key_of(c).unwrap();
        assert_eq!(step(k(b'1'), (0, -1)), k(b'1'));
        assert_eq!(step(k(b'1'), (1, 0)), k(b'2'));
        assert_eq!(step(k(b'8'), (0, 1)), k(b'0'));
        assert_eq!(step(k(b'#'), (1, 1)), k(b'#'));
    }
}
