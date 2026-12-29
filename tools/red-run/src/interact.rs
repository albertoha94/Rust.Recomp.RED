//! The centred interact prompt (mock 7, approved 2026-12-13): while the
//! game offers a context action, the game's own icon (its cell of the HUD
//! icon sheet, with the game's glow) 44 x 44 centred at (240, 258), under it
//! one line "label [key]" on a plate, all centred on x 240. The game's own
//! right-edge icon is hidden for drawing (hud.rs); E / A still tap there.
//!
//! The action comes from the game (action.rs: the text id 0xfd418 returns);
//! the picture and label from the table below. An id not in the table
//! shows the cell the game drew at the right edge (drawing only, hud.rs) with
//! the key alone (no plate).

use crate::gfx::Ui;
use crate::glyphs::{Glyph, PLATE};
use crate::labels::Word;
use crate::palette::{rgba, ACCENT_HI, INK, WHITE};

/// One action: the icon cell (column, row of the 8 x 4 sheet), its label,
/// and whether it is urgent (a zombie grab: red glow, pulse).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub cell: (i32, i32),
    pub label: Option<Word>,
    pub urgent: bool,
}

/// The game's action text ids (djb2 of the lowercased name) -> look. Seen in
/// game memory 2026-12-13: Open (both doors), ClimbUp (ladder), JumpDown
/// (hatch), JumpThrough (window), Take (a pickup), ShakeOff (zombie grab).
/// Kick / ClimbThrough are in the game's code (0xfd418, 0x86294), not seen.
const LOOKS: &[(&str, (i32, i32), Word, bool)] = &[
    ("ID_Ingame_Open", (0, 2), Word::Open, false),
    ("ID_Ingame_ClimbUp", (5, 1), Word::Climb, false),
    ("ID_Ingame_JumpThrough", (1, 2), Word::Jump, false),
    ("ID_Ingame_JumpDown", (4, 0), Word::DropDown, false),
    ("ID_Ingame_ShakeOff", (3, 1), Word::Struggle, true),
    ("ID_Ingame_Take", (2, 3), Word::Take, false),
    ("ID_Ingame_Kick", (4, 1), Word::Kick, false),
    ("ID_Ingame_ClimbThrough", (1, 1), Word::ClimbOver, false),
    ("ID_Ingame_Enter", (0, 2), Word::Enter, false),
    ("ID_Ingame_Exit", (0, 2), Word::Exit, false),
    ("ID_Ingame_Check", (0, 0), Word::Check, false),
    ("ID_Ingame_Talk", (5, 2), Word::Talk, false),
];

pub fn look(id: u32) -> Option<Look> {
    LOOKS
        .iter()
        .find(|l| crate::sound::hash(l.0) == id)
        .map(|&(_, cell, label, urgent)| Look { cell, label: Some(label), urgent })
}

const CX: f32 = 240.0;
const CY: f32 = 258.0;
const D: f32 = 44.0;
const LINE_Y: f32 = 296.0;
const PLATE_Y: f32 = 284.0;
const PLATE_H: f32 = 24.0;
const KEY: f32 = 20.0;
const PAD: f32 = 8.0;
const GAP: f32 = 6.0;
const LABEL: f32 = 16.0;
const FADE: f64 = 0.2;
const BLUE: [f32; 3] = [92.0 / 255.0, 108.0 / 255.0, 236.0 / 255.0];
const RED: [f32; 3] = [214.0 / 255.0, 62.0 / 255.0, 66.0 / 255.0];

/// Fades: the whole group in / out, the icon and label crossfading when the
/// action changes.
pub struct Fade {
    cur: Option<Look>,
    prev: Option<Look>,
    changed: f64,
    vis: f32,
    last: f64,
}

impl Fade {
    pub const fn new() -> Fade {
        Fade { cur: None, prev: None, changed: 0.0, vis: 0.0, last: 0.0 }
    }

