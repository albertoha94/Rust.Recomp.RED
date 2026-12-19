//! "Recomp by albertoha94" on the title, one line above the game's own two
//! ("(c)2008 C/RECGFP", "powered by Airplay SDK"; the user, 2026-12-18, mock
//! approved the same day).
//!
//! The game writes its two lines in one draw with its small font (a 256 x 32
//! sheet, textures.rs `small_font_tex`). The port's line goes in right before
//! that draw, with the same matrices, texture, blending and colour, so it is
//! there when theirs are and in no other place, fades as they do, and is under
//! whatever is drawn over them. The sheet has every letter needed but the "4":
//! that one is the port's (dots below), enlarged as the port enlarges the
//! sheet. Nothing of the game's is kept here, only where its letters are.

use crate::gles::{gl21compat_raw as gl21, gles11_raw as gles11, GLES};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const TEXT: &str = "Recomp by albertoha94";
/// A line's height and the space's width (points; a texel of the sheet is a
/// point).
const LINE: f32 = 11.0;
const SPACE: f32 = 4.0;
/// The game's units for its 2D text: the 480 x 320 picture is 1 wide and 1
/// high, (0, 0) its middle.
const PICTURE: (f32, f32) = (480.0, 320.0);
/// The top of the game's first line and the bottom of its second.
const TOP: f32 = 297.0;
const BOTTOM: f32 = 319.0;
/// Its texture coordinates: 4096 across the sheet.
const SHEET: (f32, f32) = (256.0, 32.0);
const ONE: f32 = 4096.0;

/// The letters in the sheet: x, the cell's width (with the gap), the line.
const LETTERS: [(char, f32, f32, f32); 14] = [
    ('R', 126.0, 6.0, 0.0),
    ('a', 147.0, 6.0, 0.0),
    ('b', 154.0, 6.0, 0.0),
    ('c', 161.0, 6.0, 0.0),
    ('e', 175.0, 6.0, 0.0),
    ('h', 195.0, 6.0, 0.0),
    ('l', 212.0, 2.0, 0.0),
    ('m', 215.0, 6.0, 0.0),
    ('o', 229.0, 6.0, 0.0),
    ('p', 236.0, 6.0, 0.0),
    ('r', 250.0, 5.0, 0.0),
    ('9', 38.0, 5.0, 0.0),
    ('t', 7.0, 5.0, 1.0),
    ('y', 34.0, 6.0, 1.0),
];

/// The "4", on the capitals' lines (1 to 9 of the cell).
const FOUR: [&str; 9] = ["...#.", "..##.", ".#.#.", ".#.#.", "#..#.", "#..#.", "#####", "...#.", "...#."];
/// Its picture's size (texels), the dots starting at (1, 1) of it.
const FOUR_SIZE: (u32, u32) = (8, 12);
static FOUR_TEX: AtomicU32 = AtomicU32::new(0);

/// A letter's cell; the "4" isn't in the sheet.
fn letter(ch: char) -> Option<(f32, f32, f32)> {
    LETTERS.iter().find(|l| l.0 == ch).map(|l| (l.1, l.2, l.3))
}

/// Each letter and its left edge (points), and the line's end.
fn places() -> (Vec<(char, f32)>, f32) {
    let mut x = 0.0;
    let mut v = Vec::new();
    for ch in TEXT.chars() {
        if ch != ' ' {
            v.push((ch, x));
        }
        x += if ch == ' ' { SPACE } else { letter(ch).map_or(6.0, |l| l.1) };
    }
    // Without the last letter's gap; centred on whole points.
    let left = ((480.0 - (x - 1.0)) / 2.0).round();
    (v.into_iter().map(|(c, at)| (c, at + left)).collect(), x - 1.0 + left)
}

/// These vertices (the game's units, y down) are its two lines.
fn is_the_lines(points: &[(f32, f32)]) -> bool {
    let near = |v: f32, want: f32| ((v + 0.5) * PICTURE.1 - want).abs() < 0.6;
    let (lo, hi) = points.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p.1), h.max(p.1)));
    points.len() >= 100 && near(lo, TOP) && near(hi, BOTTOM) && points.iter().all(|p| p.0.abs() < 0.2)
}

