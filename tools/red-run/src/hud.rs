//! Hiding the game's touch HUD for drawing only (mock 5, 2026-12-12): the
//! pad ring, the walk / aim / fire / knife buttons in gameplay, the round X
//! (back / close) in the bottom-left corner of the title menus and the phone.
//! The pad's glowing up / down arcs go with the ring.
//! Their touch areas stay: input.rs still touches them. Nothing here is used
//! to know the game's state (that is gamestate.rs, from the game's code).
//!
//! The draws are picked by the texture bound (textures.rs: the HUD icon sheet,
//! the pad ring and its centre, by hash) and, for the icon sheet (8 x 4 cells
//! of 64 x 64 texels), by the cell each triangle's texture coordinates fall in
//! and where it lands on screen. A draw with some triangles hidden is drawn
//! with the rest of its indices.
//!
//! `RED_HUDLOG=1`: one line per distinct icon-sheet / pad draw (mode, count,
//! cell, landscape position, hidden or not).

use crate::gles::gles11_raw as gles11;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Mutex;

/// What to hide now (set by input.rs on every pass).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Mode {
    /// Nothing (story, radio, cutscenes, unknown screens).
    None = 0,
    /// Gameplay: the pad ring and the right column's buttons.
    Gameplay = 1,
    /// Title menus and phone pages: the round X bottom left.
    Menu = 2,
}

static MODE: AtomicU8 = AtomicU8::new(0);

/// The port's centred interact prompt is up (interact.rs): the game's own
/// action icon at the aim button's place and its glow are hidden.
static ACTION_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The icon-sheet cell the game last drew there (column + 8 x row, +1; 0:
/// none), for an action the port has no picture for (drawing only).
static ACTION_CELL: AtomicU8 = AtomicU8::new(0);

pub fn set_action_prompt(up: bool) {
    ACTION_UP.store(up, Relaxed);
}

/// The cell the game draws its action icon from, if seen.
pub fn action_cell() -> Option<(i32, i32)> {
    match ACTION_CELL.load(Relaxed) {
        0 => None,
        v => Some((((v - 1) % 8) as i32, ((v - 1) / 8) as i32)),
    }
}

/// The game's action icon spot (centre 435, 194; about 74 across with its
/// glow).
fn at_action_spot((x, y): (f32, f32)) -> bool {
    (395.0..475.0).contains(&x) && (154.0..234.0).contains(&y)
}

/// The take screen's column of buttons (centres (435, 113), (435, 194) and
/// (435, 275), about 80 across with the glow).
fn at_take_column((x, y): (f32, f32)) -> bool {
    x > 390.0 && (70.0..320.0).contains(&y)
}

pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Relaxed);
}

fn mode() -> Mode {
    // The game's first gameplay frame after a radio / story screen: its update
    // ran this frame, before input.rs has switched the mode.
    if crate::gamestate::gameplay_now(crate::frames()) {
        return Mode::Gameplay;
    }
    match MODE.load(Relaxed) {
        1 => Mode::Gameplay,
        2 => Mode::Menu,
        _ => Mode::None,
    }
}

/// One client-side array as the game set it: size, type, stride, host pointer
/// (None: in a buffer object, not read here).
#[derive(Clone, Copy)]
pub struct Array {
    size: u32,
    ty: u32,
    stride: u32,
    ptr: Option<usize>,
}

static VERTS: Mutex<Option<Array>> = Mutex::new(None);
static TEXCOORDS: Mutex<Option<Array>> = Mutex::new(None);

/// glVertexPointer / glTexCoordPointer (`ptr` None when a buffer is bound).
pub fn set_vertices(size: i32, ty: u32, stride: i32, ptr: Option<*const u8>) {
    *VERTS.lock().unwrap() = Some(Array { size: size as u32, ty, stride: stride as u32, ptr: ptr.map(|p| p as usize) });
}

