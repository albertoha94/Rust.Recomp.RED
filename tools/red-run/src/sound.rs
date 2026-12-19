//! The game's own UI sounds for the port's menus (2026-12-13).
//!
//! The game plays a sound by name: 0xa5160(manager, hash, 0, 0), manager
//! `*(0x238d40)`, hash = djb2 of the lowercased name (0x46244). Its lists
//! play `ui_highlight` when the selection moves and `ui_dud` when it can't
//! (0xa6cae, hashes set up at list+0x20 / +0x24 by 0xa6d40); its in-game
//! menus use `ui_select` and `ui_back` (0xd253c, 0xdc548). Input runs on the
//! UIKit thread, so a sound is queued here and played on the game thread at
//! the entry of the sound manager's per-step update 0xa5428.

use std::sync::Mutex;

/// The sound manager's per-step update (game thread, every step from the
/// title on).
const UPDATE: u32 = 0xa5428;
/// Play a sound by name hash: (manager, hash, 0, 0).
const PLAY: u32 = 0xa5160;
/// The sound manager pointer.
const MANAGER: u32 = 0x238d40;

pub const HIGHLIGHT: &str = "ui_highlight";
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
