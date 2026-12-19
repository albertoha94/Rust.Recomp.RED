//! The game's own 36 achievements, reported to RecompLauncher (launcher.rs).
//!
//! The game decides when one is earned: 0xf7d28(manager, hash of its name)
//! puts it in a queue, the manager's step (0xbcb8c) takes it from there into
//! the list in the save manager `S` (+0x32c: ids, +0x330: how many), and the
//! game saves. The game shows nothing (achievements_ui.rs does). The list is
//! one for the whole game, not per save slot, and is read with the save file
//! as the game starts.
//!
//! Here that list is looked at on each step of the manager: what is in it the
//! first time was earned in an earlier run, what comes later is new.

use crate::{Cpu, Host};
use std::sync::Mutex;

/// `S`.
const SAVE_MANAGER: u32 = 0x238d18;
/// The manager's step.
const STEP: u32 = 0xbcb8c;
/// What the manager does on each step of the five seconds it gives a server
/// that isn't there (a timer ends them): only sleep 10 ms, which took the game
/// from 60 to 38 frames a second after each achievement. Skipped (main.rs).
pub const WAITING: u32 = 0xbcb54;
/// (S, n): save slot n becomes the game being played (Continue, Load Game).
const LOAD_SLOT: u32 = 0x8b7f6;
/// (manager, hash of the name): an achievement is earned.
const UNLOCK: u32 = 0xf7d28;

/// Name of the event, title, points in the game, hash of the game's name for
/// it; the game's id is the place here, from 1. The names are for good: the
/// list on RecompLauncher (tools/release/achievements-list.json) uses them.
pub const LIST: [(&str, &str, u32, u32); 36] = [
    ("chapter_1_no_deaths", "Chapter 1 Mastered", 10, 0x38fcdfb9),
    ("chapter_2_no_deaths", "Chapter 2 Mastered", 10, 0x3d0770da),
    ("chapter_3_no_deaths", "Chapter 3 Mastered", 10, 0x411201fb),
    ("chapter_4_no_deaths", "Chapter 4 Mastered", 10, 0x451c931c),
    ("chapter_5_no_deaths", "Chapter 5 Mastered", 10, 0x4927243d),
    ("chapter_6_no_deaths", "Chapter 6 Mastered", 10, 0x4d31b55e),
    ("chapter_7_no_deaths", "Chapter 7 Mastered", 10, 0x513c467f),
    ("chapter_8_no_deaths", "Chapter 8 Mastered", 10, 0x5546d7a0),
    ("chapter_9_no_deaths", "Chapter 9 Mastered", 10, 0x595168c1),
    ("chapter_10_no_deaths", "Chapter 10 Mastered", 10, 0x48e16e09),
    ("chapter_11_no_deaths", "Chapter 11 Mastered", 10, 0x4cebff2a),
    ("health_maxed", "Never felt better!", 30, 0xbe97c429),
    ("money_10000", "Leon $. Kennedy", 100, 0x0ff22e8d),
    ("max_handgun", "Samurai's Edge", 20, 0x09da9d6f),
    ("max_rifle", "Sights Set On You", 30, 0x678225bc),
    ("max_magnum", "Make My Day, Punk", 50, 0x4c2d324f),
    ("max_tmp", "This Is Gonna Hurt", 20, 0xeb861e7b),
    ("max_riot_gun", "Riot Act", 30, 0x9867fa12),
    ("max_shotgun", "Close Encounters", 10, 0x19ba1e32),
    ("max_punisher", "Vigilante", 10, 0x95286058),
    ("difficulty_easy", "Economy Class", 30, 0x96efb313),
    ("difficulty_normal", "Business Class", 50, 0x27a3d60a),
    ("difficulty_professional", "First Class", 70, 0x96f15800),
    ("under_45_minutes", "Godspeed, Leon", 100, 0x7c9e7894),
    ("kills_100", "The Executioner", 100, 0x0fcaaba4),
    ("tyrant_1_no_deaths", "Owned 1st Tyrant", 30, 0x1c974588),
    ("tyrant_2_no_deaths", "Owned 2nd Tyrant", 40, 0x1c974589),
    ("tyrant_3_no_deaths", "Owned 3rd Tyrant", 50, 0x1c97458a),
    ("headshots_20", "Aim for the head!", 10, 0xad384856),
    ("headshots_50", "Expert Marksman", 30, 0xad3848b9),
    ("combo_9", "Killer Combo", 10, 0x0a2f143a),
    ("baggage_3_stars", "3 Stars Baggage", 10, 0xd30d59ae),
    ("duty_free_3_stars", "3 Stars Duty Free", 10, 0xb90009f8),
    ("baggage_5_stars", "5 Stars Baggage", 10, 0xd7b7aaf0),
    ("duty_free_5_stars", "5 Stars Duty Free", 10, 0xbdaa5b3a),
    ("all_treasure", "Leon, Kleptomaniac", 30, 0x5e91aba8),
];

