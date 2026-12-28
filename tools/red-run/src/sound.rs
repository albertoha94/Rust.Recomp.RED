//! The game's own UI sounds for the port's menus (2026-12-13).
//!
//! The game plays a sound by name: 0xa5160(manager, hash, 0, 0), manager
//! `*(0x238d40)`, hash = djb2 of the lowercased name (0x46244). Its lists
//! play `ui_highlight` when the selection moves and `ui_dud` when it can't
//! (0xa6cae, hashes set up at list+0x20 / +0x24 by 0xa6d40); its in-game
//! menus use `ui_select` and `ui_back` (0xd253c, 0xdc548). Input runs on the
//! UIKit thread, so a sound is queued here and played on the game thread at
//! the entry of the sound manager's per-step update 0xa509a.
//!
//! Not inside the update (2026-12-20, a player's crash on taking the shotgun):
//! the port used to play them at 0xa5428, which is not the manager's update
//! but `CIwSoundSpecMod`'s per-sound method (vtable slot 19), called by the
//! sound component's update 0xd395e while it walks its list of playing
//! sounds. Starting a sound there can take entries off that list (a voice
//! taken over, a start that fails, a stop-and-wait that runs the update again);
//! when the entry being walked goes, the walk follows it into the free list
//! and calls slot 19 of "object" 1: a call to 0 at lr 0xd3979, the game ends.
//! 0xa509a runs once a step (from 0x77158, and 0x9956e / 0x99578 in the menus)
//! before any component walks its list, as the game's own menu sounds do.
//!
//! The same goes for all the port does to the game there (player.rs, action.rs,
//! phone.rs, on 0xa5428 until 2026-12-21): E at the door that ends chapter 2
//! or 5 stops the music at once, and the game ended the same way, every time.

use std::sync::Mutex;

/// `CIwSoundManager` per-step update (manager, game thread, every step from
/// the title on): calls each component's update (vtable +0x34).
pub const UPDATE: u32 = 0xa509a;
/// Play a sound by name hash: (manager, hash, 0, 0).
const PLAY: u32 = 0xa5160;
/// The sound manager pointer.
const MANAGER: u32 = 0x238d40;

pub const HIGHLIGHT: &str = "ui_highlight";
/// "Can't": in play only (an aim held back, a timed circle missed). No menu
/// plays it (the user, 2026-12-27: heard at the logos on W A S D).
pub const DUD: &str = "ui_dud";
pub const SELECT: &str = "ui_select";
pub const BACK: &str = "ui_back";

static QUEUE: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

/// The game's name hash (0x46244: djb2, lowercase).
pub fn hash(name: &str) -> u32 {
    name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b.to_ascii_lowercase() as u32))
}

/// Queues one of the game's sounds (played at the game's next step).
pub fn play(name: &'static str) {
    let mut q = QUEUE.lock().unwrap();
    if q.len() < 4 && !q.contains(&name) {
        q.push(name);
    }
}

pub fn hooks() -> [u32; 1] {
    [UPDATE]
}

/// At the entry of the game's sound update: plays the queued sounds.
pub fn on_enter(h: &crate::Host, c: &mut crate::Cpu, addr: u32) {
    if addr != UPDATE {
        return;
    }
    let names: Vec<&'static str> = std::mem::take(&mut *QUEUE.lock().unwrap());
    if names.is_empty() {
        return;
    }
    let manager = h.rd32(MANAGER);
    if manager == 0 {
        return;
    }
    for name in names {
        crate::guest_call(c, PLAY, &[manager, hash(name), 0, 0]);
        crate::input::log_sound(name);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hashes_match_the_game() {
        // Hashes read from the game's lists and calls (2026-12-13).
        assert_eq!(super::hash("ui_highlight"), 0x17817eba);
        assert_eq!(super::hash("ui_dud"), 0x206c741f);
        assert_eq!(super::hash("phonebuzz"), 0x4bbfad4a);
        assert_eq!(super::hash("Handgun"), 0x33abd3ca);
    }
}
