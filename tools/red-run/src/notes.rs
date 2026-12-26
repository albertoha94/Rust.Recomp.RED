//! Three screens over the level (approved 2026-12-16): a memo just picked
//! up, the results at the end of a chapter, and a message.
//!
//! - Memo: in-game frame 12, handler 0xb071c(F, msg). Its text's pages are
//!   at F+0xb8: the page as a 16-bit number at +8, how many at
//!   *(+4) + 0x30; 0xbfd10 turns to the next, 0xbfd28 to the previous one.
//!   Closing is the message's state 0 (play).
//! - Chapter end: in-game frame 8, handler 0xbd100(F, msg). "Chapter N
//!   Clear" fades in, then out (byte F+0xc0 set: out), each while
//!   *(*(F+0x94) + 0x9c) is not 0; after both the results show and the game
//!   takes its tick: the next level (0x95264, named at F+0x98) or, with
//!   F+0xb8 = 0, play.

//! - Message: in-game frame 3, handler 0xa95dc(F, msg), which other frames
//!   share: the message's +0x10 gives the frame's number. The level's script
//!   opens it (DisplayAction; the first level's crank door). Its text is
//!   F+0x98. The tick sends event 0x8001 with button 4, done by 0xa97bc(F,
//!   event, msg): it tells the script (Event_MessageComplete) and goes back
//!   to play; the port calls the same.

use crate::gfx::label_width;
use crate::labels::{self, Word};
use crate::round::{self, Act, Button, Cmd, Nav, View, LEVEL};
use crate::screens::{self, Screen};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

pub const MEMO: usize = 0;
pub const CHAPTER: usize = 1;
pub const MESSAGE: usize = 2;
const HANDLERS: [u32; 3] = [0xb071c, 0xbd100, 0xa95dc];
/// The message's frame number, its tick (F, event, msg) and the button's
/// number in the event (+0x10).
const MESSAGE_FRAME: u32 = 3;
const TICKED: u32 = 0xa97bc;
const TICK_BUTTON: u32 = 4;
const NEXT_PAGE: u32 = 0xbfd10;
const PREV_PAGE: u32 = 0xbfd28;
/// The next level: (the game, name, +0xb8, 0).
const NEXT_LEVEL: u32 = 0x95264;
const GAME: u32 = 0x238d20;

/// The bottom row (the user, 2026-12-16): no text of any page reaches it.
pub const PREV: Button = Button { act: Act::Prev, cell: (1.0, 3.0), tint: LEVEL, at: (45.0, 250.0), w: 55.2, word: Word::Previous, size: 16.0, edge: false };
pub const NEXT: Button = Button { act: Act::Next, cell: (4.0, 3.0), tint: LEVEL, at: (381.0, 250.0), w: 42.0, word: Word::Next, size: 16.0, edge: false };
pub const CLOSE: Button = Button { act: Act::Back, cell: (7.0, 2.0), tint: LEVEL, at: (435.0, 250.0), w: 42.0, word: Word::Close, size: 16.0, edge: false };
pub const TICK: Button = Button { act: Act::Go, cell: (6.0, 1.0), tint: LEVEL, at: (435.0, 250.0), w: 56.4, word: Word::Continue, size: 16.0, edge: false };
pub const OK: Button = Button { act: Act::Go, cell: (6.0, 1.0), tint: LEVEL, at: (435.0, 250.0), w: 42.0, word: Word::Ok, size: 16.0, edge: false };

struct Frame {
    open: AtomicBool,
    object: AtomicU32,
    serial: AtomicU32,
    last: AtomicU64,
    closed: AtomicU64,
}

const NEW: Frame = Frame { open: AtomicBool::new(false), object: AtomicU32::new(0), serial: AtomicU32::new(0), last: AtomicU64::new(0), closed: AtomicU64::new(0) };
static FRAMES: [Frame; 3] = [NEW; 3];
/// The message's text (a second one right after needs its own press).
static TEXT: AtomicU32 = AtomicU32::new(0);
/// The chapter's results take the tick; it was pressed.
static READY: AtomicBool = AtomicBool::new(false);
static DONE: AtomicBool = AtomicBool::new(false);

pub fn hooks() -> [u32; 3] {
    HANDLERS
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    let Some(i) = HANDLERS.iter().position(|a| *a == addr) else { return };
    let (object, msg) = (c.r[0], c.r[1]);
    let f = &FRAMES[i];
    if i == MESSAGE {
        // Every frame with this handler comes by here: only the message's.
        let number = crate::guest_call(c, h.rd32(h.rd32(msg) + 0x10), &[msg]);
        if number != MESSAGE_FRAME && !(f.open.load(Relaxed) && f.object.load(Relaxed) == object) {
            return;
        }
    }
    match crate::guest_call(c, h.rd32(h.rd32(msg) + 0x18), &[msg]) {
        1 => {
            READY.store(false, Relaxed);
            DONE.store(false, Relaxed);
            TEXT.store(h.rd32(object + 0x98), Relaxed);
            f.object.store(object, Relaxed);
            f.serial.store(round::opened(), Relaxed);
            f.last.store(frame + 1, Relaxed);
            f.open.store(true, Relaxed);
            crate::input::log_line(&format!("{} opens, frame {frame}", NAMES[i].name));
        }
        2 => {
            if f.open.swap(false, Relaxed) {
                f.closed.store(frame + 1, Relaxed);
                crate::input::log_line(&format!("{} closes, frame {frame}", NAMES[i].name));
            }
        }
        3 if f.open.load(Relaxed) => {
            f.last.store(frame + 1, Relaxed);
            let cmds = round::take(f.serial.load(Relaxed));
            match i {
                MEMO => memo_step(h, c, object, msg, cmds),
                CHAPTER => chapter_step(h, c, object, msg, cmds),
                _ => message_step(h, c, object, msg, cmds),
            }
        }
        _ => {}
    }
}