pub fn set_texcoords(size: i32, ty: u32, stride: i32, ptr: Option<*const u8>) {
    *TEXCOORDS.lock().unwrap() = Some(Array { size: size as u32, ty, stride: stride as u32, ptr: ptr.map(|p| p as usize) });
}

/// Element `i` of an array, component `k`, as a float.
unsafe fn read(a: &Array, i: u32, k: u32) -> Option<f32> {
    let p = a.ptr?;
    let el = match a.ty {
        gles11::FLOAT | gles11::FIXED => 4,
        gles11::SHORT => 2,
        gles11::BYTE => 1,
        _ => return None,
    };
    let stride = if a.stride == 0 { a.size * el } else { a.stride };
    let at = (p + (i * stride + k * el) as usize) as *const u8;
    Some(match a.ty {
        gles11::FLOAT => (at as *const f32).read_unaligned(),
        gles11::FIXED => (at as *const i32).read_unaligned() as f32 / 65536.0,
        gles11::SHORT => (at as *const i16).read_unaligned() as f32,
        _ => *(at as *const i8) as f32,
    })
}

/// Where the vertices `idx` of a draw are, in its own units.
///
/// # Safety
/// As `filter`.
pub unsafe fn points(idx: &[u32]) -> Vec<(f32, f32)> {
    let Some(vp) = *VERTS.lock().unwrap() else { return Vec::new() };
    idx.iter().filter_map(|&i| Some((read(&vp, i, 0)?, read(&vp, i, 1)?))).collect()
}

/// What to do with a draw.
pub enum Filter {
    Draw,
    Skip,
    /// Draw these triangles (GL_TRIANGLES, u16 indices) instead.
    Triangles(Vec<u16>),
    /// Draw it with this projection matrix instead.
    Moved([f32; 16]),
}

/// The draw's triangles as vertex index triples.
fn triangles(mode: u32, idx: &[u32]) -> Option<Vec<[u32; 3]>> {
    let mut t = Vec::new();
    match mode {
        gles11::TRIANGLES => t.extend(idx.chunks_exact(3).map(|c| [c[0], c[1], c[2]])),
        gles11::TRIANGLE_STRIP => {
            for i in 2..idx.len() {
                t.push([idx[i - 2], idx[i - 1], idx[i]]);
            }
        }
        gles11::TRIANGLE_FAN => {
            for i in 2..idx.len() {
                t.push([idx[0], idx[i - 1], idx[i]]);
            }
        }
        _ => return None,
    }
    Some(t)
}

/// Where the centre of the vertices `idx` lands, in landscape points.
///
/// # Safety
/// As `filter`.
unsafe fn centre(idx: &[u32], rotation: f32, mvp: &mut dyn FnMut() -> ([f32; 16], [f32; 16])) -> Option<(f32, f32)> {
    let vp = (*VERTS.lock().unwrap())?;
    if idx.is_empty() {
        return None;
    }
    let mut xyz = [0.0f32; 3];
    for &i in idx {
        for (k, c) in xyz.iter_mut().enumerate().take(vp.size.min(3) as usize) {
            *c += read(&vp, i, k as u32)? / idx.len() as f32;
        }
    }
    let (mv, pr) = mvp();
    let clip = mul(&pr, mul(&mv, [xyz[0], xyz[1], xyz[2], 1.0]));
    if clip[3] == 0.0 {
        return None;
    }
    Some(landscape(clip[0] / clip[3], clip[1] / clip[3], rotation))
}

/// The box the vertices `idx` cover, in landscape points: left, top, right,
/// bottom.
///
/// # Safety
/// As `filter`.
pub unsafe fn bounds(idx: &[u32], rotation: f32, mv: &[f32; 16], pr: &[f32; 16]) -> Option<[f32; 4]> {
    let vp = (*VERTS.lock().unwrap())?;
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for &i in idx {
        let z = if vp.size > 2 { read(&vp, i, 2)? } else { 0.0 };
        let clip = mul(pr, mul(mv, [read(&vp, i, 0)?, read(&vp, i, 1)?, z, 1.0]));
        if clip[3] <= 0.0 {
            return None;
        }
        let (x, y) = landscape(clip[0] / clip[3], clip[1] / clip[3], rotation);
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    (!idx.is_empty()).then_some(b)
}

/// Column-major matrix times a point.
fn mul(m: &[f32; 16], v: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|r| (0..4).map(|k| m[k * 4 + r] * v[k]).sum())
}

