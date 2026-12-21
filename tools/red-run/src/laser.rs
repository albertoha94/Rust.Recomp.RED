//! The laser sight's colour (Recomp settings > Laser color, `--laser=`): the
//! beam and the dot while Leon aims. Red, the game's, changes nothing.
//!
//! A weapon `W` (its step 0xe5ca8, every step it is out) has two models:
//! - the beam (*(W+0x290), "sight"): drawn additive in white with a texture of
//!   its own, 16 x 2, the same one for every weapon with a laser (checked with
//!   the six of Mercenary mode, 2026-12-21). Its texels are recoloured in
//!   place, as the game uploads them and when the colour changes;
//! - the dot (*(W+0x28c), "sight_spot"): a fan without a texture, its middle
//!   in the colour `LaserSpotColour` (255, 80, 80), which the game puts in the
//!   model's data (+0x24, +0x28, then +0x20) when it makes the weapon. The
//!   port writes the chosen colour there.
//!
//! Only the red part of a colour moves (r - max(g, b)), so white and grey
//! parts, brightness and shape stay the game's.

use crate::gles::{gl21compat_raw as gl21, gles11_raw as gles11, GLES};
use crate::{Cpu, Host};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

/// The colours, by the name settings.json and `--laser=` use, and what the
/// red part becomes (RE4's); the first is the game's own.
pub const COLOURS: [(&str, [f32; 3]); 4] = [
    ("red", [1.0, 0.0, 0.0]),
    ("blue", [0.16, 0.47, 1.0]),
    ("green", [0.16, 1.0, 0.31]),
    ("yellow", [1.0, 0.9, 0.16]),
];

/// `--laser=NAME` (any case).
pub fn by_name(name: &str) -> Option<i32> {
    COLOURS.iter().position(|c| c.0.eq_ignore_ascii_case(name.trim())).map(|i| i as i32)
}

/// Index into COLOURS.
static COLOUR: AtomicU8 = AtomicU8::new(0);
/// The beam's texels aren't in the chosen colour yet.
static STALE: AtomicBool = AtomicBool::new(false);
/// The dot's colour as the game set it (0: not seen yet).
static DOT: AtomicU32 = AtomicU32::new(0);

/// Uses this colour (index in COLOURS) from now on.
pub fn choose(i: i32) {
    if COLOUR.swap(i as u8, Relaxed) != i as u8 {
        STALE.store(true, Relaxed);
        println!("laser sight: {}", COLOURS[i as usize].0);
    }
}

/// One RGB colour (0 to 1) with its red part moved to `to`.
fn shift(rgb: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    let e = (rgb[0] - rgb[1].max(rgb[2])).max(0.0);
    let base = [rgb[0] - e, rgb[1], rgb[2]];
    std::array::from_fn(|k| (base[k] + e * to[k]).clamp(0.0, 1.0))
}

/// The same for bytes, in colour `i`.
fn shifted(p: [u8; 3], i: u8) -> [u8; 3] {
    if i == 0 {
        return p;
    }
    shift(p.map(|v| v as f32 / 255.0), COLOURS[i as usize].1).map(|v| (v * 255.0).round() as u8)
}

// -------------------------------------------------------------- the dot

const WEAPON: u32 = 0xe5ca8;
const SPOT: u32 = 0x28c;

pub fn hooks() -> [u32; 1] {
    [WEAPON]
}

/// The dot's colour as the game keeps it (R in the lowest byte).
fn word(w: u32, i: u8) -> u32 {
    let b = w.to_le_bytes();
    let [r, g, bl] = shifted([b[0], b[1], b[2]], i);
    u32::from_le_bytes([r, g, bl, b[3]])
}

pub fn on_enter(h: &Host, c: &mut Cpu, addr: u32) {
    if addr != WEAPON {
        return;
    }
    let ok = |a: u32| a >= 0x4000_0000 && a & 3 == 0;
    // The weapon's model, its instance, its data.
    let mut a = c.r[0] + SPOT;
    for next in [0x24, 0x28, 0x20] {
        a = h.rd32(a);
        if !ok(a) {
            return;
        }
        a += next;
    }
    let now = h.rd32(a);
    // Another than the port's own: the game's (a weapon it just made).
    let known = DOT.load(Relaxed);
    if known == 0 || !(0..COLOURS.len() as u8).any(|i| word(known, i) == now) {
        DOT.store(now, Relaxed);
    }
    let want = word(DOT.load(Relaxed), COLOUR.load(Relaxed));
    if now != want {
        h.wr32(a, want);
    }
}