static NAMES: [&Screen; 3] = [&screens::MEMO, &screens::CHAPTER_END, &screens::MESSAGE];

/// The page (from 0) and how many there are.
fn pages(h: &Host, object: u32) -> (u32, u32) {
    let text = object + 0xb8;
    let memo = h.rd32(text + 4);
    (h.rd16(text + 8) as u32, if memo == 0 { 0 } else { h.rd16(memo + 0x30) as u32 })
}

fn go_to_play(h: &Host, c: &mut Cpu, msg: u32) {
    let f = h.rd32(h.rd32(msg) + 0x28);
    crate::guest_call(c, f, &[msg, 0]);
}

fn memo_step(h: &Host, c: &mut Cpu, object: u32, msg: u32, cmds: Vec<Cmd>) {
    for cmd in cmds {
        let (page, n) = pages(h, object);
        match cmd {
            Cmd::Act(Act::Back) => {
                go_to_play(h, c, msg);
                crate::sound::play(crate::sound::BACK);
                return;
            }
            Cmd::Act(Act::Next) if page + 1 < n => {
                crate::guest_call(c, NEXT_PAGE, &[object + 0xb8]);
                crate::sound::play(crate::sound::HIGHLIGHT);
            }
            Cmd::Act(Act::Prev) if page > 0 => {
                crate::guest_call(c, PREV_PAGE, &[object + 0xb8]);
                crate::sound::play(crate::sound::HIGHLIGHT);
            }
            Cmd::Act(Act::Next | Act::Prev) => crate::sound::play(crate::sound::DUD),
            _ => {}
        }
    }
}

fn message_step(h: &Host, c: &mut Cpu, object: u32, msg: u32, cmds: Vec<Cmd>) {
    let text = h.rd32(object + 0x98);
    if TEXT.swap(text, Relaxed) != text {
        FRAMES[MESSAGE].serial.store(round::opened(), Relaxed);
        return;
    }
    if !cmds.contains(&Cmd::Act(Act::Go)) {
        return;
    }
    crate::sound::play(crate::sound::SELECT);
    let sp = c.r[13];
    let event = sp - 0x20;
    c.r[13] = event;
    (0..8).for_each(|k| h.wr32(event + 4 * k, 0));
    h.wr32(event + 0x10, TICK_BUTTON);
    crate::guest_call(c, TICKED, &[object, event, msg]);
    c.r[13] = sp;
}

fn chapter_step(h: &Host, c: &mut Cpu, object: u32, msg: u32, cmds: Vec<Cmd>) {
    let ready = h.rd8(object + 0xc0) != 0 && h.rd32(h.rd32(object + 0x94) + 0x9c) == 0;
    if ready && !READY.swap(true, Relaxed) {
        crate::input::log_line("chapter results ready");
    }
    if !ready || DONE.load(Relaxed) || !cmds.contains(&Cmd::Act(Act::Go)) {
        return;
    }
    DONE.store(true, Relaxed);
    crate::sound::play(crate::sound::SELECT);
    let level = h.rd32(object + 0xb8);
    if level == 0 {
        go_to_play(h, c, msg);
    } else {
        crate::guest_call(c, NEXT_LEVEL, &[h.rd32(GAME), object + 0x98, level, 0]);
    }
}

pub fn up(frame: u64, i: usize) -> bool {
    FRAMES[i].open.load(Relaxed) && FRAMES[i].last.load(Relaxed) + 10 > frame
}

pub fn screen(frame: u64) -> Option<&'static Screen> {
    (0..3).find(|&i| up(frame, i)).map(|i| NAMES[i])
}

pub fn lately(frame: u64, i: usize) -> bool {
    let closed = FRAMES[i].closed.load(Relaxed);
    up(frame, i) || (closed != 0 && closed + 30 > frame)
}

/// The buttons as wide as their words in the other languages; one size for a
/// memo's three, whichever of them are there.
fn fitted(b: Button) -> Button {
    if labels::english() {
        return b;
    }
    let w = |word: Word, s: f32| label_width(word.text(), s) + 8.0;
    let (size, w) = match b.word {
        Word::Continue => {
            let s = labels::size(16.0, &[(b.word, 80.0)]);
            (s, w(b.word, s))
        }
        Word::Ok => return b,
        _ => {
            // Next's and Close's places are 54 apart: a little between them.
            let apart = |s: f32| (w(Word::Next, s).max(42.0) + w(Word::Close, s).max(42.0)) / 2.0;
            let s = labels::size_if(16.0, |s| apart(s) <= 47.3);
            (s, if b.act == Act::Prev { w(b.word, s) } else { w(b.word, s).max(42.0) })
        }
    };
    Button { size, w, ..b }
}

pub fn view(h: &Host, frame: u64) -> Option<View> {
    let mut v = View::new();
    v.fade = true;
    if up(frame, MEMO) {
        let (page, n) = pages(h, FRAMES[MEMO].object.load(Relaxed));
        if page > 0 {
            v.buttons.push(PREV);
        }
        if page + 1 < n {
            v.buttons.push(NEXT);
        }
        v.buttons.push(CLOSE);
        v.nav = Nav::Turn;
    } else if up(frame, CHAPTER) {
        if READY.load(Relaxed) && !DONE.load(Relaxed) {
            v.buttons.push(TICK);
        }
    } else if up(frame, MESSAGE) {
        v.buttons.push(OK);
        v.any = true;
    } else {
        return None;
    }
    v.buttons.iter_mut().for_each(|b| *b = fitted(*b));
    Some(v)
}
