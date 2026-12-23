//! "TREASURES 5/17" on the phone's Map page, in the light bar between the
//! health and the money (spec `docs/design/treasure-counter-2026-12-23.md`,
//! look A1, approved by the user 2026-12-23): the treasures taken in this
//! playthrough, from the start of the story.
//!
//! Both numbers are the game's. Taking a treasure (0x9b0a0) adds 1 to the
//! byte S+0xdc (S = *(0x238d18), the running record: New Game has 0, a save
//! its own), then unlocks "Leon, Kleptomaniac" once that is not below the
//! game variable AchTreasureCount (17). The variable is asked for as the Map
//! opens, as the game does it; the count is read as the frame is drawn, like
//! the rest of the page (pda.rs). The game takes 10 if it has no such
//! variable: the port then writes nothing, a guessed number would be worse.
//!
//! Only in the story: the mode object *(0x238d80) says which mode runs
//! (virtual +0x34), and Mercenary mode has no treasures.

use crate::gfx::Ui;
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const SAVE_MANAGER: u32 = 0x238d18;
const COUNT: u32 = 0xdc;
/// The game's variables: virtual +0x5c (this, name, 1) finds one, its value
/// is at +0x10.
const VARIABLES: u32 = 0x238cf8;
const FIND: u32 = 0x5c;
/// "AchTreasureCount" in the game's own code, where 0x9b0a0 has it from.
const TOTAL_NAME: u32 = 0x9b0fc;
const MODE: u32 = 0x238d80;
const MODE_KIND: u32 = 0x34;
const STORY: u32 = 1;

/// The game's last pass (0x92ba8, 0x9bdb4) puts Brightness over its picture:
/// the scale (2048: as drawn; below 0: no pass) of the object *(0x238d1c).
/// It does so only with this bit of the screen's flags, **(0x237484).
const BRIGHTNESS: (u32, u32) = (0x238d1c, 0x198);
const SCREEN: u32 = 0x237484;
const HAS_BRIGHTNESS: u32 = 1 << 10;
const AS_DRAWN: i32 = 2048;
/// The setting of a new game (5 of 0 to 15).
const NORMAL: i32 = 0x733;

/// Left edge, middle and size (against the menu font's) of the line, and its
/// colour, the money's at normal Brightness.
const AT: (f32, f32) = (166.0, 46.0);
const K: f32 = 0.78;
const INK: [f32; 4] = [19.0 / 255.0, 44.0 / 255.0, 45.0 / 255.0, 1.0];

/// In the order of tutorial.rs's languages: English, French, Italian,
/// German, Spanish.
const WORDS: [&str; 5] = ["TREASURES", "TRÉSORS", "TESORI", "SCHÄTZE", "TESOROS"];

/// `part` (0 to 1) of a colour the game draws, as Brightness `scale` leaves it
/// on the screen: darker by a factor or lighter by an amount, in the game's
/// own steps (0x9bdb4). The 2 and the 1.5 are measured (the money at all 16
/// settings, 2026-12-23).
fn lit(part: f32, scale: i32) -> f32 {
    let step = |by: i32| ((by * 510) >> 12).min(255) as f32 / 255.0;
    match scale {
        i32::MIN..=-1 => part,
        s if s <= AS_DRAWN => (part * (1.0 - 2.0 * step(AS_DRAWN - s))).max(0.0),
        s => (part + 1.5 * step(s.min(2 * AS_DRAWN) - AS_DRAWN)).min(1.0),
    }
}

/// The money's ink on the screen: the line is drawn over the game's picture,
/// after its Brightness.
fn ink(scale: i32) -> [f32; 4] {
    let normal = lit(1.0, NORMAL);
    let [r, g, b, a] = INK;
    let on = |v: f32| lit(v / normal, scale);
    [on(r), on(g), on(b), a]
}

fn brightness(h: &Host) -> i32 {
    let there = |at: u32| Some(h.rd32(at)).filter(|&p| p != 0);
    let on = there(SCREEN).is_some_and(|p| h.rd32(p) & HAS_BRIGHTNESS != 0);
    match there(BRIGHTNESS.0) {
        Some(p) if on => h.rd32(p + BRIGHTNESS.1) as i32,
        _ => -1,
    }
}

/// How many there are; 0: not known, or not in the story.
static TOTAL: AtomicU32 = AtomicU32::new(0);