    /// One frame: `offered` the action now (None: none), `hidden` while the
    /// game's in-level message or the port's controls picture (F1) is up
    /// (gone at once, no fade; afterwards an action still offered fades in
    /// afresh), `key` the player's Interact (None: it has no button). Returns
    /// the shapes.
    pub fn frame(&mut self, now: f64, offered: Option<Look>, hidden: bool, key: Option<&Glyph>) -> Vec<Ui> {
        let dt = if self.last == 0.0 { 0.0 } else { (now - self.last).clamp(0.0, 0.1) };
        self.last = now;
        if hidden {
            self.vis = 0.0;
            self.prev = None;
            self.cur = offered;
            return Vec::new();
        }
        let step = (dt / FADE) as f32;
        if let Some(l) = offered {
            if self.cur != Some(l) {
                self.prev = if self.vis > 0.0 { self.cur } else { None };
                self.cur = Some(l);
                self.changed = now;
            }
            self.vis = (self.vis + step).min(1.0);
        } else {
            self.vis = (self.vis - step).max(0.0);
        }
        let Some(cur) = self.cur else { return Vec::new() };
        if self.vis <= 0.0 {
            return Vec::new();
        }
        let k = (((now - self.changed) / FADE) as f32).clamp(0.0, 1.0);
        let mut ui = Vec::new();
        match self.prev.filter(|_| k < 1.0) {
            Some(p) => {
                ui.extend(group(p, key).into_iter().map(|u| u.faded(1.0 - k)));
                ui.extend(group(cur, key).into_iter().map(|u| u.faded(k)));
            }
            None => ui.extend(group(cur, key)),
        }
        // The key stays (not crossfaded), the urgent pulse on top.
        ui.extend(key_part(cur, key, now));
        ui.into_iter().map(|u| u.faded(self.vis)).collect()
    }
}

/// The line's plate: x, width (None without label).
fn plate(l: Look, key: Option<&Glyph>) -> Option<(f32, f32)> {
    let t = l.label?.text();
    let w = PAD + crate::gfx::label_width(t, LABEL) + key.map_or(0.0, |k| GAP + key_w(k)) + PAD;
    Some((CX - w / 2.0, w))
}

fn key_w(key: &Glyph) -> f32 {
    key.w_in(PLATE).max(KEY)
}

fn key_at(l: Look, key: &Glyph) -> (f32, f32) {
    match plate(l, Some(key)) {
        Some((x, w)) => (x + w - PAD - key_w(key) / 2.0, LINE_Y),
        None => (CX, LINE_Y),
    }
}

/// The game's glow round an icon `d` across: a soft ring (transparent to
/// 62 %, full at 78 %, gone at 100 % of 1.28 x the icon's radius).
fn ring(ui: &mut Vec<Ui>, at: (f32, f32), d: f32, glow: [f32; 3]) {
    let r = d / 2.0 * 1.28;
    let g = |a: f32| rgba(glow, a);
    ui.push(Ui::Ring(at, r * 0.62, r * 0.78, g(0.0), g(0.95)));
    ui.push(Ui::Ring(at, r * 0.78, r * 0.86, g(0.95), g(0.55)));
    ui.push(Ui::Ring(at, r * 0.86, r, g(0.55), g(0.0)));
}

/// The blue glow of an icon to press (take.rs's tick too).
pub fn glow(ui: &mut Vec<Ui>, at: (f32, f32), d: f32) {
    ring(ui, at, d, BLUE);
}

/// Plate, icon with its glow and disc, label (not the key).
fn group(l: Look, key: Option<&Glyph>) -> Vec<Ui> {
    let glow = if l.urgent { RED } else { BLUE };
    let mut ui = Vec::new();
    if let Some((x, w)) = plate(l, key) {
        ui.push(Ui::Rect([x, PLATE_Y, w, PLATE_H], rgba(INK, if l.urgent { 0.7 } else { 0.5 })));
        ui.push(Ui::Rect([x, PLATE_Y + PLATE_H - 1.0, w, 1.0], rgba(if l.urgent { glow } else { ACCENT_HI }, 1.0)));
    }
    // The glow, then a faint dark disc.
    ring(&mut ui, (CX, CY), D, glow);
    ui.push(Ui::Circle((CX, CY), D / 2.0 * 0.86, rgba(INK, 0.35)));
    let (c, rw) = l.cell;
    ui.push(Ui::Icon([CX - D / 2.0, CY - D / 2.0, D, D], [c as f32 * 64.0, rw as f32 * 64.0, 64.0, 64.0], rgba(WHITE, 0.86)));
    if let (Some(t), Some((x, _))) = (l.label, plate(l, key)) {
        ui.push(Ui::Label((x + PAD, LINE_Y), t.text().into(), LABEL, rgba(WHITE, 1.0)));
    }
    ui
}