/// The "4" as a picture of the port's, made as the sheet is enlarged.
unsafe fn four(g: &mut dyn GLES) -> u32 {
    let t = FOUR_TEX.load(Relaxed);
    if t != 0 {
        return t;
    }
    let (w, h) = FOUR_SIZE;
    let mut px = vec![0u8; (w * h * 4) as usize];
    for (y, row) in FOUR.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|d| d.1 == b'#') {
            let at = 4 * ((y + 1) * w as usize + x + 1);
            px[at..at + 4].fill(255);
        }
    }
    let mut t = 0;
    let mut align = 4;
    gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut align);
    gl21::GenTextures(1, &mut t);
    gl21::BindTexture(gl21::TEXTURE_2D, t);
    for wrap in [gl21::TEXTURE_WRAP_S, gl21::TEXTURE_WRAP_T] {
        gl21::TexParameteri(gl21::TEXTURE_2D, wrap, gl21::CLAMP_TO_EDGE as _);
    }
    crate::textures::upload_font(g, w, h, &px);
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, align);
    FOUR_TEX.store(t, Relaxed);
    t
}

/// The game is about to draw with the small font (texture `tex`, bound):
/// `points` are the draw's vertices, `colour` its first one's.
///
/// # Safety
/// The GL context is current, the state is the one the draw will use.
pub unsafe fn before(g: &mut dyn GLES, tex: u32, points: &[(f32, f32)], colour: [f32; 4]) {
    if !is_the_lines(points) {
        return;
    }
    // (Only on the title, a few asks of the driver a frame.)
    let mut old = [1f32; 4];
    g.GetFloatv(gles11::CURRENT_COLOR, old.as_mut_ptr());
    let four = four(g);
    // The game draws its lines clipped to their own box (glScissor): the one
    // above them is outside it.
    let clipped = gl21::IsEnabled(gl21::SCISSOR_TEST) != 0;
    if clipped {
        gl21::Disable(gl21::SCISSOR_TEST);
    }
    let top = TOP - LINE;
    let quad = |x: f32, w: f32, (u0, v0, u1, v1): (f32, f32, f32, f32), y: f32, h: f32| {
        for (px, py, u, v) in [(x, y, u0, v0), (x, y + h, u0, v1), (x + w, y + h, u1, v1), (x + w, y, u1, v0)] {
            gl21::TexCoord2f(u * ONE, v * ONE);
            gl21::Vertex3f(px / PICTURE.0 - 0.5, py / PICTURE.1 - 0.5, 0.5);
        }
    };
    gl21::BindTexture(gl21::TEXTURE_2D, tex);
    let (letters, _) = places();
    gl21::Begin(gl21::QUADS);
    gl21::Color4f(colour[0], colour[1], colour[2], colour[3]);
    for (ch, x) in &letters {
        if let Some((sx, w, line)) = letter(*ch) {
            let (u, v) = (sx / SHEET.0, line * LINE / SHEET.1);
            quad(*x, w, (u, v, u + w / SHEET.0, v + LINE / SHEET.1), top, LINE);
        }
    }
    gl21::End();
    gl21::BindTexture(gl21::TEXTURE_2D, four);
    gl21::Begin(gl21::QUADS);
    gl21::Color4f(colour[0], colour[1], colour[2], colour[3]);
    for (_, x) in letters.iter().filter(|l| letter(l.0).is_none()) {
        // Its dot (1, 1) is the cell's (0, 1).
        let (w, h) = (FOUR_SIZE.0 as f32, FOUR_SIZE.1 as f32);
        quad(x - 1.0, w, (0.0, 0.0, 1.0, 1.0), top, h);
    }
    gl21::End();
    gl21::BindTexture(gl21::TEXTURE_2D, tex);
    gl21::Color4f(old[0], old[1], old[2], old[3]);
    if clipped {
        gl21::Enable(gl21::SCISSOR_TEST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As in the mock: 114 wide, centred, each letter where it is there.
    #[test]
    fn letters_where_the_mock_has_them() {
        let (v, end) = places();
        let at: Vec<f32> = v.iter().map(|l| l.1 - 183.0).collect();
        assert_eq!(at, [0.0, 6.0, 12.0, 18.0, 24.0, 30.0, 40.0, 46.0, 56.0, 62.0, 64.0, 70.0, 76.0, 81.0, 86.0, 92.0, 98.0, 104.0, 109.0]);
        assert_eq!((v[0].1, end), (183.0, 297.0));
        // Every letter but the 4 is in the sheet.
        assert!(v.iter().all(|l| letter(l.0).is_some() == (l.0 != '4')));
    }

    #[test]
    fn only_the_games_two_lines() {
        let line = |y: f32, n: usize| (0..n).map(move |i| ((i as f32 - 30.0) / 480.0, y / 320.0 - 0.5));
        let both: Vec<_> = line(297.0, 60).chain(line(319.0, 60)).collect();
        assert!(is_the_lines(&both));
        assert!(!is_the_lines(&both[..60]));
        let higher: Vec<_> = line(200.0, 60).chain(line(222.0, 60)).collect();
        assert!(!is_the_lines(&higher));
    }
}
