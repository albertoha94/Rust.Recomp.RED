//! The game's countdown ("03' 04" 66": the cargo hold, the V.I.P. plane, the
//! burning plane) moved from the middle of the picture, where the port's
//! interact prompt covers it, to under the health bar (layout A of
//! `build/review-2026-12-14/mocks-timer-names`, 2026-12-19).
//!
//! The game draws it in the same six draws wherever it runs (2026-12-19): the
//! dark plate's left end, middle and right end (no texture), from (165, 236)
//! to (315, 272), then the minutes, seconds and hundredths inside it. Those
//! are recognised by their place, while the game's own count runs, and drawn
//! smaller and higher up through a changed projection. Mercenary's clock is
//! another one, at the top, and stays.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// The run of the story (0x238d80): its class, and +0x40 the time left (ms).
const RUN: u32 = 0x238d80;
const STORY_RUN: u32 = 0x123c28;

/// The plate's pieces: their left and right sides; top and bottom.
const PIECES: [(f32, f32); 3] = [(165.0, 175.0), (175.0, 305.0), (305.0, 315.0)];
const TOP: f32 = 236.0;
const BOTTOM: f32 = 272.0;
/// Its centre, where that goes, and its size there.
const FROM: (f32, f32) = (240.0, 254.0);
const TO: (f32, f32) = (441.0, 58.0);
const SCALE: f32 = 0.66;

/// The last frame the count ran, and the plate was drawn (+1; 0: never).
static RAN: AtomicU64 = AtomicU64::new(0);
static PLATE: AtomicU64 = AtomicU64::new(0);

/// The count runs, or ran in the last two seconds (it stands at zero a
/// moment before the end).
fn running(frame: u64) -> bool {
    let h = crate::host_mut();
    let r = h.rd32(RUN);
    if r >= 0x4000_0000 && h.rd32(r) == STORY_RUN && h.rd32(r + 0x40) as i32 > 0 {
        RAN.store(frame + 1, Relaxed);
    }
    let last = RAN.load(Relaxed);
    last != 0 && last + 120 > frame
}

#[derive(PartialEq, Debug)]
enum Part {
    Plate,
    Digits,
}

/// Which part of the countdown a draw covering `b` (left, top, right, bottom;
/// landscape points) is.
fn part(b: [f32; 4], textured: bool) -> Option<Part> {
    let near = |a: f32, b: f32| (a - b).abs() < 0.6;
    if !textured {
        let plate = near(b[1], TOP) && near(b[3], BOTTOM) && PIECES.iter().any(|p| near(b[0], p.0) && near(b[2], p.1));
        return plate.then_some(Part::Plate);
    }
    (b[0] > PIECES[0].0 && b[2] < PIECES[2].1 && b[1] > TOP && b[3] < BOTTOM).then_some(Part::Digits)
}

/// The projection to draw the vertices `idx` with instead of `pr`, if they are
/// the countdown's.
///
/// # Safety
/// As `hud::filter`.
pub unsafe fn moved(textured: bool, idx: &[u32], rotation: f32, mvp: &mut dyn FnMut() -> ([f32; 16], [f32; 16])) -> Option<[f32; 16]> {
    let frame = crate::frames();
    // A plate piece is one quad, a pair of digits with its mark three.
    if idx.len() > 24 || (!textured && idx.len() != 6) || (textured && PLATE.load(Relaxed) != frame + 1) || !running(frame) {
        return None;
    }
    let (mv, pr) = mvp();
    if part(crate::hud::bounds(idx, rotation, &mv, &pr)?, textured)? == Part::Plate {
        PLATE.store(frame + 1, Relaxed);
    }
    Some(shifted(&pr, rotation))
}

/// `pr` with what it shows scaled about FROM and put at TO.
fn shifted(pr: &[f32; 16], rotation: f32) -> [f32; 16] {
    // In the presented picture's own units (-1 to 1, up), then turned back to
    // the game's portrait ones. The scale is the same either way.
    let ndc = |p: (f32, f32)| (p.0 / 240.0 - 1.0, 1.0 - p.1 / 160.0);
    let (f, t) = (ndc(FROM), ndc(TO));
    let (dx, dy) = (t.0 - SCALE * f.0, t.1 - SCALE * f.1);
    let (s, c) = rotation.to_radians().sin_cos();
    let (dx, dy) = (dx * c + dy * s, dy * c - dx * s);
    let mut m = *pr;
    for k in 0..4 {
        let w = pr[k * 4 + 3];
        m[k * 4] = SCALE * pr[k * 4] + dx * w;
        m[k * 4 + 1] = SCALE * pr[k * 4 + 1] + dy * w;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts() {
        assert_eq!(part([165.0, 236.0, 175.0, 272.0], false), Some(Part::Plate));
        assert_eq!(part([175.0, 236.0, 305.0, 272.0], false), Some(Part::Plate));
        assert_eq!(part([220.0, 241.0, 251.0, 265.0], true), Some(Part::Digits));
        // A wider plate (a room's name), the health bar's.
        assert_eq!(part([140.0, 236.0, 150.0, 272.0], false), None);
        assert_eq!(part([175.0, 230.0, 305.0, 272.0], false), None);
        assert_eq!(part([150.0, 241.0, 251.0, 265.0], true), None);
    }

    #[test]
    fn lands_under_the_bar() {
        let id: [f32; 16] = std::array::from_fn(|i| if i % 5 == 0 { 1.0 } else { 0.0 });
        for r in [0.0f32, 90.0, -90.0] {
            let m = shifted(&id, r);
            // A landscape point through the portrait units and back.
            let (s, c) = r.to_radians().sin_cos();
            let go = |x: f32, y: f32| {
                let (px, py) = (x / 240.0 - 1.0, 1.0 - y / 160.0);
                let (nx, ny) = (px * c + py * s, py * c - px * s);
                let (qx, qy) = (m[0] * nx + m[12], m[5] * ny + m[13]);
                ((qx * c - qy * s + 1.0) * 240.0, (1.0 - (qx * s + qy * c)) * 160.0)
            };
            let (a, b) = (go(240.0, 254.0), go(315.0, 236.0));
            assert!((a.0 - 441.0).abs() < 0.01 && (a.1 - 58.0).abs() < 0.01, "{a:?}");
            assert!((b.0 - 490.5).abs() < 0.01 && (b.1 - 46.12).abs() < 0.01, "{b:?}");
        }
    }
}