/// Decides a draw of the vertices `idx` (already read) in `mode`, with
/// texture `tex` bound, the picture turned by `rotation` when presented.
/// `mvp`: the (modelview, projection) matrices.
///
/// # Safety
/// The arrays set by `set_vertices` / `set_texcoords` must still be valid.
pub unsafe fn filter(tex: u32, mode: u32, idx: &[u32], rotation: f32, mvp: &mut dyn FnMut() -> ([f32; 16], [f32; 16])) -> Filter {
    let mut m = self::mode();
    // Their first frame, before input.rs has seen them.
    if m == Mode::None && (crate::menus::screen(crate::frames()).is_some() || crate::casefull::to_screen(crate::frames())) {
        m = Mode::Menu;
    }
    let log = log_on();
    let phone = crate::phone::hand_hidden(crate::frames());
    let floors = crate::phone::map_lately(crate::frames());
    // The take screen's, the full case's (casefull.rs), the radio's (take.rs) and the dead screen's buttons
    // (dead.rs): drawn by the port.
    let take = crate::take::hide_buttons(crate::frames()) || crate::casefull::hide_buttons(crate::frames());
    let radio = crate::gamestate::radio_now(crate::frames());
    let dead = crate::dead::hide_buttons(crate::frames()) || crate::results::hide_buttons(crate::frames());
    let round = crate::round::lately(crate::frames());
    // Recomp settings in the phone: no page arrows, as on the game's Settings.
    let recomp = crate::settings_ui::in_phone() && crate::settings_ui::drawn_in(crate::frames()) == Some(true);
    if m == Mode::None && !log && !phone && !floors && !take && !dead && !radio && !round && crate::textures::icon_tex() != Some(tex) {
        return Filter::Draw;
    }
    let pad = crate::textures::pad_texs();
    if pad.contains(&tex) && tex != 0 {
        if m != Mode::Gameplay {
            return Filter::Draw;
        }
        // Only where the pad sits (bottom left): the arcs' picture is a
        // plain glow the scene might use elsewhere. (Airplay draws its 2D HUD
        // through a perspective projection too, so that can't tell.)
        let at = centre(idx, rotation, mvp);
        let hide = at.is_some_and(|(x, y)| x < 170.0 && y > 150.0);
        if log {
            log_once(format!("pad texture {tex}: mode {mode:#x}, {} vertices, at {at:?}, {}", idx.len(), if hide { "hidden" } else { "drawn" }));
        }
        return if hide { Filter::Skip } else { Filter::Draw };
    }
    let glow = crate::textures::glow_tex();
    if glow != 0 && tex == glow {
        // Drawn only round the action icon (the hints' rings are never lit: tutorial.rs) at
        // that spot: hidden there in gameplay from its first frame (the
        // action signal can lag the draw by a frame or two).
        if m != Mode::Gameplay && !take {
            return Filter::Draw;
        }
        let at = centre(idx, rotation, mvp);
        let hide = at.is_some_and(|p| (m == Mode::Gameplay && at_action_spot(p)) || (take && at_take_column(p)));
        if log {
            log_once(format!("action glow texture {tex}: at {at:?}, {}", if hide { "hidden" } else { "drawn" }));
        }
        return if hide { Filter::Skip } else { Filter::Draw };
    }
    if crate::textures::icon_tex() != Some(tex) {
        // Log: other small sprites (one quad) drawn in gameplay, once per
        // texture with its place.
        if log && m == Mode::Gameplay && idx.len() <= 6 {
            let at = centre(idx, rotation, mvp);
            log_once(format!("sprite texture {tex}: first at {at:?}"));
        }
        return Filter::Draw;
    }
    let (Some(tc), Some(vp)) = (*TEXCOORDS.lock().unwrap(), *VERTS.lock().unwrap()) else { return Filter::Draw };
    let Some(tris) = triangles(mode, idx) else { return Filter::Draw };
    let (mv, pr) = mvp();
    let mut keep = Vec::new();
    let mut hidden = 0;
    for t in &tris {
        // Texture coordinates and position of the triangle's centre.
        let mut uv = (0.0, 0.0);
        let mut xy = (0.0, 0.0, 0.0);
        let mut ok = true;
        for &i in t {
            match (read(&tc, i, 0), read(&tc, i, 1), read(&vp, i, 0), read(&vp, i, 1)) {
                (Some(u), Some(v), Some(x), Some(y)) => {
                    let z = if vp.size > 2 { read(&vp, i, 2).unwrap_or(0.0) } else { 0.0 };
                    uv = (uv.0 + u / 3.0, uv.1 + v / 3.0);
                    xy = (xy.0 + x / 3.0, xy.1 + y / 3.0, xy.2 + z / 3.0);
                }
                _ => ok = false,
            }
        }
        if !ok {
            return Filter::Draw;
        }
        // Normalised texture coordinates: Airplay's SHORT ones are 12-bit
        // fixed point (4096 = 1, IW_GEOM_ONE).
        let (u, v) = if tc.ty == gles11::SHORT { (uv.0 / 4096.0, uv.1 / 4096.0) } else { uv };
        let cell = ((u * 8.0).floor() as i32, (v * 4.0).floor() as i32);
        let clip = mul(&pr, mul(&mv, [xy.0, xy.1, xy.2, 1.0]));
        let (nx, ny) = if clip[3] != 0.0 { (clip[0] / clip[3], clip[1] / clip[3]) } else { (0.0, 0.0) };
        let at = landscape(nx, ny, rotation);
        // The game's action icon (a cell at its spot, not one of the
        // right column's buttons): remembered, and hidden under the port's
        // centred prompt.
        let action_icon = m == Mode::Gameplay && at_action_spot(at) && !matches!(cell, (0, 3) | (5, 3) | (2, 2) | (3, 0));
        if action_icon && (0..8).contains(&cell.0) && (0..4).contains(&cell.1) {
            ACTION_CELL.store((cell.0 + 8 * cell.1 + 1) as u8, Relaxed);
        }
        // Hidden from its first frame: at that spot in gameplay only the
        // action icons and the (hidden) aim / fire buttons are ever drawn
        // (RED_HUDLOG, 2026-12-13), so no need to wait for the signal.
        let hide = hide_cell(m, cell, at) || action_icon || (phone && is_hand(cell, at)) || (floors && crate::pda::old_floor_button(at)) || (take && at_take_column(at) && matches!(cell, (6, 1) | (7, 2) | (0, 0))) || (dead && crate::dead::game_button(cell, at)) || (round && crate::round::game_button(cell, at, crate::frames())) || (recomp && page_arrow(cell, at));
        let button = if radio { crate::take::radio_button(cell, at) } else { None };
        if let Some(i) = button {
            crate::take::radio_drawn(i, crate::frames());
        }
        let hide = hide || button.is_some();
        if log {
            log_once(format!(
                "icon sheet: mode {mode:#x}, {} tris, cell {cell:?}, at ({:.0}, {:.0}), tc {:#x}, {}",
                tris.len(),
                at.0,
                at.1,
                tc.ty,
                if hide { "hidden" } else { "drawn" }
            ));
        }
        if hide {
            hidden += 1;
        } else {
            keep.extend(t.iter().map(|&i| i as u16));
        }
    }
    match hidden {
        0 => Filter::Draw,
        _ if keep.is_empty() => Filter::Skip,
        _ => Filter::Triangles(keep),
    }
}

