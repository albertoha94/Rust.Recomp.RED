//! Settings' three sliders by Left / Right (2026-12-15), at the title and in
//! the phone (the same page).
//!
//! Each slider is bound to a whole number in the save manager's settings
//! (`*(0x238d18) + 0x208`: music, sound, brightness). The binding `B`: +8 the
//! number's address, +0xc / +0x10 its lowest and highest (0..9 the volumes,
//! 0..15 brightness), +0x18 the game's setter (r0: the new number; it keeps
//! it, applies it and plays the volume's sample sound). Every step of the
//! page 0x10aaec(B) puts the slider where its number is. So a key calls the
//! setter, as a touch on the slider ends up doing, and the game does the rest.

use crate::{Cpu, Host};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

/// Puts a slider where its number is (r0: the binding), every step.
const SYNC: u32 = 0x10aaec;
/// The setters (Thumb), in the order of the page's rows.
const SETTERS: [u32; 3] = [0x8e2b0, 0x8e474, 0x8e370];

/// Levels to move each slider by, asked by input.rs.
static MOVE: [AtomicI32; 3] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
/// Where each one is: 1 at its lowest, 2 at its highest, 0 between.
static END: [AtomicI32; 3] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];

pub fn hooks() -> [u32; 1] {
    [SYNC]
}

/// The slider of a Settings row (screens.rs: the first four), if it is one.
/// The last is the port's own (mouse_speed.rs).
pub fn of(row: &str) -> Option<usize> {
    ["SFX Volume", "Music Volume", "Brightness", crate::mouse_speed::NAME].iter().position(|n| *n == row)
}

/// Whether slider `i` can go a level down (-1) or up (1).
pub fn can_move(i: usize, by: i32) -> bool {
    if i == END.len() {
        return crate::mouse_speed::can_move(by);
    }
    END[i].load(Relaxed) != if by < 0 { 1 } else { 2 }
}

/// Moves slider `i` a level down (-1) or up (1), on the page's next step.
pub fn move_by(i: usize, by: i32) {
    match MOVE.get(i) {
        Some(m) => m.store(by, Relaxed),
        None => crate::mouse_speed::move_by(by),
    }
}

/// The next number, inside the slider's range.
fn next(v: i32, by: i32, lo: i32, hi: i32) -> i32 {
    (v + by).clamp(lo, hi)
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    if addr != SYNC {
        return;
    }
    let b = c.r[0];
    let setter = h.rd32(b + 0x18);
    let Some(i) = SETTERS.iter().position(|s| *s == setter & !1) else { return };
    let value = h.rd32(b + 8);
    let (lo, hi) = (h.rd32(b + 0xc) as i32, h.rd32(b + 0x10) as i32);
    let by = MOVE[i].swap(0, Relaxed);
    let v = h.rd32(value) as i32;
    let n = next(v, by, lo, hi);
    if n != v {
        crate::guest_call(c, setter & !1, &[n as u32]);
        crate::input::log_line(&format!("slider {i}: {v} -> {}", h.rd32(value) as i32));
    }
    let v = h.rd32(value) as i32;
    END[i].store(if v <= lo { 1 } else if v >= hi { 2 } else { 0 }, Relaxed);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_slider_stops_at_both_ends() {
        assert_eq!(super::next(3, 1, 0, 9), 4);
        assert_eq!(super::next(9, 1, 0, 9), 9);
        assert_eq!(super::next(0, -1, 0, 9), 0);
        assert_eq!(super::next(14, 1, 0, 15), 15);
    }

    #[test]
    fn the_rows_are_the_pages() {
        for s in [&crate::screens::SETTINGS, &crate::screens::PHONE_SETTINGS] {
            let found: Vec<_> = s.buttons.iter().map(|b| super::of(b.name)).collect();
            assert_eq!(found, [Some(0), Some(1), Some(2), Some(3), None, None, None]);
            assert!(s.adjust);
        }
    }
}