/// Calls virtual `slot` of the object at `at`; None if there is none.
fn ask(h: &Host, c: &mut Cpu, at: u32, slot: u32, args: &[u32]) -> Option<u32> {
    let object = Some(h.rd32(at)).filter(|&o| o != 0)?;
    let table = Some(h.rd32(object)).filter(|&t| t != 0)?;
    let f = Some(h.rd32(table + slot)).filter(|&f| f != 0)?;
    let mut all = vec![object];
    all.extend(args);
    Some(crate::guest_call(c, f, &all))
}

/// The Map opens (game thread).
pub fn opened(h: &Host, c: &mut Cpu) {
    let story = ask(h, c, MODE, MODE_KIND, &[]) == Some(STORY);
    let var = if story { ask(h, c, VARIABLES, FIND, &[TOTAL_NAME, 1]).unwrap_or(0) } else { 0 };
    let total = if var == 0 { 0 } else { h.rd32(var + 0x10) };
    TOTAL.store(total, Relaxed);
}

/// The line, or none: a total nobody knows, or more taken than there are.
fn text(language: usize, count: u32, total: u32) -> Option<String> {
    let known = (1..=u8::MAX as u32).contains(&total) && count <= total;
    known.then(|| format!("{} {count}/{total}", WORDS.get(language).unwrap_or(&WORDS[0])))
}

/// What to draw on the Map in the frame being presented.
pub fn line(h: &Host) -> Option<Ui> {
    let s = Some(h.rd32(SAVE_MANAGER)).filter(|&s| s != 0)?;
    // (A language the port has no word for gets the English one.)
    let language = crate::tutorial::language(h).unwrap_or(0);
    let text = text(language, h.rd8(s + COUNT) as u32, TOTAL.load(Relaxed))?;
    Some(Ui::GameSet(AT, text, K, ink(brightness(h))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_and_the_numbers() {
        assert_eq!(text(0, 0, 17).as_deref(), Some("TREASURES 0/17"));
        assert_eq!(text(1, 5, 17).as_deref(), Some("TRÉSORS 5/17"));
        assert_eq!(text(2, 10, 17).as_deref(), Some("TESORI 10/17"));
        assert_eq!(text(3, 12, 17).as_deref(), Some("SCHÄTZE 12/17"));
        assert_eq!(text(4, 17, 17).as_deref(), Some("TESOROS 17/17"));
        assert_eq!(text(9, 1, 17).as_deref(), Some("TREASURES 1/17"));
    }

    #[test]
    fn never_a_guessed_number() {
        for (count, total) in [(0, 0), (3, 0), (18, 17), (255, 17), (0, u32::MAX), (0, 256)] {
            assert_eq!(text(0, count, total), None, "{count}/{total}");
        }
    }

    /// Between the health's frame (its end: x 157) and the money. The game
    /// stops at 99999 (from x 356); even "$444444" starts at x 332.
    #[test]
    fn it_fits_the_bar_in_every_language() {
        for language in 0..WORDS.len() {
            let t = text(language, 12, 17).unwrap();
            let (letters, w) = crate::gamefont::set(&t);
            assert_eq!(letters.len(), t.chars().count() - 1, "{t}: a letter without a picture");
            assert!(AT.0 > 157.0 + 8.0 && AT.0 + w * K < 332.0 - 10.0, "{t}: ends {}", AT.0 + w * K);
        }
    }

    /// Against the money on the screen (darkest pixel, 1080p, hidden run) at
    /// each of the 16 settings: scale, red, green, blue.
    #[test]
    fn the_moneys_ink_at_every_brightness() {
        let money = [
            (0x5de, 11, 26, 27), (0x622, 13, 29, 30), (0x666, 14, 33, 34), (0x6aa, 16, 36, 38),
            (0x6ef, 18, 40, 42), (0x733, 19, 44, 45), (0x777, 21, 47, 49), (0x7bb, 23, 51, 53),
            (0x800, 24, 54, 56), (0x844, 35, 65, 67), (0x888, 47, 77, 79), (0x8cc, 61, 91, 93),
            (0x911, 73, 103, 105), (0x955, 86, 116, 118), (0x999, 98, 128, 130), (0x9dd, 112, 142, 144),
        ];
        for (scale, r, g, b) in money {
            let i = ink(scale).map(|v| v * 255.0);
            for (ours, theirs) in i.into_iter().zip([r, g, b]) {
                assert!((ours - theirs as f32).abs() <= 2.0, "{scale:#x}: {i:?}");
            }
        }
        // As approved at the normal setting.
        assert_eq!(ink(NORMAL).map(|v| (v * 255.0).round()), [19.0, 44.0, 45.0, 255.0]);
    }
}