/// NDC of the game's portrait renderbuffer -> landscape points (480 x 320),
/// as the port presents it (gfx.rs `present`: rotated by `rotation`).
fn landscape(nx: f32, ny: f32, rotation: f32) -> (f32, f32) {
    // The presented quad is the renderbuffer rotated `rotation` degrees
    // counter-clockwise; screen y goes down.
    let (s, c) = rotation.to_radians().sin_cos();
    let (x, y) = (nx * c - ny * s, nx * s + ny * c);
    ((x + 1.0) * 240.0, (1.0 - y) * 160.0)
}

/// The phone's hand (opens the selected item's actions) on the Items page:
/// Enter / A do it on the selected row (the user, 2026-12-14).
fn is_hand(cell: (i32, i32), at: (f32, f32)) -> bool {
    cell == (0, 0) && at.0 > 430.0 && at.1 > 270.0
}

/// The phone's page arrows in the top corners.
fn page_arrow(cell: (i32, i32), at: (f32, f32)) -> bool {
    matches!(cell, (1, 3) | (4, 3)) && at.1 < 60.0 && !(60.0..420.0).contains(&at.0)
}

/// The HUD's phone icon in the top left corner (the user, 2026-12-18: only
/// the port's "?" there). Not the phone's own page arrows, (1,3) and (4,3).
fn phone_icon(cell: (i32, i32), at: (f32, f32)) -> bool {
    cell == (7, 3) && at.0 < 75.0 && at.1 < 95.0
}