// ------------------------------------------------------------- the beam

/// The beam's picture (textures.rs `hash`).
pub const BEAM: u64 = 0x18c0_10f0_cd99_90f7;

/// Its GL name, and its levels as the game uploaded them (width, height, RGBA).
struct Beam {
    tex: u32,
    levels: Vec<(i32, i32, Vec<u8>)>,
}

static BEAM_TEX: Mutex<Beam> = Mutex::new(Beam { tex: 0, levels: Vec::new() });

/// The game uploaded a level of the bound texture `tex`; `beam`: level 0 is
/// the beam's picture. Its smaller levels follow in the same texture.
///
/// # Safety
/// The GL context is current.
pub unsafe fn on_upload(g: &mut dyn GLES, tex: u32, level: i32, beam: bool, w: u32, h: u32) {
    let mut b = BEAM_TEX.lock().unwrap();
    if level == 0 {
        if beam {
            *b = Beam { tex, levels: Vec::new() };
        } else if b.tex == tex {
            b.tex = 0;
        }
    }
    if b.tex != tex || tex == 0 || level != b.levels.len() as i32 {
        return;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
    gl21::GetTexImage(gl21::TEXTURE_2D, level, gl21::RGBA, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
    b.levels.push((w as i32, h as i32, px));
    let i = COLOUR.load(Relaxed);
    if i != 0 {
        let (w, h, px) = b.levels.last().unwrap();
        level_up(g, level, *w, *h, px, i);
    }
}

unsafe fn level_up(g: &mut dyn GLES, level: i32, w: i32, h: i32, px: &[u8], i: u8) {
    let out: Vec<u8> = px.chunks(4).flat_map(|p| {
        let [r, gr, b] = shifted([p[0], p[1], p[2]], i);
        [r, gr, b, p[3]]
    }).collect();
    let mut align = 0;
    gl21::GetIntegerv(gl21::UNPACK_ALIGNMENT, &mut align);
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, 1);
    g.TexImage2D(gles11::TEXTURE_2D, level, gles11::RGBA as _, w, h, 0, gles11::RGBA, gles11::UNSIGNED_BYTE, out.as_ptr() as *const _);
    g.PixelStorei(gles11::UNPACK_ALIGNMENT, align);
}

/// The game deleted textures.
pub fn on_delete(names: &[u32]) {
    let mut b = BEAM_TEX.lock().unwrap();
    if names.contains(&b.tex) {
        b.tex = 0;
    }
}

/// Puts another colour in the beam's texture, from a game GL call (its
/// context is current; its binding is kept).
///
/// # Safety
/// The GL context is current.
pub unsafe fn pump(g: &mut dyn GLES) {
    if !STALE.load(Relaxed) || !STALE.swap(false, Relaxed) {
        return;
    }
    let b = BEAM_TEX.lock().unwrap();
    if b.tex == 0 {
        return;
    }
    let mut bound = 0;
    gl21::GetIntegerv(gl21::TEXTURE_BINDING_2D, &mut bound);
    g.BindTexture(gles11::TEXTURE_2D, b.tex);
    for (level, (w, h, px)) in b.levels.iter().enumerate() {
        level_up(g, level as i32, *w, *h, px, COLOUR.load(Relaxed));
    }
    g.BindTexture(gles11::TEXTURE_2D, bound as u32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_red_part_moves() {
        assert_eq!(shifted([255, 80, 80], 0), [255, 80, 80]);
        assert_eq!(shifted([255, 80, 80], 1), [108, 162, 255]);
        assert_eq!(shifted([90, 90, 90], 2), [90, 90, 90]);
        assert_eq!(shifted([0, 0, 0], 3), [0, 0, 0]);
        // The dot's word, and back: the four are told apart from a new one.
        let red = u32::from_le_bytes([255, 80, 80, 255]);
        assert_eq!(word(red, 0), red);
        assert_eq!(word(red, 1).to_le_bytes(), [108, 162, 255, 255]);
    }

    #[test]
    fn names() {
        assert_eq!((by_name("Green "), by_name("red"), by_name("pink")), (Some(2), Some(0), None));
    }
}