/// The key / button (20 tall) and, urgent, a red ring pulsing out of it 3
/// times a second.
fn key_part(l: Look, key: Option<&Glyph>, now: f64) -> Vec<Ui> {
    let Some(key) = key else { return Vec::new() };
    let at = key_at(l, key);
    let mut ui = Vec::new();
    if l.urgent {
        let p = ((now * 3.0).fract()) as f32;
        let r = KEY / 2.0 + 6.0 * p;
        ui.push(Ui::Ring(at, r, r + 1.5, rgba(RED, 0.6 * (1.0 - p)), rgba(RED, 0.6 * (1.0 - p))));
    }
    key.draw_in(&mut ui, at, PLATE);
    ui
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_while_message_then_fades_in() {
        let door = look(0x10db9433);
        let mut f = Fade::new();
        let key = None;
        for i in 0..20 {
            f.frame(1.0 + i as f64 / 60.0, door, false, key);
        }
        assert!(!f.frame(1.4, door, false, key).is_empty());
        // The message: nothing at once, nothing while it stays.
        assert!(f.frame(1.41, door, true, key).is_empty());
        assert!(f.frame(2.0, door, true, key).is_empty());
        // Closed: fades in from nothing over 0.2 s.
        let alpha = |ui: &[Ui]| ui.iter().find_map(|u| if let Ui::Icon(_, _, c) = u { Some(c[3]) } else { None }).unwrap();
        let first = f.frame(2.05, door, false, key);
        assert!(alpha(&first) < 0.86 * 0.5);
        for i in 1..20 {
            f.frame(2.05 + i as f64 / 60.0, door, false, key);
        }
        assert!((alpha(&f.frame(2.5, door, false, key)) - 0.86).abs() < 1e-3);
    }

    #[test]
    fn fades_out_as_it_was_over_12_frames() {
        // The action used (E: ladder climb): nothing offered from the next
        // frame; the prompt fades out over 0.2 s with its label, no cut.
        let climb = look(0xd37915cd);
        let mut f = Fade::new();
        let key = None;
        for i in 0..20 {
            f.frame(1.0 + i as f64 / 60.0, climb, false, key);
        }
        let alpha = |ui: &[Ui]| ui.iter().find_map(|u| if let Ui::Icon(_, _, c) = u { Some(c[3]) } else { None });
        let label = |ui: &[Ui]| ui.iter().find_map(|u| if let Ui::Label(_, t, _, _) = u { Some(t.clone()) } else { None });
        let mut last = 0.86;
        let mut shown = 0;
        for i in 1..=14 {
            let ui = f.frame(1.0 + (19 + i) as f64 / 60.0, None, false, key);
            if let Some(a) = alpha(&ui) {
                assert!(a < last, "frame {i}: {a} not below {last}");
                assert_eq!(label(&ui).as_deref(), Some("Climb"));
                last = a;
                shown += 1;
            }
        }
        assert!((10..=12).contains(&shown), "{shown} frames");
    }

    #[test]
    fn ids_seen_in_game_memory() {
        // The hashes 0xfd418 returned (RED_INPUTLOG "action id"), 2026-12-13.
        assert_eq!(look(0x10db9433).unwrap().label, Some(Word::Open));
        assert_eq!(look(0xd37915cd).unwrap().label, Some(Word::Climb));
        assert_eq!(look(0x1ec0c9be).unwrap().label, Some(Word::Jump));
        assert_eq!(look(0x76c0b0f5).unwrap().label, Some(Word::DropDown));
        assert_eq!(look(0x10de1306).unwrap().label, Some(Word::Take));
        assert!(look(0xc0043f28).unwrap().urgent);
        // 2026-12-19.
        assert_eq!(look(0x2b984bdf).unwrap().label, Some(Word::Enter));
        assert_eq!(look(0x10d63afb).unwrap().label, Some(Word::Exit));
        assert_eq!(look(0x2b70907f).unwrap().label, Some(Word::Check));
        assert_eq!(look(0x10de132d).unwrap().label, Some(Word::Talk));
        assert_eq!(look(0x8c25c90e), None); // ID_Ingame_Use: no label
    }
}