/// What to do for each, as on RecompLauncher's list.
pub const TEXTS: [&str; 36] = [
    "Complete Chapter 1 without dying",
    "Complete Chapter 2 without dying",
    "Complete Chapter 3 without dying",
    "Complete Chapter 4 without dying",
    "Complete Chapter 5 without dying",
    "Complete Chapter 6 without dying",
    "Complete Chapter 7 without dying",
    "Complete Chapter 8 without dying",
    "Complete Chapter 9 without dying",
    "Complete Chapter 10 without dying",
    "Complete Chapter 11 without dying",
    "Max out Leon's health bar",
    "Collect more than $10,000",
    "Max out the Handgun",
    "Max out the Rifle",
    "Max out the Magnum",
    "Max out the TMP",
    "Max out the Riot Gun",
    "Max out the Shotgun",
    "Max out the Punisher",
    "Survive the Easy difficulty",
    "Survive the Normal difficulty",
    "Survive the Professional difficulty",
    "Complete the game in under 45 minutes",
    "Kill 100+ enemies",
    "Defeat the first tyrant without dying",
    "Defeat the second tyrant without dying",
    "Defeat the third tyrant without dying",
    "Perform 20 headshots",
    "Perform 50 headshots",
    "Attain a 9 kill combo",
    "Gain a 3 Star ranking in Baggage Mercenary Mode",
    "Gain a 3 Star ranking in Duty Free Mercenary Mode",
    "Gain a 5 Star ranking in Baggage Mercenary Mode",
    "Gain a 5 Star ranking in Duty Free Mercenary Mode",
    "Collect all treasure items",
];

#[derive(Default)]
struct Seen {
    /// The list was looked at.
    started: bool,
    /// Bit n: the player has id n.
    ids: u64,
    /// `unlock` of the control file (ctl.rs), by id.
    test: Vec<u32>,
}

static SEEN: Mutex<Seen> = Mutex::new(Seen { started: false, ids: 0, test: Vec::new() });

impl Seen {
    /// The game's list now: ids that came since the last look, and whether
    /// they were there at the start. (An id that went, "Delete Save Data",
    /// can be earned again.)
    fn look(&mut self, ids: u64) -> (u64, bool) {
        let new = ids & !self.ids;
        let earlier = !self.started;
        (self.started, self.ids) = (true, ids);
        (new, earlier)
    }
}

pub fn hooks() -> [u32; 3] {
    [STEP, WAITING, LOAD_SLOT]
}

/// The ids in the save manager's list.
fn ids(h: &Host) -> Option<u64> {
    let s = h.rd32(SAVE_MANAGER);
    if s == 0 {
        return None;
    }
    let (list, n) = (h.rd32(s + 0x32c), h.rd32(s + 0x330));
    if n > 0 && (list == 0 || n > 1000) {
        return None;
    }
    Some((0..n).map(|i| h.rd32(list + i * 4)).filter(|&id| (1..=LIST.len() as u32).contains(&id)).fold(0, |m, id| m | 1 << id))
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32, frame: u64) {
    match addr {
        STEP => {
            let Some(now) = ids(h) else { return };
            let mut s = SEEN.lock().unwrap();
            if !s.started && h.fs.had_save {
                crate::launcher::save_loaded(frame);
            }
            let (new, earlier) = s.look(now);
            for id in (1..=LIST.len()).filter(|id| new >> id & 1 != 0) {
                let (event, title, ..) = LIST[id - 1];
                if !earlier {
                    println!("achievement unlocked: {title} ({event}), frame {frame}");
                    crate::achievements_ui::earned(id);
                }
                crate::launcher::event(event, frame, earlier);
            }
            if earlier {
                println!("achievements: {} of {} in the save", new.count_ones(), LIST.len());
            }
            // The game's own call, without its condition.
            let test = std::mem::take(&mut s.test);
            drop(s);
            for id in test {
                let (manager, hash) = (c.r[0], LIST[id as usize - 1].3);
                crate::guest_call(c, UNLOCK, &[manager, hash]);
            }
        }
        LOAD_SLOT => crate::launcher::save_loaded(frame),
        _ => {}
    }
}

/// Bit n: the player has id n.
pub fn got() -> u64 {
    SEEN.lock().unwrap().ids
}

/// `unlock` in a control file: the game unlocks this one on its next step.
pub fn unlock(id: u32) {
    if (1..=LIST.len() as u32).contains(&id) {
        SEEN.lock().unwrap().test.push(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_save_had_is_not_new() {
        let mut s = Seen::default();
        assert_eq!(s.look(0b0110), (0b0110, true));
        assert_eq!(s.look(0b0110), (0, false));
        assert_eq!(s.look(0b1110), (0b1000, false));
        // Deleted, and earned again.
        assert_eq!(s.look(0), (0, false));
        assert_eq!(s.look(0b0010), (0b0010, false));
    }

    #[test]
    fn a_new_players_first_one_is_new() {
        let mut s = Seen::default();
        assert_eq!(s.look(0), (0, true));
        assert_eq!(s.look(2), (2, false));
    }

    #[test]
    fn texts_are_the_launchers() {
        let list = include_str!("../../release/achievements-list.json");
        for (a, text) in LIST.iter().zip(TEXTS) {
            assert!(list.contains(a.1) && list.contains(text), "{text}");
        }
    }

    /// The names the game's code uses, where they are known: the hash is djb2
    /// of the lower case name.
    #[test]
    fn hashes_are_the_games_names() {
        let djb = |s: &str| s.bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b.to_ascii_lowercase() as u32));
        let names = [
            (1, "Ch1_Complete"), (11, "Ch11_Complete"), (12, "Health_Maxed"), (13, "Money"), (21, "Completed_Easy"),
            (22, "Completed_Normal"), (23, "Completed_Hard"), (24, "Time"), (25, "Kills"), (26, "Boss_Battle1"),
            (27, "Boss_Battle2"), (28, "Boss_Battle3"), (29, "Headshot_20"), (30, "Headshot_50"), (31, "Max_Combo"),
            (32, "Baggage_3_Star"), (33, "DutyFree_3_Star"), (34, "Baggage_5_Star"), (35, "DutyFree_5_Star"), (36, "All_Treasure"),
        ];
        for (id, name) in names {
            assert_eq!(LIST[id - 1].3, djb(name), "{name}");
        }
        assert_eq!(LIST.iter().map(|l| l.2).sum::<u32>(), 1000);
    }
}