/// The HUD icon sheet's cells (column, row) hidden in each mode, and where.
fn hide_cell(m: Mode, cell: (i32, i32), at: (f32, f32)) -> bool {
    // Whatever the mode: the HUD is drawn on before the first and past the
    // last frame that count as gameplay (climbs, cutscenes).
    if phone_icon(cell, at) {
        return true;
    }
    match m {
        // The right column (x past 390, under the ammo counter): walk (0,3),
        // aim crosshair (5,3), fire target (2,2), knife (3,0). Not other
        // cells: the Map's floor buttons stand there too, and the first
        // frames of the phone still count as gameplay.
        Mode::Gameplay => at.0 > 390.0 && at.1 > 60.0 && matches!(cell, (0, 3) | (5, 3) | (2, 2) | (3, 0)),
        // The round X (7,2) in the bottom-left corner.
        Mode::Menu => cell == (7, 2) && at.0 < 60.0 && at.1 > 260.0,
        Mode::None => false,
    }
}

fn log_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RED_HUDLOG").is_some())
}

fn log_once(line: String) {
    static SEEN: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let mut s = SEEN.lock().unwrap();
    if s.len() < 2000 && !s.contains(&line) {
        println!("hud: {line}");
        s.push(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_hidden_where() {
        assert!(hide_cell(Mode::Gameplay, (3, 0), (435.0, 272.0)));
        assert!(!hide_cell(Mode::Gameplay, (6, 2), (457.0, 134.0)));
        for m in [Mode::Gameplay, Mode::Menu, Mode::None] {
            assert!(hide_cell(m, (7, 3), (32.0, 40.0)));
            // The phone's page arrow in the same corner stays.
            assert!(!hide_cell(m, (1, 3), (31.0, 15.0)) && !hide_cell(m, (4, 3), (31.0, 15.0)));
            assert!(!hide_cell(m, (7, 3), (240.0, 160.0)));
        }
        assert!(hide_cell(Mode::Menu, (7, 2), (24.0, 295.0)));
        assert!(!hide_cell(Mode::Menu, (7, 2), (240.0, 200.0)));
        assert!(!hide_cell(Mode::None, (3, 0), (435.0, 272.0)));
        assert!(is_hand((0, 0), (449.0, 289.0)) && !is_hand((4, 3), (449.0, 15.0)) && !is_hand((0, 0), (240.0, 160.0)));
    }
}
