//! Graphics: the SDL window, one OpenGL ES 1.1 context (touchHLE's
//! GLES1-on-GL2 layer, see gles/) and the game's GL calls.
//!
//! The game's GL arguments come straight from its registers and stack
//! (softfp: a float is passed as its bits in a core register). Guest memory is
//! one block of host memory, so a guest pointer becomes `base + address`; a
//! vertex/index "pointer" is an offset instead while a buffer is bound.

use crate::gles::gles1_on_gl2::GLES1OnGL2Context;
use crate::gles::{gl21compat_raw as gl21, gles11_raw as gles11, GLESContext, GLES};
use crate::window::Window;
use crate::{Cpu, Host};
use std::collections::HashMap;

/// The iPhone screen in points (portrait), and the window scale.
pub const SCREEN_W: u32 = 320;
pub const SCREEN_H: u32 = 480;
pub const SCALE: u32 = 2;

/// Render scale: the game draws into a framebuffer this many times its own
/// 320 x 480 (as touchHLE's --scale-hack), and present() fits that to the
/// window. `--scale=N` (or RED_RENDER_SCALE=N) sets it; by default it is
/// picked from the desktop size in Gfx::new (see auto_scale).
pub static RENDER_SCALE: std::sync::OnceLock<i32> = std::sync::OnceLock::new();

pub fn render_scale() -> i32 {
    RENDER_SCALE.get().copied().unwrap_or(1)
}

/// What "Auto" picks on this screen, for the settings page.
static AUTO: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(4);

pub fn auto_now() -> i32 {
    AUTO.load(std::sync::atomic::Ordering::Relaxed)
}

fn auto_n(window: &Window) -> i32 {
    let (dw, dh) = window.desktop_size();
    auto_scale(dw, dh)
}

/// Enough scale for a full-screen picture on a `w` x `h` desktop: its 3:2
/// picture height over the game's 320, rounded up (1080p: 4, 1440p: 5,
/// 4K: 7), at most 8.
pub fn auto_scale(w: u32, h: u32) -> i32 {
    let (_, _, _, ph) = crate::window::fit(w, h);
    ((ph / 320.0).ceil() as i32).clamp(1, 8)
}

pub struct Gfx {
    pub window: Window,
    ctx: GLES1OnGL2Context,
    strings: HashMap<u32, u32>,
    present_fbo: u32,
    present_tex: u32,
    /// Options and the Recomp settings page fade into each other.
    fade: CrossFade,
    /// Texture for the movie's pictures (movie.rs).
    movie_tex: u32,
    /// A movie covers the window: the game's own frames aren't shown.
    pub movie_on: bool,
    /// Rotation (degrees, counter-clockwise) from the portrait renderbuffer to
    /// the landscape window.
    pub rotation: f32,
    pub frames: u64,
    /// Set while the run loop draws an in-between frame (RED_EXTRA_RENDER):
    /// it is shown but not counted, and not captured.
    pub extra: bool,
    /// In-between frames shown so far.
    pub extra_frames: u64,
    /// Menu pointer to draw (window units, the black bars too), from
    /// input.rs. `pointer_live`: the mouse moves it, so it is drawn where the
    /// mouse is as the frame is presented.
    pub pointer: Option<(f32, f32)>,
    pub pointer_live: bool,
    /// Focused button's rectangle (x, y, w, h, landscape points), from input.rs.
    pub focus: Option<[f32; 4]>,
    /// Controller overlay badges, from input.rs.
    pub badges: Vec<Badge>,
    /// The port's own menu parts (colour bar, lobby chips), from colorui.rs.
    pub ui: Vec<Ui>,
    /// What `ui` was built for (input.rs): on a frame the game already shows
    /// something else only its notice is drawn.
    pub ui_for: UiFor,
    /// Where the notice starts in `ui` (it is last).
    pub ui_notice: usize,
    /// The keys drawn under the take screen's and the radio's buttons.
    pub scheme: crate::actions::Scheme,
    /// The interact prompt's part of `ui` (input.rs; a fade-out also out of
    /// gameplay): not drawn on a frame the game's in-level message is up or
    /// a known screen ran.
    pub ui_prompt: std::ops::Range<usize>,
    /// Set by uikit.rs when the next presented frame is saved as a screenshot:
    /// `present` then reads the finished picture before the buffer swap.
    pub capture_next: bool,
    /// That picture: width, height, BGR rows bottom-up.
    captured: Option<(u32, u32, Vec<u8>)>,
}

/// The screens whose drawing is told apart at draw time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiFor {
    Gameplay,
    Take,
    /// "You do not have enough room..." (casefull.rs).
    CaseFull,
    Dead,
    Results,
    /// The merchant, the keypad, a memo, the end of a chapter (round.rs).
    Round,
    Radio,
    /// The other menus, cutscenes and unknown screens.
    Menu,
}

/// One controller overlay badge: a coloured disc with the button's name.
#[derive(Clone, Copy)]
pub struct Badge {
    /// Centre, landscape game points.
    pub at: (f32, f32),
    pub label: &'static str,
    pub colour: [f32; 3],
}

/// One of the port's own menu parts, in landscape game points.
#[derive(Clone)]
pub enum Ui {
    /// Filled rectangle (x, y, w, h), RGBA.
    Rect([f32; 4], [f32; 4]),
    /// Rectangle outline, RGB, line width in points.
    Frame([f32; 4], [f32; 3], f32),
    /// Disc: centre, radius, RGB, with a rim of this colour.
    Disc((f32, f32), f32, [f32; 3], [f32; 3]),
    /// Filled triangle, RGB.
    Tri([(f32, f32); 3], [f32; 3]),
    /// Text in capitals (5 x 7 font): left end and vertical centre, dot size, RGBA.
    Text((f32, f32), String, f32, [f32; 4]),
    /// Rounded rectangle (x, y, w, h), corner radius, RGBA at the top and at
    /// the bottom (a vertical gradient).
    RoundRect([f32; 4], f32, [f32; 4], [f32; 4]),
    /// Filled circle: centre, radius, RGBA.
    Circle((f32, f32), f32, [f32; 4]),
    /// Text in Arial bold (systext.rs): left end and vertical centre, cell
    /// height in points, RGBA; with a soft dark shadow. Falls back to the
    /// 5 x 7 font if the system has none.
    Label((f32, f32), String, f32, [f32; 4]),
    /// Filled polygon (any simple outline, either winding), RGBA at its top
    /// and at its bottom (a vertical gradient).
    Poly(Vec<(f32, f32)>, [f32; 4], [f32; 4]),
    /// A picture from the game's action icon sheet (textures.rs `icon_tex`;
    /// nothing if it isn't uploaded): where (x, y, w, h), the sheet's part
    /// (texels: x, y, w, h), its colour (white: as it is) and opacity.
    Icon([f32; 4], [f32; 4], [f32; 4]),
    /// A ring: centre, inner and outer radius, RGBA at the inner and at the
    /// outer edge (a radial gradient; glows, pulses).
    Ring((f32, f32), f32, f32, [f32; 4], [f32; 4]),
    /// Rectangle (x, y, w, h), RGBA at its left and at its right edge.
    Across([f32; 4], [f32; 4], [f32; 4]),
    /// Text in the game's menu font, at its size (gamefont.rs): left end and
    /// the line's middle, RGBA. A `Label` if the font isn't uploaded.
    Game((f32, f32), String, [f32; 4]),
    /// The same, so many times its size.
    GameAt((f32, f32), String, f32, [f32; 4]),
    /// The same with accents and the numbers' own spacing (gamefont.rs `set`).
    GameSet((f32, f32), String, f32, [f32; 4]),
    /// The knob of the game's Settings sliders; true: the phone's; its opacity.
    Knob([f32; 4], bool, f32),
}

impl Ui {
    /// The same shape with its opacity times `a` (for fades). Discs and
    /// triangles (RGB) become their RGBA equivalents; outlines can't fade.
    pub fn faded(self, a: f32) -> Ui {
        let f = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * a];
        let g = |c: [f32; 3]| [c[0], c[1], c[2], a];
        match self {
            Ui::Rect(r, c) => Ui::Rect(r, f(c)),
            // An outline has no opacity: kept as it is.
            Ui::Frame(r, c, w) => Ui::Frame(r, c, w),
            Ui::Disc(c, r, fill, _) => Ui::Circle(c, r, g(fill)),
            Ui::Tri(t, c) => Ui::Poly(t.to_vec(), g(c), g(c)),
            Ui::Text(o, t, d, c) => Ui::Text(o, t, d, f(c)),
            Ui::RoundRect(r, rad, top, bottom) => Ui::RoundRect(r, rad, f(top), f(bottom)),
            Ui::Circle(c, r, col) => Ui::Circle(c, r, f(col)),
            Ui::Label(o, t, h, c) => Ui::Label(o, t, h, f(c)),
            Ui::Poly(v, top, bottom) => Ui::Poly(v, f(top), f(bottom)),
            Ui::Icon(r, src, c) => Ui::Icon(r, src, f(c)),
            Ui::Ring(c, r0, r1, c0, c1) => Ui::Ring(c, r0, r1, f(c0), f(c1)),
            Ui::Across(r, a, b) => Ui::Across(r, f(a), f(b)),
            Ui::Game(o, t, c) => Ui::Game(o, t, f(c)),
            Ui::GameAt(o, t, k, c) => Ui::GameAt(o, t, k, f(c)),
            Ui::GameSet(o, t, k, c) => Ui::GameSet(o, t, k, f(c)),
            Ui::Knob(r, p, k) => Ui::Knob(r, p, k * a),
        }
    }

    /// The same shape `k` times as big, its points measured from (0, 0) and
    /// placed around `at`.
    pub fn scaled(self, k: f32, at: (f32, f32)) -> Ui {
        let p = |(x, y): (f32, f32)| (at.0 + x * k, at.1 + y * k);
        let r = |q: [f32; 4]| [at.0 + q[0] * k, at.1 + q[1] * k, q[2] * k, q[3] * k];
        match self {
            Ui::Rect(q, c) => Ui::Rect(r(q), c),
            Ui::Frame(q, c, w) => Ui::Frame(r(q), c, w * k),
            Ui::Disc(c, rad, f, rim) => Ui::Disc(p(c), rad * k, f, rim),
            Ui::Tri(t, c) => Ui::Tri(t.map(p), c),
            Ui::Text(o, t, d, c) => Ui::Text(p(o), t, d * k, c),
            Ui::RoundRect(q, rad, a, b) => Ui::RoundRect(r(q), rad * k, a, b),
            Ui::Circle(c, rad, col) => Ui::Circle(p(c), rad * k, col),
            Ui::Label(o, t, hgt, c) => Ui::Label(p(o), t, hgt * k, c),
            Ui::Poly(v, a, b) => Ui::Poly(v.into_iter().map(p).collect(), a, b),
            Ui::Icon(q, src, o) => Ui::Icon(r(q), src, o),
            Ui::Ring(c, r0, r1, c0, c1) => Ui::Ring(p(c), r0 * k, r1 * k, c0, c1),
            Ui::Across(q, a, b) => Ui::Across(r(q), a, b),
            // (The font has one size.)
            Ui::Game(o, t, c) => Ui::Game(p(o), t, c),
            Ui::GameAt(o, t, s, c) => Ui::GameAt(p(o), t, s * k, c),
            Ui::GameSet(o, t, s, c) => Ui::GameSet(p(o), t, s * k, c),
            Ui::Knob(q, t, a) => Ui::Knob(r(q), t, a),
        }
    }
}

/// Triangles covering a simple polygon (ear clipping), as index triples.
pub fn triangulate(p: &[(f32, f32)]) -> Vec<[usize; 3]> {
    let n = p.len();
    let mut out = Vec::new();
    if n < 3 {
        return out;
    }
    let area: f32 = (0..n).map(|i| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        a.0 * b.1 - b.0 * a.1
    }).sum();
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    let cross = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
    let inside = |q: (f32, f32), a, b, c| {
        let (d1, d2, d3) = (cross(a, b, q) * sign, cross(b, c, q) * sign, cross(c, a, q) * sign);
        // On an edge counts as inside: such a point (a reflex corner) must
        // not be cut off.
        d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
    };
    let mut idx: Vec<usize> = (0..n).collect();
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut cut = None;
        for k in 0..m {
            let (i0, i1, i2) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (p[i0], p[i1], p[i2]);
            if cross(a, b, c) * sign <= 0.0 {
                continue;
            }
            if idx.iter().any(|&j| p[j] != a && p[j] != b && p[j] != c && inside(p[j], a, b, c)) {
                continue;
            }
            cut = Some(k);
            out.push([i0, i1, i2]);
            break;
        }
        match cut {
            Some(k) => {
                idx.remove(k);
            }
            None => break,
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// 5 x 7 glyphs for the port's menu text (rows top down, bit 4 = left);
/// letters are drawn as capitals.
fn glyph5(ch: char) -> [u8; 7] {
    match ch {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '\'' => [4, 4, 8, 0, 0, 0, 0],
        '\u{b7}' => [0, 0, 0, 4, 0, 0, 0],
        _ => [0; 7],
    }
}

/// A label `size` points high (the line's cell, as the game fonts of
/// RE:VS / RE4 were measured) has capitals this many points high.
const LABEL_CAP: f32 = 0.5;

/// Window pixels per landscape point while the port's shapes are drawn.
static UI_PX_PER_PT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

thread_local! {
    /// Label lines already drawn into a texture: (text, em px) -> (GL
    /// texture, width, height, baseline) in pixels.
    static SYS_TEXT: std::cell::RefCell<HashMap<(String, i32), Option<(u32, u32, u32, u32)>>> = std::cell::RefCell::new(HashMap::new());
}

/// Width of `text` in Arial per point of em (measured once at 100 px).
fn sys_width_per_em(text: &str) -> Option<f32> {
    static W: std::sync::Mutex<Option<HashMap<String, Option<f32>>>> = std::sync::Mutex::new(None);
    let mut g = W.lock().unwrap();
    *g.get_or_insert_with(HashMap::new)
        .entry(text.to_string())
        .or_insert_with(|| crate::systext::render(text, 100, true).map(|l| (l.w as f32 - 4.0) / 100.0))
}

/// The texture of a label line (made on first use; None if the system can't
/// draw it).
unsafe fn sys_text_tex(text: &str, em: i32) -> Option<(u32, u32, u32, u32)> {
    use gl21 as gl;
    SYS_TEXT.with(|m| {
        *m.borrow_mut().entry((text.to_string(), em)).or_insert_with(|| {
            let line = crate::systext::render(text, em, true)?;
            let rgba: Vec<u8> = line.coverage.iter().flat_map(|&c| [255, 255, 255, c]).collect();
            let mut tex = 0;
            gl::GenTextures(1, &mut tex);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
            gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGBA as _, line.w as _, line.h as _, 0, gl::RGBA, gl::UNSIGNED_BYTE, rgba.as_ptr() as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as _);
            Some((tex, line.w, line.h, line.baseline))
        })
    })
}

/// Width of a `Ui::Label` of `text` with cells `size` points high.
pub fn label_width(text: &str, size: f32) -> f32 {
    match sys_width_per_em(text) {
        Some(w) => w * size * LABEL_CAP / crate::systext::CAP_PER_EM,
        None => text_width(text, fallback_px(size)),
    }
}

/// The 5 x 7 font's dot size standing in for a label `size` points high.
fn fallback_px(size: f32) -> f32 {
    size / 12.0
}

/// Width of `text` in the 5 x 7 font at dot size `px`.
pub fn text_width(text: &str, px: f32) -> f32 {
    (text.chars().count() as f32 * 6.0 - 1.0).max(0.0) * px
}

unsafe fn draw_ui(items: &[Ui]) {
    use gl21 as gl;
    let quad = |x: f32, y: f32, w: f32, h: f32| {
        for (qx, qy) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
            let (vx, vy) = ndc(qx, qy);
            gl::Vertex2f(vx, vy);
        }
    };
    for it in items {
        match it {
            Ui::Rect([x, y, w, h], c) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                quad(*x, *y, *w, *h);
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Frame([x, y, w, h], c, t) => {
                gl::Color3f(c[0], c[1], c[2]);
                gl::Begin(gl::QUADS);
                quad(*x, *y, *w, *t);
                quad(*x, y + h - t, *w, *t);
                quad(*x, *y, *t, *h);
                quad(x + w - t, *y, *t, *h);
                gl::End();
            }
            Ui::Disc((cx, cy), r, c, rim) => {
                for (rr, col) in [(r + 1.2, rim), (*r, c)] {
                    gl::Color3f(col[0], col[1], col[2]);
                    gl::Begin(gl::TRIANGLE_FAN);
                    let (vx, vy) = ndc(*cx, *cy);
                    gl::Vertex2f(vx, vy);
                    for k in 0..=28 {
                        let a = k as f32 / 28.0 * std::f32::consts::TAU;
                        let (vx, vy) = ndc(cx + rr * a.cos(), cy + rr * a.sin());
                        gl::Vertex2f(vx, vy);
                    }
                    gl::End();
                }
            }
            Ui::Tri(p, c) => {
                gl::Color3f(c[0], c[1], c[2]);
                gl::Begin(gl::TRIANGLES);
                for (x, y) in p {
                    let (vx, vy) = ndc(*x, *y);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
            }
            Ui::RoundRect([x, y, w, h], r, top, bottom) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::ShadeModel(gl::SMOOTH);
                let r = r.min(w / 2.0).min(h / 2.0);
                let shade = |py: f32| {
                    let t = ((py - y) / h).clamp(0.0, 1.0);
                    let m = |i: usize| top[i] + (bottom[i] - top[i]) * t;
                    gl::Color4f(m(0), m(1), m(2), m(3));
                };
                gl::Begin(gl::TRIANGLE_FAN);
                let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                shade(cy);
                let (vx, vy) = ndc(cx, cy);
                gl::Vertex2f(vx, vy);
                // Corners clockwise from the top left, 8 steps each.
                let corners = [(x + r, y + r, 180.0_f32), (x + w - r, y + r, 270.0), (x + w - r, y + h - r, 0.0), (x + r, y + h - r, 90.0)];
                let mut first = None;
                for (ox, oy, start) in corners {
                    for k in 0..=8 {
                        let a = (start + k as f32 * 90.0 / 8.0).to_radians();
                        let (px, py) = (ox + r * a.cos(), oy + r * a.sin());
                        first.get_or_insert((px, py));
                        shade(py);
                        let (vx, vy) = ndc(px, py);
                        gl::Vertex2f(vx, vy);
                    }
                }
                if let Some((px, py)) = first {
                    shade(py);
                    let (vx, vy) = ndc(px, py);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Label((x0, cy), text, size, c) => {
                // Arial bold (systext.rs), sharp at the window's pixel size.
                let k = f32::from_bits(UI_PX_PER_PT.load(std::sync::atomic::Ordering::Relaxed));
                let cap = size * LABEL_CAP;
                let em = (cap * k / crate::systext::CAP_PER_EM).round() as i32;
                let Some((tex, w, h, base)) = (k > 0.0 && em > 0).then(|| sys_text_tex(text, em)).flatten() else {
                    draw_ui(&[Ui::Text((*x0, *cy), text.clone(), fallback_px(*size), *c)]);
                    continue;
                };
                let (wp, hp) = (w as f32 / k, h as f32 / k);
                // The bitmap has 2 pixels of margin; the capitals' middle at cy.
                let cap_px = em as f32 * crate::systext::CAP_PER_EM;
                let snap = |v: f32| (v * k).round() / k;
                let x = snap(*x0 - 2.0 / k);
                let y = snap(cy - cap / 2.0 - (base as f32 - cap_px) / k);
                gl::Enable(gl::TEXTURE_2D);
                gl::BindTexture(gl::TEXTURE_2D, tex);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                // A soft shadow a little down and right, then the text.
                let d = (size * 0.06).max(1.0 / k);
                for (dx, col) in [(d, [0.0, 0.0, 0.0, c[3] * 0.7]), (0.0, *c)] {
                    gl::Color4f(col[0], col[1], col[2], col[3]);
                    gl::Begin(gl::QUADS);
                    for (px, py, u, v) in [(x + dx, y + dx, 0.0, 0.0), (x + dx + wp, y + dx, 1.0, 0.0), (x + dx + wp, y + dx + hp, 1.0, 1.0), (x + dx, y + dx + hp, 0.0, 1.0)] {
                        gl::TexCoord2f(u, v);
                        let (vx, vy) = ndc(px, py);
                        gl::Vertex2f(vx, vy);
                    }
                    gl::End();
                }
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::Across([x, y, w, h], a, b) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::ShadeModel(gl::SMOOTH);
                gl::Begin(gl::QUADS);
                for (px, py, c) in [(*x, *y, a), (x + w, *y, b), (x + w, y + h, b), (*x, y + h, a)] {
                    gl::Color4f(c[0], c[1], c[2], c[3]);
                    let (vx, vy) = ndc(px, py);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Game(..) | Ui::GameAt(..) => {
                let ((x0, cy), text, k, c) = match it {
                    Ui::Game(o, t, c) => (o, t, 1.0, c),
                    Ui::GameAt(o, t, k, c) => (o, t, *k, c),
                    _ => continue,
                };
                let Some(tex) = crate::textures::menu_font_tex() else {
                    draw_ui(&[Ui::Label((*x0, *cy), text.clone(), 22.0 * k, *c)]);
                    continue;
                };
                let ((tw, th), lh) = (crate::gamefont::SHEET, crate::gamefont::LINE);
                gl::Enable(gl::TEXTURE_2D);
                gl::BindTexture(gl::TEXTURE_2D, tex);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                let (y, high) = (cy - lh * k / 2.0, lh * k);
                for (dx, [sx, sy, sw]) in crate::gamefont::layout(text).0 {
                    // Half a texel round the ink: its soft edge.
                    let (x, w) = (x0 + (dx - 0.5) * k, (sw + 1.0) * k);
                    let (u0, u1, v0, v1) = ((sx - 0.5) / tw, (sx + sw + 0.5) / tw, sy / th, (sy + high) / th);
                    for (px, py, u, v) in [(x, y, u0, v0), (x + w, y, u1, v0), (x + w, y + high, u1, v1), (x, y + high, u0, v1)] {
                        gl::TexCoord2f(u, v);
                        let (vx, vy) = ndc(px, py);
                        gl::Vertex2f(vx, vy);
                    }
                }
                gl::End();
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::GameSet((x0, cy), text, k, c) => {
                use crate::textures::{menu_font_2_tex, menu_font_tex};
                let letters = crate::gamefont::set(text).0;
                let second = letters.iter().any(|l| l.1.second);
                let (Some(first), Some(other)) = (menu_font_tex(), if second { menu_font_2_tex() } else { Some(0) }) else {
                    draw_ui(&[Ui::Label((*x0, *cy), text.clone(), 22.0 * k, *c)]);
                    continue;
                };
                let ((tw, th), y) = (crate::gamefont::SHEET, cy - crate::gamefont::LINE * k / 2.0);
                gl::Enable(gl::TEXTURE_2D);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                // Smaller than the font: as sharp as the game's text beside
                // it, not a smaller mipmap's thinner, paler letters.
                gl::TexEnvf(gl::TEXTURE_FILTER_CONTROL, gl::TEXTURE_LOD_BIAS, k.log2());
                for (tex, which) in [(first, false), (other, true)].into_iter().take(1 + second as usize) {
                    gl::BindTexture(gl::TEXTURE_2D, tex);
                    gl::Begin(gl::QUADS);
                    for (dx, p) in letters.iter().filter(|l| l.1.second == which) {
                        let [sx, sy, sw, sh] = p.at;
                        // Half a texel round the ink, as above.
                        let (x, w, h) = (x0 + (dx - 0.5) * k, (sw + 1.0) * k, sh * k);
                        let (u0, u1, v0, v1) = ((sx - 0.5) / tw, (sx + sw + 0.5) / tw, sy / th, (sy + sh) / th);
                        for (px, py, u, v) in [(x, y, u0, v0), (x + w, y, u1, v0), (x + w, y + h, u1, v1), (x, y + h, u0, v1)] {
                            gl::TexCoord2f(u, v);
                            let (vx, vy) = ndc(px, py);
                            gl::Vertex2f(vx, vy);
                        }
                    }
                    gl::End();
                }
                gl::TexEnvf(gl::TEXTURE_FILTER_CONTROL, gl::TEXTURE_LOD_BIAS, 0.0);
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::Knob([x, y, w, h], phone, a) => {
                let Some(tex) = crate::textures::knob_tex(*phone) else {
                    draw_ui(&[Ui::Rect([*x, *y, *w, *h], [0.6, 0.65, 0.65, *a])]);
                    continue;
                };
                gl::Enable(gl::TEXTURE_2D);
                gl::BindTexture(gl::TEXTURE_2D, tex);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                // As the game tints it.
                gl::Color4f(0.8, 0.8, 0.8, *a);
                gl::Begin(gl::QUADS);
                for (px, py, u, v) in [(*x, *y, 0.0, 0.0), (x + w, *y, 1.0, 0.0), (x + w, y + h, 1.0, 1.0), (*x, y + h, 0.0, 1.0)] {
                    gl::TexCoord2f(u, v);
                    let (vx, vy) = ndc(px, py);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::Icon([x, y, w, h], [sx, sy, sw, sh], c) => {
                let Some(tex) = crate::textures::icon_tex() else { continue };
                // The sheet's texels, whatever size it was uploaded at.
                let (tw, th) = crate::textures::ICON_SHEET_SIZE;
                let (u0, v0, u1, v1) = (sx / tw, sy / th, (sx + sw) / tw, (sy + sh) / th);
                gl::Enable(gl::TEXTURE_2D);
                gl::BindTexture(gl::TEXTURE_2D, tex);
                gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                for (px, py, u, v) in [(*x, *y, u0, v0), (x + w, *y, u1, v0), (x + w, y + h, u1, v1), (*x, y + h, u0, v1)] {
                    gl::TexCoord2f(u, v);
                    let (vx, vy) = ndc(px, py);
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
                gl::Disable(gl::TEXTURE_2D);
            }
            Ui::Poly(pts, top, bottom) => {
                let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::ShadeModel(gl::SMOOTH);
                gl::Begin(gl::TRIANGLES);
                for t in triangulate(pts) {
                    for i in t {
                        let (px, py) = pts[i];
                        let k = if y1 > y0 { (py - y0) / (y1 - y0) } else { 0.0 };
                        let m = |j: usize| top[j] + (bottom[j] - top[j]) * k;
                        gl::Color4f(m(0), m(1), m(2), m(3));
                        let (vx, vy) = ndc(px, py);
                        gl::Vertex2f(vx, vy);
                    }
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Ring((cx, cy), r0, r1, c0, c1) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::ShadeModel(gl::SMOOTH);
                gl::Begin(gl::TRIANGLE_STRIP);
                for k in 0..=48 {
                    let a = k as f32 / 48.0 * std::f32::consts::TAU;
                    let (s, co) = a.sin_cos();
                    for (r, c) in [(r0, c0), (r1, c1)] {
                        gl::Color4f(c[0], c[1], c[2], c[3]);
                        let (vx, vy) = ndc(cx + r * co, cy + r * s);
                        gl::Vertex2f(vx, vy);
                    }
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Circle((cx, cy), r, c) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::TRIANGLE_FAN);
                let (vx, vy) = ndc(*cx, *cy);
                gl::Vertex2f(vx, vy);
                for k in 0..=24 {
                    let a = k as f32 / 24.0 * std::f32::consts::TAU;
                    let (vx, vy) = ndc(cx + r * a.cos(), cy + r * a.sin());
                    gl::Vertex2f(vx, vy);
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
            Ui::Text((x0, cy), text, px, c) => {
                gl::Enable(gl::BLEND);
                gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::Color4f(c[0], c[1], c[2], c[3]);
                gl::Begin(gl::QUADS);
                let y0 = cy - 3.5 * px;
                for (i, ch) in text.chars().enumerate() {
                    for (row, bits) in glyph5(ch.to_ascii_uppercase()).iter().enumerate() {
                        for col in 0..5 {
                            if bits & (16 >> col) != 0 {
                                quad(x0 + (i as f32 * 6.0 + col as f32) * px, y0 + row as f32 * px, *px, *px);
                            }
                        }
                    }
                }
                gl::End();
                gl::Disable(gl::BLEND);
            }
        }
    }
}

/// 3 x 5 glyphs for the badge labels (rows top down, bit 2 = left column).
fn glyph(ch: char) -> [u8; 5] {
    match ch {
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'L' => [4, 4, 4, 4, 7],
        'R' => [6, 5, 6, 5, 5],
        'T' => [7, 2, 2, 2, 2],
        'S' => [3, 4, 2, 1, 6],
        _ => [0; 5],
    }
}

/// Landscape game point -> GL window coordinates (-1..1, y up).
fn ndc(x: f32, y: f32) -> (f32, f32) {
    (x / 480.0 * 2.0 - 1.0, 1.0 - y / 320.0 * 2.0)
}

use crate::palette::{ACCENT, ACCENT_HI, CORNER, PLATE};

/// A rectangle outline `t` thick, as quads (landscape points), RGBA.
unsafe fn frame_quads([x, y, w, h]: [f32; 4], t: f32, c: [f32; 4]) {
    use gl21 as gl;
    gl::Color4f(c[0], c[1], c[2], c[3]);
    gl::Begin(gl::QUADS);
    for [qx, qy, qw, qh] in [[x, y, w, t], [x, y + h - t, w, t], [x, y + t, t, h - 2.0 * t], [x + w - t, y + t, t, h - 2.0 * t]] {
        for (px, py) in [(qx, qy), (qx + qw, qy), (qx + qw, qy + qh), (qx, qy + qh)] {
            let (vx, vy) = ndc(px, py);
            gl::Vertex2f(vx, vy);
        }
    }
    gl::End();
}

/// The selection box: the accent edge of the game's menu buttons, with a soft
/// glow outside it and brighter corners.
unsafe fn draw_selection([x, y, w, h]: [f32; 4]) {
    use gl21 as gl;
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    // A dark line keeps it readable on light pictures, then the glow.
    frame_quads([x - 2.5, y - 2.5, w + 5.0, h + 5.0], 1.0, [PLATE[0], PLATE[1], PLATE[2], 0.55]);
    for (grow, a) in [(4.5, 0.10), (3.5, 0.18), (2.5, 0.30)] {
        frame_quads([x - grow, y - grow, w + 2.0 * grow, h + 2.0 * grow], 1.0, [ACCENT[0], ACCENT[1], ACCENT[2], a]);
    }
    frame_quads([x - 1.5, y - 1.5, w + 3.0, h + 3.0], 1.2, [ACCENT_HI[0], ACCENT_HI[1], ACCENT_HI[2], 0.95]);
    // Corners: short brackets, a little thicker.
    let (l, t) = (7.0_f32.min(w / 3.0), 2.0);
    let (x0, y0, x1, y1) = (x - 2.3, y - 2.3, x + w + 2.3, y + h + 2.3);
    gl::Color4f(CORNER[0], CORNER[1], CORNER[2], 1.0);
    gl::Begin(gl::QUADS);
    for [qx, qy, qw, qh] in [
        [x0, y0, l, t], [x0, y0, t, l],
        [x1 - l, y0, l, t], [x1 - t, y0, t, l],
        [x0, y1 - t, l, t], [x0, y1 - l, t, l],
        [x1 - l, y1 - t, l, t], [x1 - t, y1 - l, t, l],
    ] {
        for (px, py) in [(qx, qy), (qx + qw, qy), (qx + qw, qy + qh), (qx, qy + qh)] {
            let (vx, vy) = ndc(px, py);
            gl::Vertex2f(vx, vy);
        }
    }
    gl::End();
    gl::Disable(gl::BLEND);
}

/// The menu pointer: a triangle pointing up and left, its tip at `at`
/// (pixels from the top left of the viewport, `size` pixels: the whole
/// window), in the accent (bright at the tip, deeper at the base) with a dark
/// outline and a bright inner edge, 18 points across. `px` is window pixels
/// per point.
unsafe fn draw_pointer(at: (f32, f32), px: f32, size: (f32, f32)) {
    use gl21 as gl;
    const P: [(f32, f32); 3] = [(0.0, 0.0), (5.0, 18.0), (18.0, 5.0)];
    let v = |p: (f32, f32)| ((at.0 + p.0 * px) / size.0 * 2.0 - 1.0, 1.0 - (at.1 + p.1 * px) / size.1 * 2.0);
    let shade = |p: (f32, f32)| {
        let t = ((p.0 + p.1) / 23.0).min(1.0);
        [ACCENT_HI[0] + (ACCENT[0] * 0.75 - ACCENT_HI[0]) * t, ACCENT_HI[1] + (ACCENT[1] * 0.75 - ACCENT_HI[1]) * t, ACCENT_HI[2] + (ACCENT[2] * 0.75 - ACCENT_HI[2]) * t]
    };
    gl::ShadeModel(gl::SMOOTH);
    gl::Begin(gl::TRIANGLES);
    for p in P {
        let c = shade(p);
        gl::Color3f(c[0], c[1], c[2]);
        let (x, y) = v(p);
        gl::Vertex2f(x, y);
    }
    gl::End();
    // A bright edge just inside, then the dark outline.
    let inner = |p: (f32, f32)| {
        let (gx, gy) = (23.0 / 3.0, 23.0 / 3.0);
        (gx + (p.0 - gx) * 0.78, gy + (p.1 - gy) * 0.78)
    };
    gl::Enable(gl::BLEND);
    gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
    gl::LineWidth((px * 0.6).max(1.0));
    gl::Color4f(0.9, 1.0, 0.96, 0.55);
    gl::Begin(gl::LINE_LOOP);
    for p in P {
        let (x, y) = v(inner(p));
        gl::Vertex2f(x, y);
    }
    gl::End();
    gl::Disable(gl::BLEND);
    gl::LineWidth((px * 1.2).max(1.0));
    gl::Color3f(PLATE[0], PLATE[1], PLATE[2]);
    gl::Begin(gl::LINE_LOOP);
    for p in P {
        let (x, y) = v(p);
        gl::Vertex2f(x, y);
    }
    gl::End();
}

/// Draws the focus rectangle and the badges (GL state already set up for
/// untextured 2D in window space by `present`).
unsafe fn draw_overlay(focus: Option<[f32; 4]>, badges: &[Badge]) {
    use gl21 as gl;
    if let Some(r) = focus {
        draw_selection(r);
    }
    for bd in badges {
        let (cx, cy) = bd.at;
        // Dark rim, then the coloured disc.
        for (r, col) in [(10.0, [0.05, 0.05, 0.05]), (8.5, bd.colour)] {
            gl::Color3f(col[0], col[1], col[2]);
            gl::Begin(gl::TRIANGLE_FAN);
            let (vx, vy) = ndc(cx, cy);
            gl::Vertex2f(vx, vy);
            for k in 0..=24 {
                let a = k as f32 / 24.0 * std::f32::consts::TAU;
                let (vx, vy) = ndc(cx + r * a.cos(), cy + r * a.sin());
                gl::Vertex2f(vx, vy);
            }
            gl::End();
        }
        // The label in white, centred.
        let n = bd.label.chars().count() as f32;
        let px = if n > 1.0 { 1.5 } else { 2.0 };
        let width = (n * 4.0 - 1.0) * px;
        let (x0, y0) = (cx - width / 2.0, cy - 2.5 * px);
        gl::Color3f(1.0, 1.0, 1.0);
        gl::Begin(gl::QUADS);
        for (i, ch) in bd.label.chars().enumerate() {
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        let x = x0 + (i as f32 * 4.0 + col as f32) * px;
                        let y = y0 + row as f32 * px;
                        for (qx, qy) in [(x, y), (x + px, y), (x + px, y + px), (x, y + px)] {
                            let (vx, vy) = ndc(qx, qy);
                            gl::Vertex2f(vx, vy);
                        }
                    }
                }
            }
        }
        gl::End();
    }
}

impl Gfx {
    /// Opens the window (landscape: the game's 480 x 320 screen, scaled).
    pub fn new(rotation: f32) -> Result<Gfx, String> {
        // RED_WINDOW=WxH: another window size (tests of scaled output).
        let (ww, wh) = std::env::var("RED_WINDOW").ok().and_then(|v| {
            let (a, b) = v.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        }).unwrap_or((SCREEN_H * SCALE, SCREEN_W * SCALE));
        let mut window = Window::new("resident evil DEGENERATION (native)", ww, wh)?;
        let scale = std::env::var("RED_RENDER_SCALE").ok().and_then(|v| v.parse().ok());
        let scale = RENDER_SCALE.get().copied().or(scale).unwrap_or_else(|| {
            auto_n(&window)
        });
        AUTO.store(auto_n(&window), std::sync::atomic::Ordering::Relaxed);
        let _ = RENDER_SCALE.set(scale.clamp(1, 8));
        println!("render scale: {}", render_scale());
        let ctx = GLES1OnGL2Context::new(&mut window)?;
        let mut g = Gfx { window, ctx, strings: HashMap::new(), present_fbo: 0, present_tex: 0, fade: CrossFade::default(), movie_tex: 0, movie_on: false, rotation, frames: 0, extra: false, extra_frames: 0, pointer: None, pointer_live: false, focus: None, badges: Vec::new(), ui: Vec::new(), ui_for: UiFor::Menu, ui_notice: 0, scheme: crate::actions::Scheme::Keyboard, ui_prompt: 0..0, capture_next: false, captured: None };
        let desc = unsafe { g.gl().driver_description() };
        println!("OpenGL: {}", desc.replace('\n', ", "));
        Ok(g)
    }

    pub fn gl(&mut self) -> Box<dyn GLES + '_> {
        self.ctx.make_current(&mut self.window)
    }

    /// Shows a whole software-rendered frame (RGBA8, rows top to bottom) in
    /// the window, rotated like the GL path (the Airplay surface, cg.rs).
    pub unsafe fn present_pixels(&mut self, rgba: &[u8], w: u32, h: u32) {
        if self.movie_on {
            return;
        }
        let (ww, wh) = self.window.drawable_size();
        let rotation = self.rotation;
        let mut tex = self.present_tex;
        {
            let _g = self.gl();
            use gl21 as gl;
            let game_err = gl::GetError();
            // The game's framebuffer binding is not in PushAttrib: keep it and
            // put it back, or the game (which binds its FBO once, at start)
            // draws into the window's framebuffer from then on, a black
            // picture. Whether a software frame came after that bind was a
            // matter of timing: the random black screen.
            let mut old_fb = 0;
            gl::GetIntegerv(gl::FRAMEBUFFER_BINDING_EXT, &mut old_fb);
            let mut old_tex = 0;
            gl::GetIntegerv(gl::TEXTURE_BINDING_2D, &mut old_tex);
            gl::PushAttrib(gl::ALL_ATTRIB_BITS);
            if tex == 0 {
                gl::GenTextures(1, &mut tex);
            }
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, 0);
            gl::ActiveTexture(gl::TEXTURE0);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 4);
            gl::PixelStorei(gl::UNPACK_ROW_LENGTH, 0);
            gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGBA as _, w as _, h as _, 0, gl::RGBA, gl::UNSIGNED_BYTE, rgba.as_ptr() as *const _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as _);
            gl::Viewport(0, 0, ww as _, wh as _);
            gl::ClearColor(0.0, 0.0, 0.0, 1.0);
            gl::Clear(gl::COLOR_BUFFER_BIT);
            let (vx, vy, vw, vh) = crate::window::fit(ww, wh);
            gl::Viewport(vx.round() as _, vy.round() as _, vw.round() as _, vh.round() as _);
            for cap in [gl::LIGHTING, gl::DEPTH_TEST, gl::BLEND, gl::CULL_FACE, gl::FOG, gl::ALPHA_TEST, gl::SCISSOR_TEST] {
                gl::Disable(cap);
            }
            gl::Enable(gl::TEXTURE_2D);
            gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::REPLACE as _);
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PushMatrix();
                gl::LoadIdentity();
            }
            gl::Rotatef(rotation, 0.0, 0.0, 1.0);
            gl::Begin(gl::QUADS);
            // Rows are top to bottom: v = 0 is the top of the picture.
            for (u, v) in [(0.0f32, 1.0f32), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)] {
                gl::TexCoord2f(u, v);
                gl::Vertex2f(u * 2.0 - 1.0, (1.0 - v) * 2.0 - 1.0);
            }
            gl::End();
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PopMatrix();
            }
            gl::PopAttrib();
            gl::BindTexture(gl::TEXTURE_2D, old_tex as u32);
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, old_fb as u32);
            for _ in 0..16 {
                if gl::GetError() == 0 {
                    break;
                }
            }
            let _ = game_err;
        }
        self.present_tex = tex;
        if std::mem::take(&mut self.capture_next) {
            self.captured = Some(self.read_back_buffer(ww, wh));
        }
        self.swap();
        self.frames += 1;
    }

    /// Shows one movie frame (RGB rows top down) over the whole window (its own
    /// aspect kept, black around it) and counts it as a presented frame. Leaves the game's GL state as it was.
    pub unsafe fn show_movie(&mut self, rgb: &[u8], w: u32, h: u32) {
        let (ww, wh) = self.window.drawable_size();
        let mut tex = self.movie_tex;
        {
            let _g = self.gl();
            use gl21 as gl;
            let game_err = gl::GetError();
            let geti = |p: u32| {
                let mut v = 0;
                gl::GetIntegerv(p, &mut v);
                v
            };
            let old_fb = geti(gl::FRAMEBUFFER_BINDING_EXT) as u32;
            let old_active = geti(gl::ACTIVE_TEXTURE) as u32;
            let old_client = geti(gl::CLIENT_ACTIVE_TEXTURE) as u32;
            let old_array = geti(gl::ARRAY_BUFFER_BINDING) as u32;
            let old_unpack = geti(gl::UNPACK_ALIGNMENT);
            gl::PushAttrib(gl::ALL_ATTRIB_BITS);
            gl::PushClientAttrib(gl::CLIENT_ALL_ATTRIB_BITS);
            gl::ActiveTexture(gl::TEXTURE1);
            gl::Disable(gl::TEXTURE_2D);
            gl::ActiveTexture(gl::TEXTURE0);
            gl::ClientActiveTexture(gl::TEXTURE0);
            let old_tex = geti(gl::TEXTURE_BINDING_2D) as u32;
            if tex == 0 {
                gl::GenTextures(1, &mut tex);
            }
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, 0);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
            gl::TexImage2D(gl::TEXTURE_2D, 0, gl::RGB as _, w as _, h as _, 0, gl::RGB, gl::UNSIGNED_BYTE, rgb.as_ptr() as *const _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as _);
            gl::Viewport(0, 0, ww as _, wh as _);
            gl::ClearColor(0.0, 0.0, 0.0, 1.0);
            gl::Clear(gl::COLOR_BUFFER_BIT);
            // The movie keeps its own aspect ratio inside the window.
            let k = (ww as f32 / w as f32).min(wh as f32 / h as f32);
            let (vw, vh) = (w as f32 * k, h as f32 * k);
            gl::Viewport(((ww as f32 - vw) / 2.0).round() as _, ((wh as f32 - vh) / 2.0).round() as _, vw.round() as _, vh.round() as _);
            for cap in [
                gl::LIGHTING, gl::DEPTH_TEST, gl::BLEND, gl::CULL_FACE, gl::FOG, gl::ALPHA_TEST, gl::SCISSOR_TEST,
                gl::STENCIL_TEST, gl::COLOR_MATERIAL, gl::MATRIX_PALETTE_ARB,
            ] {
                gl::Disable(cap);
            }
            gl::ColorMask(1, 1, 1, 1);
            gl::Enable(gl::TEXTURE_2D);
            gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::REPLACE as _);
            gl::BindBuffer(gl::ARRAY_BUFFER, 0);
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PushMatrix();
                gl::LoadIdentity();
            }
            gl::Begin(gl::QUADS);
            // Rows are top down: v = 0 is the top of the picture.
            for (u, v) in [(0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)] {
                gl::TexCoord2f(u, v);
                gl::Vertex2f(u * 2.0 - 1.0, 1.0 - v * 2.0);
            }
            gl::End();
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PopMatrix();
            }
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, old_unpack);
            gl::BindTexture(gl::TEXTURE_2D, old_tex);
            gl::BindBuffer(gl::ARRAY_BUFFER, old_array);
            gl::PopClientAttrib();
            gl::PopAttrib();
            gl::ActiveTexture(old_active);
            gl::ClientActiveTexture(old_client);
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, old_fb);
            for _ in 0..16 {
                if gl::GetError() == 0 {
                    break;
                }
            }
            if game_err != 0 {
                let mut pending = GL_ERR_PENDING.lock().unwrap();
                if *pending == 0 {
                    *pending = game_err;
                }
            }
        }
        self.movie_tex = tex;
        if std::mem::take(&mut self.capture_next) {
            self.captured = Some(self.read_back_buffer(ww, wh));
        }
        self.swap();
        self.frames += 1;
    }

    /// The pointer's place in pixels: `p` (window units), or where the mouse
    /// is now.
    fn pointer_at(&self, p: (f32, f32)) -> (f32, f32) {
        let p = if self.pointer_live { self.window.mouse().unwrap_or(p) } else { p };
        let ((w, h), (pw, ph)) = (self.window.size(), self.window.drawable_size());
        (p.0 * pw as f32 / w.max(1) as f32, p.1 * ph as f32 / h.max(1) as f32)
    }

    /// Shows the bound renderbuffer in the window (presentRenderbuffer:).
    /// Draws it as a rotated, scaled quad and puts the game's GL state back.
    pub unsafe fn present(&mut self) {
        if self.movie_on {
            return;
        }
        let started = std::time::Instant::now();
        let (ww, wh) = self.window.drawable_size();
        let rotation = self.rotation;
        // The first frame of play after a menu (radio, story), of the take
        // screen or of the radio: what input.rs built before it is not drawn
        // (it builds the new ones on its next pass), only the notice.
        let h = crate::host_mut();
        crate::labels::update(h);
        let take = crate::take::up(self.frames);
        let case_full = !take && crate::casefull::up(self.frames);
        let dead = crate::dead::up(self.frames);
        let results = crate::results::up(self.frames);
        let round = crate::round::up(self.frames);
        let radio = !take && !case_full && !dead && !results && !round && crate::gamestate::radio_now(self.frames);
        let now_for = if take {
            Some(UiFor::Take)
        } else if case_full {
            Some(UiFor::CaseFull)
        } else if dead {
            Some(UiFor::Dead)
        } else if results {
            Some(UiFor::Results)
        } else if round {
            Some(UiFor::Round)
        } else if radio {
            Some(UiFor::Radio)
        } else if crate::gamestate::gameplay_now(self.frames) {
            Some(UiFor::Gameplay)
        } else {
            None
        };
        let stale = now_for.is_some_and(|f| f != self.ui_for);
        let pointer = if stale { None } else { self.pointer.map(|p| self.pointer_at(p)) };
        let mut focus = if stale { None } else { crate::menus::box_now(self.frames, self.focus) };
        let badges = if stale { Vec::new() } else { self.badges.clone() };
        let mut ui = if stale { self.ui.get(self.ui_notice..).unwrap_or_default().to_vec() } else { self.ui.clone() };
        // A cutscene's row (mock A2), with the game's skip arrow this frame;
        // the rail input.rs built for the screen before (Back on the
        // difficulty page as a new game starts) is not drawn under it.
        let story_row = crate::gamestate::story_row(self.frames);
        if story_row && !stale {
            let end = self.ui_notice.min(ui.len());
            for u in &mut ui[self.ui_prompt.end.min(end)..end] {
                *u = Ui::Rect([0.0; 4], [0.0; 4]);
            }
        }
        // The game drew its in-level message this frame (its step ran just
        // before this present): no interact prompt over it, also on the
        // first frames before input.rs has seen it. Nor over a screen the
        // port knows (phone, radio, story...) that ran this frame, before
        // input.rs has left gameplay (the prompt fades out only over the
        // climb, drop, jump or a cutscene, input.rs `menu`).
        let screen = !crate::gamestate::gameplay_now(self.frames) && crate::gamestate::screen_now(self.frames);
        if !stale && screen && self.ui_for == UiFor::Gameplay {
            // Nor the "?" and its key: the phone's page arrow is there.
            ui.drain(..self.ui_notice.min(ui.len()));
        } else if !stale && self.ui_prompt.end <= ui.len() && (crate::gamestate::message_up(self.frames) || screen) {
            ui.drain(self.ui_prompt.clone());
        }
        // The take screen's, the dead screen's and the radio's buttons, under
        // the rest.
        let (mut under, hover) = crate::take::frame(h, h.ui.now(), self.frames, self.scheme);
        if radio {
            under.extend(crate::take::radio(self.frames, self.scheme));
        }
        let (low, case_hover) = crate::casefull::frame(h.ui.now(), self.frames, self.scheme);
        under.extend(low);
        let (low, dead_hover) = crate::dead::frame(h.ui.now(), self.frames, self.scheme);
        under.extend(low);
        let (low, results_hover) = crate::results::frame(h.ui.now(), self.frames, self.scheme);
        under.extend(low);
        if take || case_full || dead || results {
            focus = if stale { None } else { hover.or(case_hover).or(dead_hover).or(results_hover) };
        }
        // The merchant's and the others': all built now, from the game as it
        // is, so right on their first frame too.
        let (low, round_focus) = crate::round::frame(h, h.ui.now(), self.frames, self.scheme);
        under.extend(low);
        if round {
            focus = round_focus;
        }
        // The phone's lists: the box on the row as the game draws it in this
        // frame; the Map's floor buttons, a note's keys and page count.
        if !stale {
            focus = crate::phone::box_now(h, self.frames, focus);
        }
        under.extend(crate::pda::frame(h, self.frames, self.scheme));
        if story_row {
            use crate::actions::{self, Act};
            // One entry, as the game has one skip arrow (mock 3, Variant 1,
            // 2026-12-20); E / A still press it, unshown.
            under.extend(actions::row(self.scheme, &[Act::Skip], actions::ROW_BOTTOM));
        }
        // The timed circles' key, as the game draws the circle this frame.
        under.extend(crate::qte::frame(h, self.frames, self.scheme));
        // The achievements' row in Extras or their page; the popup for a new
        // one, over the rest. It waits while something else has its place.
        under.extend(crate::achievements_ui::frame(self.frames));
        // Settings: the port's row, Mouse Speed.
        under.extend(crate::mouse_speed::frame(self.frames));
        // Options: the port's entry, or its page with its box.
        under.extend(crate::settings_ui::frame(self.frames));
        let recomp = crate::settings_ui::drawn_in(self.frames);
        let picture = crate::settings_ui::picture(self.frames);
        if recomp == Some(true) {
            focus = crate::settings_ui::focus();
        }
        if crate::achievements_ui::page_drawn(self.frames) {
            // Extras' box, until input.rs has seen the page.
            focus = None;
        }
        let place = {
            use crate::achievements_ui::Place;
            let playing = now_for == Some(UiFor::Gameplay) && !screen;
            let ended = results || (round && crate::notes::up(self.frames, crate::notes::CHAPTER));
            if !playing && !ended {
                Place::Away
            } else if playing && (stale || !self.ui_prompt.is_empty() || crate::gamestate::message_up(self.frames) || crate::controls::shown() || crate::take::visible() || crate::casefull::visible()) {
                Place::Taken
            } else {
                Place::Free
            }
        };
        ui.splice(0..0, under);
        ui.extend(crate::achievements_ui::popup(h.ui.now(), place));
        let (capture, frames) = (self.capture_next, self.frames);
        let (mut fbo, mut tex) = (self.present_fbo, self.present_tex);
        let (now, mut fade) = (h.ui.now(), std::mem::take(&mut self.fade));
        {
            let _g = self.gl(); // makes the context current; gl21 calls below use it
            use gl21 as gl;
            // presentRenderbuffer: is not a GL call on iOS, so it must leave no
            // GL error. Keep an error the game left for its own glGetError,
            // and clear the ones this code raises (the driver's glPopAttrib
            // gives GL_INVALID_OPERATION every frame). A leftover error made
            // the game's texture creation fail: Chris's body was never drawn.
            let game_err = gl::GetError();
            let geti = |p: u32| {
                let mut v = 0;
                gl::GetIntegerv(p, &mut v);
                v
            };
            let rb = geti(gl::RENDERBUFFER_BINDING_EXT) as u32;
            let (mut w, mut h) = (0, 0);
            gl::GetRenderbufferParameterivEXT(gl::RENDERBUFFER_EXT, gl::RENDERBUFFER_WIDTH_EXT, &mut w);
            gl::GetRenderbufferParameterivEXT(gl::RENDERBUFFER_EXT, gl::RENDERBUFFER_HEIGHT_EXT, &mut h);
            let old_fb = geti(gl::FRAMEBUFFER_BINDING_EXT) as u32;
            let old_active = geti(gl::ACTIVE_TEXTURE) as u32;
            let old_client = geti(gl::CLIENT_ACTIVE_TEXTURE) as u32;
            let old_array = geti(gl::ARRAY_BUFFER_BINDING) as u32;
            gl::PushAttrib(gl::ALL_ATTRIB_BITS);
            gl::PushClientAttrib(gl::CLIENT_ALL_ATTRIB_BITS);
            gl::ActiveTexture(gl::TEXTURE1);
            gl::Disable(gl::TEXTURE_2D);
            gl::ActiveTexture(gl::TEXTURE0);
            gl::ClientActiveTexture(gl::TEXTURE0);
            let old_tex = geti(gl::TEXTURE_BINDING_2D) as u32;
            if fbo == 0 {
                gl::GenFramebuffersEXT(1, &mut fbo);
                gl::GenTextures(1, &mut tex);
            }
            // Renderbuffer -> texture.
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, fbo);
            gl::FramebufferRenderbufferEXT(gl::FRAMEBUFFER_EXT, gl::COLOR_ATTACHMENT0_EXT, gl::RENDERBUFFER_EXT, rb);
            gl::BindTexture(gl::TEXTURE_2D, tex);
            gl::CopyTexImage2D(gl::TEXTURE_2D, 0, gl::RGB, 0, 0, w, h, 0);
            // RED_RBCHECK=1: with each screenshot, how bright the game's own
            // renderbuffer is (is a black picture the game's or the port's?).
            if capture && std::env::var_os("RED_RBCHECK").is_some() {
                let mut px = vec![0u8; (w * h * 4) as usize];
                gl::ReadPixels(0, 0, w, h, gl::RGBA, gl::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
                let sum: u64 = px.chunks(4).map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum();
                let status = gl::CheckFramebufferStatusEXT(gl::FRAMEBUFFER_EXT);
                println!("rbcheck frame {frames}: rb {rb} {w}x{h} fbo {fbo} status {status:#x} mean {:.2}", sum as f64 / (w * h * 3).max(1) as f64);
            }
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, 0);
            // Texture -> window.
            // The 3:2 picture, centred; the black bars come from the Clear
            // below (Clear fills the whole window, not just the viewport).
            let (vx, vy, vw, vh) = crate::window::fit(ww, wh);
            gl::Viewport(vx.round() as _, vy.round() as _, vw.round() as _, vh.round() as _);
            for cap in [
                gl::LIGHTING, gl::DEPTH_TEST, gl::BLEND, gl::CULL_FACE, gl::FOG, gl::ALPHA_TEST, gl::SCISSOR_TEST,
                gl::STENCIL_TEST, gl::COLOR_MATERIAL, gl::MATRIX_PALETTE_ARB,
            ] {
                gl::Disable(cap);
            }
            gl::ColorMask(1, 1, 1, 1);
            gl::Enable(gl::TEXTURE_2D);
            gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::REPLACE as _);
            gl::BindBuffer(gl::ARRAY_BUFFER, 0);
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PushMatrix();
                gl::LoadIdentity();
            }
            gl::Rotatef(rotation, 0.0, 0.0, 1.0);
            gl::ClearColor(0.0, 0.0, 0.0, 1.0);
            gl::Clear(gl::COLOR_BUFFER_BIT);
            gl::Begin(gl::QUADS);
            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                gl::TexCoord2f(u, v);
                gl::Vertex2f(u * 2.0 - 1.0, v * 2.0 - 1.0);
            }
            gl::End();
            UI_PX_PER_PT.store((vw / 480.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
            if !ui.is_empty() {
                gl::LoadIdentity();
                gl::Disable(gl::TEXTURE_2D);
                draw_ui(&ui);
            }
            if focus.is_some() || !badges.is_empty() {
                gl::LoadIdentity();
                gl::Disable(gl::TEXTURE_2D);
                draw_overlay(focus, &badges);
            }
            fade.frame(picture, now, (ww, wh));
            // The menu pointer, over everything.
            if let Some(at) = pointer {
                gl::LoadIdentity();
                gl::Disable(gl::TEXTURE_2D);
                // Over the whole window, black bars too.
                gl::Viewport(0, 0, ww as _, wh as _);
                draw_pointer(at, vw / 480.0, (ww as f32, wh as f32));
            }
            for mode in [gl::TEXTURE, gl::PROJECTION, gl::MODELVIEW] {
                gl::MatrixMode(mode);
                gl::PopMatrix();
            }
            gl::BindTexture(gl::TEXTURE_2D, old_tex);
            gl::BindBuffer(gl::ARRAY_BUFFER, old_array);
            gl::PopClientAttrib();
            gl::PopAttrib();
            gl::ActiveTexture(old_active);
            gl::ClientActiveTexture(old_client);
            gl::BindFramebufferEXT(gl::FRAMEBUFFER_EXT, old_fb);
            gl::BindRenderbufferEXT(gl::RENDERBUFFER_EXT, rb);
            for _ in 0..16 {
                if gl::GetError() == 0 {
                    break;
                }
            }
            if game_err != 0 {
                let mut pending = GL_ERR_PENDING.lock().unwrap();
                if *pending == 0 {
                    *pending = game_err;
                }
            }
        }
        self.present_fbo = fbo;
        self.present_tex = tex;
        self.fade = fade;
        // A screenshot is read from the back buffer before the swap: what the
        // front buffer holds after a swap is undefined (Mesa on Wayland gives
        // garbage; NVIDIA on Windows happened to keep the frame).
        if self.extra {
            if std::mem::take(&mut self.capture_next) {
                self.captured = Some(self.read_back_buffer(ww, wh));
            }
            self.swap();
            self.extra_frames += 1;
            return;
        }
        if std::mem::take(&mut self.capture_next) {
            self.captured = Some(self.read_back_buffer(ww, wh));
        }
        self.swap();
        crate::frametime::frame(self.frames, started.elapsed().as_secs_f32() * 1000.0, now_for == Some(UiFor::Gameplay));
        self.frames += 1;
    }
}

/// Options <-> the Recomp settings page <-> its Controls page: the picture as it was at the change
/// is drawn over the new one, less and less. The game's rows go in one step,
/// so nothing is ever drawn without either.
#[derive(Default)]
struct CrossFade {
    /// The picture of the last frame, and the one going away.
    last: u32,
    from: u32,
    /// Which picture was in the last frame (None: none of them).
    page: Option<u32>,
    since: Option<f64>,
}

impl CrossFade {
    /// The window as drawn now, without the pointer. `page`: which picture
    /// (settings_ui.rs `picture`; None: another screen).
    unsafe fn frame(&mut self, page: Option<u32>, now: f64, (ww, wh): (u32, u32)) {
        use gl21 as gl;
        let was = std::mem::replace(&mut self.page, page);
        if page.is_none() {
            self.since = None;
            return;
        }
        if self.last == 0 {
            gl::GenTextures(1, &mut self.last);
            gl::GenTextures(1, &mut self.from);
        }
        if was.is_some() && was != page {
            std::mem::swap(&mut self.last, &mut self.from);
            self.since = Some(now);
        }
        let left = self.since.map_or(0.0, |t| 1.0 - (now - t) / crate::settings_ui::FADE) as f32;
        gl::Viewport(0, 0, ww as _, wh as _);
        if left > 0.0 {
            gl::MatrixMode(gl::MODELVIEW);
            gl::LoadIdentity();
            gl::Enable(gl::TEXTURE_2D);
            gl::BindTexture(gl::TEXTURE_2D, self.from);
            gl::TexEnvi(gl::TEXTURE_ENV, gl::TEXTURE_ENV_MODE, gl::MODULATE as _);
            gl::Enable(gl::BLEND);
            gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
            gl::Color4f(1.0, 1.0, 1.0, left);
            gl::Begin(gl::QUADS);
            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                gl::TexCoord2f(u, v);
                gl::Vertex2f(u * 2.0 - 1.0, v * 2.0 - 1.0);
            }
            gl::End();
            gl::Disable(gl::BLEND);
            gl::Disable(gl::TEXTURE_2D);
        } else {
            self.since = None;
        }
        gl::BindTexture(gl::TEXTURE_2D, self.last);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as _);
        gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::LINEAR as _);
        gl::CopyTexImage2D(gl::TEXTURE_2D, 0, gl::RGB, 0, 0, ww as _, wh as _, 0);
    }
}

impl Gfx {
    /// Shows the drawn frame (SDL_GL_SwapWindow) with framebuffer 0, the
    /// window's, bound: on macOS (Apple's OpenGL on Metal, the view's layer)
    /// a swap made while another framebuffer is bound never reaches the
    /// window, which stays black (found in RE4: the game's own framebuffer is
    /// bound again before the swap). The game's binding is put back.
    /// Windows / Linux: the swap alone.
    fn swap(&mut self) {
        #[cfg(target_os = "macos")]
        unsafe {
            let mut fb = 0;
            {
                let _g = self.gl();
                gl21::GetIntegerv(gl21::FRAMEBUFFER_BINDING_EXT, &mut fb);
                gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, 0);
            }
            self.window.swap_window();
            let _g = self.gl();
            gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, fb as u32);
        }
        #[cfg(not(target_os = "macos"))]
        self.window.swap_window();
    }

    /// Saves what the window shows now as a 24-bit BMP (for checking a run).
    /// The picture is the game's own output: keep it in build/, never share it.
    /// The window's back buffer as BGR rows, bottom-up (call before the swap).
    unsafe fn read_back_buffer(&mut self, w: u32, h: u32) -> (u32, u32, Vec<u8>) {
        let mut px = vec![0u8; (w * h * 3) as usize];
        let _g = self.gl();
        let mut old_fb = 0;
        let mut old_align = 0;
        gl21::GetIntegerv(gl21::FRAMEBUFFER_BINDING_EXT, &mut old_fb);
        gl21::GetIntegerv(gl21::PACK_ALIGNMENT, &mut old_align);
        gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, 0);
        gl21::ReadBuffer(gl21::BACK);
        gl21::PixelStorei(gl21::PACK_ALIGNMENT, 1);
        gl21::ReadPixels(0, 0, w as _, h as _, gl21::BGR, gl21::UNSIGNED_BYTE, px.as_mut_ptr() as *mut _);
        gl21::PixelStorei(gl21::PACK_ALIGNMENT, old_align);
        gl21::BindFramebufferEXT(gl21::FRAMEBUFFER_EXT, old_fb as u32);
        while gl21::GetError() != 0 {} // leave no error for the game's glGetError
        (w, h, px)
    }

    pub unsafe fn save_window_bmp(&mut self, path: &std::path::Path) -> Result<(), String> {
        let (w, h, px) = self.captured.take().ok_or("no frame was captured for this screenshot")?;
        let row = (w * 3 + 3) & !3;
        let size = 54 + row * h;
        let mut f = Vec::with_capacity(size as usize);
        f.extend_from_slice(b"BM");
        for v in [size, 0, 54, 40, w, h] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.extend_from_slice(&1u16.to_le_bytes());
        f.extend_from_slice(&24u16.to_le_bytes());
        for v in [0u32, row * h, 2835, 2835, 0, 0] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        for y in 0..h {
            let start = (y * w * 3) as usize;
            f.extend_from_slice(&px[start..start + (w * 3) as usize]);
            f.extend(std::iter::repeat(0).take((row - w * 3) as usize));
        }
        std::fs::write(path, f).map_err(|e| e.to_string())
    }
}

/// Client arrays the GL layer implements (vertex, normal, color, texcoord).
const CLIENT_ARRAYS: [u32; 4] = [0x8074, 0x8075, 0x8076, 0x8078];

/// The GL functions the game imports that are handled here.
pub fn is_gl(name: &str) -> bool {
    name.starts_with("gl") && !matches!(name, "glCurrentPaletteMatrixOES" | "glMatrixIndexPointerOES" | "glWeightPointerOES")
}

// Formats glGetIntegerv reports as compressed (as touchHLE: PVRTC + paletted).
const COMPRESSED_FORMATS: &[u32] = &[
    gles11::COMPRESSED_RGBA_PVRTC_2BPPV1_IMG,
    gles11::COMPRESSED_RGBA_PVRTC_4BPPV1_IMG,
    gles11::COMPRESSED_RGB_PVRTC_2BPPV1_IMG,
    gles11::COMPRESSED_RGB_PVRTC_4BPPV1_IMG,
    gles11::PALETTE4_R5_G6_B5_OES,
    gles11::PALETTE4_RGB5_A1_OES,
    gles11::PALETTE4_RGB8_OES,
    gles11::PALETTE4_RGBA4_OES,
    gles11::PALETTE4_RGBA8_OES,
    gles11::PALETTE8_R5_G6_B5_OES,
    gles11::PALETTE8_RGB5_A1_OES,
    gles11::PALETTE8_RGB8_OES,
    gles11::PALETTE8_RGBA4_OES,
    gles11::PALETTE8_RGBA8_OES,
];

/// glGetString answers of the real device (iPod touch 2nd gen, iOS 4.2.1; the
/// same values touchHLE reports).
fn gl_string(name: u32) -> &'static str {
    match name {
        gles11::VENDOR => "Imagination Technologies",
        gles11::RENDERER => "PowerVR MBXLite with VGPLite",
        gles11::VERSION => "OpenGL ES-CM 1.1 (76)",
        _ => "GL_APPLE_framebuffer_multisample GL_APPLE_texture_max_level GL_EXT_discard_framebuffer GL_EXT_texture_filter_anisotropic GL_EXT_texture_lod_bias GL_IMG_read_format GL_IMG_texture_compression_pvrtc GL_IMG_texture_format_BGRA8888 GL_OES_blend_subtract GL_OES_compressed_paletted_texture GL_OES_depth24 GL_OES_draw_texture GL_OES_framebuffer_object GL_OES_mapbuffer GL_OES_matrix_palette GL_OES_point_size_array GL_OES_point_sprite GL_OES_read_format GL_OES_rgb8_rgba8 GL_OES_texture_mirrored_repeat GL_OES_vertex_array_object ",
    }
}

/// touchHLE's workaround: fog with start == end draws nothing on desktop GL.
unsafe fn clamp_fog(g: &mut dyn GLES) -> Option<(f32, f32)> {
    let mut on = 0;
    g.GetBooleanv(gles11::FOG, &mut on);
    if on != 0 {
        let (mut s, mut e) = (0.0, 0.0);
        g.GetFloatv(gles11::FOG_START, &mut s);
        g.GetFloatv(gles11::FOG_END, &mut e);
        if s == e {
            g.Fogf(gles11::FOG_START, e - 0.001);
            return Some((s, e));
        }
    }
    None
}
unsafe fn restore_fog(g: &mut dyn GLES, b: Option<(f32, f32)>) {
    if let Some((s, e)) = b {
        g.Fogf(gles11::FOG_START, s);
        g.Fogf(gles11::FOG_END, e);
    }
}

/// Runs the game's GL call `name`. Returns false if it isn't one handled here.
pub fn call(h: &mut Host, c: &mut Cpu, name: &str) -> bool {
    if !is_gl(name) {
        return false;
    }
    if h.gfx.is_none() {
        if !h.gl_warned {
            h.gl_warned = true;
            println!("{name} called before an EAGLContext exists (ignored)");
        }
        c.r[0] = 0;
        return true;
    }
    let a: [u32; 9] = std::array::from_fn(|i| crate::os::arg(h, c, i as u32));
    let f = |i: usize| f32::from_bits(a[i]);
    let int = |i: usize| a[i] as i32;
    let base = h.base;
    let p = |i: usize| if a[i] == 0 { std::ptr::null_mut() } else { unsafe { base.add(a[i] as usize) as *mut std::ffi::c_void } };
    if name == "glGetString" {
        if let Some(&s) = h.gfx.as_ref().unwrap().strings.get(&a[0]) {
            c.r[0] = s;
        } else {
            let text = gl_string(a[0]);
            let s = crate::os::alloc_zeroed(h, text.len() as u32 + 1);
            for (k, b) in text.bytes().enumerate() {
                h.wr8(s + k as u32, b);
            }
            h.gfx.as_mut().unwrap().strings.insert(a[0], s);
            c.r[0] = s;
        }
        return true;
    }
    let gfx = h.gfx.as_mut().unwrap();
    let frame = gfx.frames;
    let rotation = gfx.rotation;
    let mut gb = gfx.gl();
    let g: &mut dyn GLES = gb.as_mut();
    // Argument `i` as a pointer, or as an offset into the buffer bound at `binding`.
    macro_rules! array_ptr {
        ($i:expr, $binding:expr) => {{
            let mut bound = 0;
            g.GetIntegerv($binding, &mut bound);
            if bound != 0 {
                a[$i] as usize as *const std::ffi::c_void
            } else {
                p($i) as *const std::ffi::c_void
            }
        }};
    }
    let ab = gles11::ARRAY_BUFFER_BINDING;
    let r0: u32 = unsafe {
        match name {
            "glGetError" => match std::mem::take(&mut *GL_ERR_PENDING.lock().unwrap()) {
                0 => g.GetError(),
                e => e,
            },
            // GL_MATRIX_PALETTE_OES: the same calls RE_VS v7-v9 NOP for touchHLE.
            "glEnable" | "glDisable" | "glIsEnabled" if a[0] == 0x8840 => 0,
            "glEnable" => {
                g.Enable(a[0]);
                0
            }
            "glDisable" => {
                g.Disable(a[0]);
                0
            }
            "glEnableClientState" | "glDisableClientState" if !CLIENT_ARRAYS.contains(&a[0]) => {
                // Matrix-palette arrays (skinning) aren't in touchHLE's layer yet: note and skip.
                if h.ui.log.len() < 200 {
                    h.ui.log.push(format!("{name}({:#x}) skipped: array not supported", a[0]));
                }
                0
            }
            "glEnableClientState" => {
                g.EnableClientState(a[0]);
                0
            }
            "glDisableClientState" => {
                g.DisableClientState(a[0]);
                0
            }
            "glClientActiveTexture" => {
                g.ClientActiveTexture(a[0]);
                0
            }
            "glActiveTexture" => {
                g.ActiveTexture(a[0]);
                0
            }
            "glGetIntegerv" => {
                match a[0] {
                    gles11::NUM_COMPRESSED_TEXTURE_FORMATS => *(p(1) as *mut i32) = COMPRESSED_FORMATS.len() as i32,
                    gles11::COMPRESSED_TEXTURE_FORMATS => {
                        for (k, &fmt) in COMPRESSED_FORMATS.iter().enumerate() {
                            *(p(1) as *mut i32).add(k) = fmt as i32;
                        }
                    }
                    0x8cdf | 0x8d57 => *(p(1) as *mut i32) = 1, // MAX_COLOR_ATTACHMENTS, MAX_SAMPLES
                    pname => g.GetIntegerv(pname, p(1) as *mut i32),
                }
                0
            }
            "glHint" => {
                g.Hint(a[0], a[1]);
                0
            }
            "glFlush" => {
                g.Flush();
                0
            }
            "glAlphaFunc" => {
                g.AlphaFunc(a[0], f(1));
                0
            }
            "glBlendFunc" => {
                g.BlendFunc(a[0], a[1]);
                0
            }
            "glColorMask" => {
                g.ColorMask(a[0] as u8, a[1] as u8, a[2] as u8, a[3] as u8);
                0
            }
            "glCullFace" => {
                g.CullFace(a[0]);
                0
            }
            "glDepthFunc" => {
                g.DepthFunc(a[0]);
                0
            }
            "glDepthMask" => {
                g.DepthMask(a[0] as u8);
                0
            }
            "glFrontFace" => {
                g.FrontFace(a[0]);
                0
            }
            "glPolygonOffset" => {
                g.PolygonOffset(f(0), f(1));
                0
            }
            "glShadeModel" => {
                g.ShadeModel(a[0]);
                0
            }
            "glScissor" => {
                let k = render_scale();
                g.Scissor(int(0) * k, int(1) * k, int(2) * k, int(3) * k);
                0
            }
            "glViewport" => {
                let k = render_scale();
                g.Viewport(int(0) * k, int(1) * k, int(2) * k, int(3) * k);
                0
            }
            "glFogf" => {
                g.Fogf(a[0], f(1));
                0
            }
            "glFogfv" => {
                g.Fogfv(a[0], p(1) as *const f32);
                0
            }
            "glLightf" => {
                g.Lightf(a[0], a[1], f(2));
                0
            }
            "glLightfv" => {
                g.Lightfv(a[0], a[1], p(2) as *const f32);
                0
            }
            "glLightModelf" => {
                g.LightModelf(a[0], f(1));
                0
            }
            "glLightModelfv" => {
                g.LightModelfv(a[0], p(1) as *const f32);
                0
            }
            "glMaterialf" => {
                g.Materialf(a[0], a[1], f(2));
                0
            }
            "glMaterialfv" => {
                g.Materialfv(a[0], a[1], p(2) as *const f32);
                0
            }
            // Buffers
            "glGenBuffers" => {
                g.GenBuffers(int(0), p(1) as *mut u32);
                0
            }
            "glDeleteBuffers" => {
                g.DeleteBuffers(int(0), p(1) as *const u32);
                0
            }
            "glBindBuffer" => {
                g.BindBuffer(a[0], a[1]);
                0
            }
            "glBufferData" => {
                g.BufferData(a[0], a[1] as i32 as _, p(2), a[3]);
                0
            }
            "glBufferSubData" => {
                g.BufferSubData(a[0], a[1] as i32 as _, a[2] as i32 as _, p(3));
                0
            }
            // Vertex data
            "glColor4f" => {
                g.Color4f(f(0), f(1), f(2), f(3));
                0
            }
            "glColorPointer" => {
                let q = array_ptr!(3, ab);
                *CP_DEBUG.lock().unwrap() = (a[0], a[1], a[2], q as usize);
                g.ColorPointer(int(0), a[1], int(2), q);
                0
            }
            "glNormalPointer" => {
                let q = array_ptr!(2, ab);
                g.NormalPointer(a[0], int(1), q);
                0
            }
            "glTexCoordPointer" => {
                let q = array_ptr!(3, ab);
                let mut bound = 0;
                g.GetIntegerv(ab, &mut bound);
                crate::hud::set_texcoords(int(0), a[1], int(2), (bound == 0).then_some(q as *const u8));
                g.TexCoordPointer(int(0), a[1], int(2), q);
                0
            }
            "glVertexPointer" => {
                let q = array_ptr!(3, ab);
                let mut bound = 0;
                g.GetIntegerv(ab, &mut bound);
                *VP_DEBUG.lock().unwrap() = (a[0], a[1], a[2], a[3], bound != 0);
                crate::hud::set_vertices(int(0), a[1], int(2), (bound == 0).then_some(q as *const u8));
                g.VertexPointer(int(0), a[1], int(2), q);
                0
            }
            "glDrawArrays" => {
                crate::textures::pump(&mut *g);
                let idx: Vec<u32> = (a[1]..a[1].wrapping_add(a[2])).collect();
                match hud_filter(g, a[0], &idx, rotation) {
                    crate::hud::Filter::Skip => {}
                    crate::hud::Filter::Triangles(t) => draw_triangles(g, &t),
                    crate::hud::Filter::Moved(m) => with_projection(g, &m, |g| g.DrawArrays(a[0], int(1), int(2))),
                    crate::hud::Filter::Draw => {
                        let fog = clamp_fog(g);
                        g.DrawArrays(a[0], int(1), int(2));
                        restore_fog(g, fog);
                    }
                }
                0
            }
            "glDrawElements" => {
                crate::textures::pump(&mut *g);
                let q = array_ptr!(3, gles11::ELEMENT_ARRAY_BUFFER_BINDING);
                if debug_draws() {
                    let mut eb = 0;
                    g.GetIntegerv(gles11::ELEMENT_ARRAY_BUFFER_BINDING, &mut eb);
                    let (mut mv, mut pr) = ([0f32; 16], [0f32; 16]);
                    g.GetFloatv(gles11::MODELVIEW_MATRIX, mv.as_mut_ptr());
                    g.GetFloatv(gles11::PROJECTION_MATRIX, pr.as_mut_ptr());
                    let mut mode = 0;
                    g.GetIntegerv(gles11::MATRIX_MODE, &mut mode);
                    log_draw(base, a[1], a[2], a[3], eb != 0, &mv, &pr, mode as u32);
                }
                // RED_GLSTATE=F: the colour / texture / blend state of every
                // draw in presented frame F.
                if gl_state_frame().is_some_and(|f| crate::host().gfx.as_ref().map_or(0, |x| x.frames) >= f) && {
                    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                    N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 6
                } {
                    let mut col = [0f32; 4];
                    g.GetFloatv(gles11::CURRENT_COLOR, col.as_mut_ptr());
                    let gi = |g: &mut dyn GLES, p: u32| {
                        let mut v = 0;
                        g.GetIntegerv(p, &mut v);
                        v
                    };
                    let tex = gi(g, gles11::TEXTURE_BINDING_2D);
                    let (bs, bd) = (gi(g, gles11::BLEND_SRC), gi(g, gles11::BLEND_DST));
                    let mut env = 0;
                    g.GetTexEnviv(gles11::TEXTURE_ENV, gles11::TEXTURE_ENV_MODE, &mut env);
                    let on = |g: &mut dyn GLES, c: u32| g.IsEnabled(c) != 0;
                    let (cs, ct, cst, cq) = *CP_DEBUG.lock().unwrap();
                    if on(g, gles11::COLOR_ARRAY) && cq != 0 {
                        // The first 4 vertices' colours.
                        let step = if cst == 0 { cs * if ct == gles11::UNSIGNED_BYTE { 1 } else { 4 } } else { cst } as usize;
                        let v: Vec<String> = (0..4)
                            .map(|k| {
                                let at = (cq + k * step) as *const u8;
                                if ct == gles11::UNSIGNED_BYTE {
                                    format!("{:?}", std::slice::from_raw_parts(at, 4))
                                } else {
                                    format!("{:?}", std::slice::from_raw_parts(at as *const i32, 4))
                                }
                            })
                            .collect();
                        println!("glstate: colours {ct:#x} {}", v.join(" "));
                    }
                    let mut dr = [0f32; 2];
                    gl21::GetFloatv(gl21::DEPTH_RANGE, dr.as_mut_ptr());
                    let mut cd = [0f32; 1];
                    gl21::GetFloatv(gl21::DEPTH_CLEAR_VALUE, cd.as_mut_ptr());
                    let gr = |p: u32| { let mut v = 0; gl21::GetIntegerv(p, &mut v); v };
                    let (df, dm, db) = (gr(gl21::DEPTH_FUNC), gr(gl21::DEPTH_WRITEMASK), gr(gl21::DEPTH_BITS));
                    eprintln!("glstate: fb binding {}", gr(gl21::FRAMEBUFFER_BINDING_EXT));
                    println!("glstate: depth func {df:#x} mask {dm} bits {db} range {dr:?} clear {cd:?}");
                    println!(
                        "glstate: {} idx, colour {col:?}, colour array {}, tex2d {} tex {tex} env {env:#x}, blend {} {bs:#x}/{bd:#x}, lighting {}, alpha test {}, depth {}",
                        a[1], on(g, gles11::COLOR_ARRAY), on(g, gles11::TEXTURE_2D), on(g, gles11::BLEND), on(g, gles11::LIGHTING), on(g, gles11::ALPHA_TEST), on(g, gles11::DEPTH_TEST)
                    );
                }
                // Client-side indices: hud.rs may hide some of the triangles.
                let mut eb = 0;
                g.GetIntegerv(gles11::ELEMENT_ARRAY_BUFFER_BINDING, &mut eb);
                let filt = if eb == 0 && !q.is_null() {
                    let n = a[1] as usize;
                    let idx: Vec<u32> = match a[2] {
                        gles11::UNSIGNED_SHORT => (0..n).map(|k| (q as *const u16).add(k).read_unaligned() as u32).collect(),
                        gles11::UNSIGNED_BYTE => (0..n).map(|k| *(q as *const u8).add(k) as u32).collect(),
                        _ => Vec::new(),
                    };
                    if idx.is_empty() { crate::hud::Filter::Draw } else { hud_filter(g, a[0], &idx, rotation) }
                } else {
                    crate::hud::Filter::Draw
                };
                match filt {
                    crate::hud::Filter::Skip => {}
                    crate::hud::Filter::Triangles(t) => draw_triangles(g, &t),
                    crate::hud::Filter::Moved(m) => with_projection(g, &m, |g| g.DrawElements(a[0], int(1), a[2], q)),
                    crate::hud::Filter::Draw => {
                        let fog = clamp_fog(g);
                        g.DrawElements(a[0], int(1), a[2], q);
                        restore_fog(g, fog);
                    }
                }
                0
            }
            "glClear" => {
                if gl_state_frame().is_some_and(|f| crate::host().gfx.as_ref().map_or(0, |x| x.frames) >= f) {
                    let mut cd = [0f32; 1];
                    gl21::GetFloatv(gl21::DEPTH_CLEAR_VALUE, cd.as_mut_ptr());
                    let mut dm = 0;
                    gl21::GetIntegerv(gl21::DEPTH_WRITEMASK, &mut dm);
                    let mut sc = 0;
                    gl21::GetIntegerv(gl21::SCISSOR_TEST, &mut sc);
                    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                    if N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 3 {
                        println!("glstate: clear {:#x}, depth clear {cd:?} mask {dm} scissor {sc}", a[0]);
                    }
                }
                g.Clear(a[0]);
                0
            }
            "glClearColor" => {
                g.ClearColor(f(0), f(1), f(2), f(3));
                0
            }
            // Textures
            "glPixelStorei" => {
                g.PixelStorei(a[0], int(1));
                0
            }
            "glGenTextures" => {
                g.GenTextures(int(0), p(1) as *mut u32);
                0
            }
            "glDeleteTextures" => {
                crate::textures::on_delete(std::slice::from_raw_parts(p(1) as *const u32, int(0).max(0) as usize));
                g.DeleteTextures(int(0), p(1) as *const u32);
                0
            }
            "glBindTexture" => {
                g.BindTexture(a[0], a[1]);
                0
            }
            "glTexParameteri" => {
                g.TexParameteri(a[0], a[1], crate::textures::filter(a[1], int(2) as f32) as i32);
                0
            }
            "glTexParameterf" => {
                g.TexParameterf(a[0], a[1], crate::textures::filter(a[1], f(2)));
                0
            }
            "glTexImage2D" => {
                if a[5] != 0 {
                    eprintln!("glTexImage2D with border {}: {:x?} (lr {:#x})", a[5], &a[..9], c.r[14]);
                    c.r[0] = 0;
                    return true;
                }
                let t0 = std::time::Instant::now();
                g.TexImage2D(a[0], int(1), int(2), int(3), int(4), int(5), a[6], a[7], p(8));
                crate::textures::on_upload(&mut *g, a[0], int(1), a[6], a[7], a[3], a[4], 0, p(8) as *const u8);
                crate::frametime::texture(t0);
                0
            }
            "glTexSubImage2D" => {
                g.TexSubImage2D(a[0], int(1), int(2), int(3), int(4), int(5), a[6], a[7], p(8));
                0
            }
            "glCompressedTexImage2D" => {
                let t0 = std::time::Instant::now();
                g.CompressedTexImage2D(a[0], int(1), a[2], int(3), int(4), int(5), int(6), p(7));
                crate::textures::on_upload(&mut *g, a[0], int(1), a[2], 0, a[3], a[4], a[6] as usize, p(7) as *const u8);
                crate::frametime::texture(t0);
                0
            }
            "glTexEnvf" => {
                g.TexEnvf(a[0], a[1], f(2));
                0
            }
            "glTexEnvfv" => {
                g.TexEnvfv(a[0], a[1], p(2) as *const f32);
                0
            }
            // Matrices
            "glMatrixMode" => {
                g.MatrixMode(a[0]);
                0
            }
            "glLoadIdentity" => {
                g.LoadIdentity();
                0
            }
            "glLoadMatrixf" => {
                g.LoadMatrixf(p(0) as *const f32);
                0
            }
            "glMultMatrixf" => {
                g.MultMatrixf(p(0) as *const f32);
                0
            }
            "glPushMatrix" => {
                g.PushMatrix();
                0
            }
            "glPopMatrix" => {
                g.PopMatrix();
                0
            }
            "glRotatef" => {
                g.Rotatef(f(0), f(1), f(2), f(3));
                0
            }
            "glScalef" => {
                g.Scalef(f(0), f(1), f(2));
                0
            }
            "glTranslatef" => {
                g.Translatef(f(0), f(1), f(2));
                0
            }
            "glOrthof" => {
                g.Orthof(f(0), f(1), f(2), f(3), f(4), f(5));
                0
            }
            "glFrustumf" => {
                g.Frustumf(f(0), f(1), f(2), f(3), f(4), f(5));
                0
            }
            // Fixed-point (16.16) variants: Airplay's GL layer uses these.
            "glFogx" => { g.Fogx(a[0], int(1)); 0 }
            "glFogxv" => { g.Fogxv(a[0], p(1) as *const i32); 0 }
            "glLightx" => { g.Lightx(a[0], a[1], int(2)); 0 }
            "glLightxv" => { g.Lightxv(a[0], a[1], p(2) as *const i32); 0 }
            "glLightModelx" => { g.LightModelx(a[0], int(1)); 0 }
            "glLightModelxv" => { g.LightModelxv(a[0], p(1) as *const i32); 0 }
            "glMaterialx" => { g.Materialx(a[0], a[1], int(2)); 0 }
            "glMaterialxv" => { g.Materialxv(a[0], a[1], p(2) as *const i32); 0 }
            "glColor4x" => { g.Color4x(int(0), int(1), int(2), int(3)); 0 }
            "glNormal3x" => { g.Normal3x(int(0), int(1), int(2)); 0 }
            "glClearColorx" => { g.ClearColorx(int(0), int(1), int(2), int(3)); 0 }
            "glClearDepthx" => { g.ClearDepthx(int(0)); 0 }
            "glDepthRangex" => {
                if gl_state_frame().is_some() { eprintln!("glstate: DepthRangex {:#x} {:#x}", a[0], a[1]); }
                g.DepthRangex(int(0), int(1)); 0 }
            "glPolygonOffsetx" => { g.PolygonOffsetx(int(0), int(1)); 0 }
            "glAlphaFuncx" => { g.AlphaFuncx(a[0], int(1)); 0 }
            "glLineWidthx" => { g.LineWidthx(int(0)); 0 }
            "glPointSizex" => { g.PointSizex(int(0)); 0 }
            "glTexEnvx" => { g.TexEnvx(a[0], a[1], int(2)); 0 }
            "glTexEnvxv" => { g.TexEnvxv(a[0], a[1], p(2) as *const i32); 0 }
            "glTexParameterx" => {
                let v = crate::textures::filter(a[1], int(2) as f32) as i32;
                g.TexParameterx(a[0], a[1], v);
                0
            }
            "glLoadMatrixx" => { g.LoadMatrixx(p(0) as *const i32); 0 }
            "glMultMatrixx" => { g.MultMatrixx(p(0) as *const i32); 0 }
            "glRotatex" => { g.Rotatex(int(0), int(1), int(2), int(3)); 0 }
            "glScalex" => { g.Scalex(int(0), int(1), int(2)); 0 }
            "glTranslatex" => { g.Translatex(int(0), int(1), int(2)); 0 }
            "glOrthox" => { g.Orthox(int(0), int(1), int(2), int(3), int(4), int(5)); 0 }
            "glFrustumx" => { g.Frustumx(int(0), int(1), int(2), int(3), int(4), int(5)); 0 }
            // Framebuffers (OES_framebuffer_object)
            "glGenFramebuffersOES" => {
                g.GenFramebuffersOES(int(0), p(1) as *mut u32);
                if gl_state_frame().is_some() { eprintln!("glstate: GenFramebuffers -> {}", *(p(1) as *const u32)); }
                0
            }
            "glGenRenderbuffersOES" => {
                g.GenRenderbuffersOES(int(0), p(1) as *mut u32);
                0
            }
            "glDeleteFramebuffersOES" => {
                g.DeleteFramebuffersOES(int(0), p(1) as *const u32);
                0
            }
            "glDeleteRenderbuffersOES" => {
                g.DeleteRenderbuffersOES(int(0), p(1) as *const u32);
                0
            }
            "glBindFramebufferOES" => {
                if gl_state_frame().is_some() { eprintln!("glstate: BindFramebuffer {}", a[1]); }
                g.BindFramebufferOES(a[0], a[1]);
                0
            }
            "glBindRenderbufferOES" => {
                g.BindRenderbufferOES(a[0], a[1]);
                0
            }
            "glRenderbufferStorageOES" => {
                if gl_state_frame().is_some() { eprintln!("glstate: RenderbufferStorage {:#x} {}x{}", a[1], int(2), int(3)); }
                g.RenderbufferStorageOES(a[0], a[1], int(2) * render_scale(), int(3) * render_scale());
                0
            }
            "glFramebufferRenderbufferOES" => {
                g.FramebufferRenderbufferOES(a[0], a[1], a[2], a[3]);
                0
            }
            "glFramebufferTexture2DOES" => {
                g.FramebufferTexture2DOES(a[0], a[1], a[2], a[3], int(4));
                0
            }
            "glGetRenderbufferParameterivOES" => {
                g.GetRenderbufferParameterivOES(a[0], a[1], p(2) as *mut i32);
                // The game sees its own size (WIDTH / HEIGHT), not the scaled one.
                if a[1] == 0x8d42 || a[1] == 0x8d43 {
                    *(p(2) as *mut i32) /= render_scale();
                }
                0
            }
            "glCheckFramebufferStatusOES" => g.CheckFramebufferStatusOES(a[0]),
            _ => return false,
        }
    };
    if debug_errors() && name != "glGetError" {
        let e = unsafe { g.GetError() };
        if e != 0 {
            println!("glerr f{} {name}({:#x}, {:#x}, {:#x}, {:#x}) -> {e:#x} lr={:#x}", frame, a[0], a[1], a[2], a[3], c.r[14]);
            let mut pending = GL_ERR_PENDING.lock().unwrap();
            if *pending == 0 {
                *pending = e;
            }
        }
    }
    c.r[0] = r0;
    true
}

// A GL error the game raised and has not read yet, kept here when host GL work
// (present, the RED_GLERR check) had to read it; glGetError returns it first.
// RED_GLERR=1 prints each game GL call that raises a GL error (frame, name,
// first arguments, return address); the error stays pending, so the run
// behaves the same.
static GL_ERR_PENDING: std::sync::Mutex<u32> = std::sync::Mutex::new(0);

fn debug_errors() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RED_GLERR").is_some())
}

/// The colour of a draw's first vertex.
unsafe fn first_colour(g: &mut dyn GLES, idx: &[u32]) -> [f32; 4] {
    let (size, ty, stride, at) = *CP_DEBUG.lock().unwrap();
    let mut c = [1f32; 4];
    if g.IsEnabled(gles11::COLOR_ARRAY) == 0 {
        g.GetFloatv(gles11::CURRENT_COLOR, c.as_mut_ptr());
    } else if let (gles11::UNSIGNED_BYTE, 4, Some(&i), true) = (ty, size, idx.first(), at > 0xffff) {
        let p = (at + (i * if stride == 0 { 4 } else { stride }) as usize) as *const u8;
        c = std::array::from_fn(|k| *p.add(k) as f32 / 255.0);
    }
    c
}

/// The (modelview, projection) matrices now.
unsafe fn matrices(g: &mut dyn GLES) -> ([f32; 16], [f32; 16]) {
    let (mut mv, mut pr) = ([0f32; 16], [0f32; 16]);
    g.GetFloatv(gles11::MODELVIEW_MATRIX, mv.as_mut_ptr());
    g.GetFloatv(gles11::PROJECTION_MATRIX, pr.as_mut_ptr());
    (mv, pr)
}

/// hud.rs's say on a draw of vertices `idx` with the texture bound now.
unsafe fn hud_filter(g: &mut dyn GLES, mode: u32, idx: &[u32], rotation: f32) -> crate::hud::Filter {
    let mut tex = 0;
    g.GetIntegerv(gles11::TEXTURE_BINDING_2D, &mut tex);
    if let Some(m) = crate::countdown::moved(tex != 0, idx, rotation, &mut || matrices(g)) {
        return crate::hud::Filter::Moved(m);
    }
    if tex == 0 {
        return crate::hud::Filter::Draw;
    }
    if tex as u32 == crate::textures::small_font_tex() {
        // The title's two lines: the port's goes in above them.
        let colour = first_colour(g, idx);
        crate::credit::before(g, tex as u32, &crate::hud::points(idx), colour);
    }
    crate::hud::filter(tex as u32, mode, idx, rotation, &mut || matrices(g))
}

/// Runs `draw` with another projection matrix and unclipped (the game clips
/// each text and plate to its own box), and puts the game's back.
unsafe fn with_projection(g: &mut dyn GLES, m: &[f32; 16], draw: impl FnOnce(&mut dyn GLES)) {
    let mut mode = 0;
    let mut pr = [0f32; 16];
    g.GetIntegerv(gles11::MATRIX_MODE, &mut mode);
    g.GetFloatv(gles11::PROJECTION_MATRIX, pr.as_mut_ptr());
    g.MatrixMode(gles11::PROJECTION);
    g.LoadMatrixf(m.as_ptr());
    let clipped = g.IsEnabled(gles11::SCISSOR_TEST) != 0;
    if clipped {
        g.Disable(gles11::SCISSOR_TEST);
    }
    let fog = clamp_fog(g);
    draw(g);
    restore_fog(g, fog);
    if clipped {
        g.Enable(gles11::SCISSOR_TEST);
    }
    g.LoadMatrixf(pr.as_ptr());
    g.MatrixMode(mode as u32);
}

/// Draws the kept triangles of a filtered draw (client-side indices).
unsafe fn draw_triangles(g: &mut dyn GLES, t: &[u16]) {
    let fog = clamp_fog(g);
    g.DrawElements(gles11::TRIANGLES, t.len() as i32, gles11::UNSIGNED_SHORT, t.as_ptr() as *const _);
    restore_fog(g, fog);
}


// ---- RED_GLDEBUG=1: one line per distinct draw (vertex pointer, count) with
// the bounding box of the vertices its indices use, to find broken geometry.
static VP_DEBUG: std::sync::Mutex<(u32, u32, u32, u32, bool)> = std::sync::Mutex::new((0, 0, 0, 0, false));
static CP_DEBUG: std::sync::Mutex<(u32, u32, u32, usize)> = std::sync::Mutex::new((0, 0, 0, 0));
static DRAWS_SEEN: std::sync::Mutex<Vec<(u32, u32)>> = std::sync::Mutex::new(Vec::new());

fn debug_draws() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("RED_GLDEBUG").is_some())
}

#[allow(clippy::too_many_arguments)]
fn gl_state_frame() -> Option<u64> {
    static F: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("RED_GLSTATE").ok().and_then(|v| v.parse().ok()))
}

fn log_draw(base: *mut u8, count: u32, ty: u32, idx: u32, idx_in_buffer: bool, mv: &[f32; 16], pr: &[f32; 16], mode: u32) {
    let (size, vty, stride, vaddr, v_in_buffer) = *VP_DEBUG.lock().unwrap();
    {
        let mut seen = DRAWS_SEEN.lock().unwrap();
        if seen.len() > 400 || seen.contains(&(vaddr, count)) {
            return;
        }
        seen.push((vaddr, count));
    }
    if idx_in_buffer || v_in_buffer || (vty != gles11::FLOAT && vty != gles11::FIXED) {
        println!("draw: {count} indices, vertices {size}x{vty:#x} at {vaddr:#x} (buffer {v_in_buffer}, indices in buffer {idx_in_buffer})");
        return;
    }
    let step = if stride == 0 { size * 4 } else { stride };
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let (mut bad, mut maxi) = (0, 0);
    for k in 0..count {
        let i = unsafe {
            if ty == gles11::UNSIGNED_SHORT { *(base.add((idx + 2 * k) as usize) as *const u16) as u32 } else { *base.add((idx + k) as usize) as u32 }
        };
        maxi = maxi.max(i);
        for d in 0..3.min(size) {
            let at = base.wrapping_add((vaddr + i * step + 4 * d) as usize);
            let v = unsafe { if vty == gles11::FIXED { *(at as *const i32) as f32 / 65536.0 } else { *(at as *const f32) } };
            if !v.is_finite() || v.abs() > 1e6 {
                bad += 1;
            } else {
                lo[d as usize] = lo[d as usize].min(v);
                hi[d as usize] = hi[d as usize].max(v);
            }
        }
    }
    // Box centre through modelview then projection (column-major), to window -1..1.
    let cpos = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0, 1.0];
    let mul = |m: &[f32; 16], v: [f32; 4]| -> [f32; 4] { std::array::from_fn(|r| (0..4).map(|k| m[k * 4 + r] * v[k]).sum()) };
    let eye = mul(mv, cpos);
    let clip = mul(pr, eye);
    println!(
        "draw: {count} indices (max index {maxi}), vertices {size} floats stride {stride} at {vaddr:#x}: box {lo:?}..{hi:?}, {bad} bad values; eye {:?} ndc ({:.2}, {:.2}, {:.2}) mode {mode:#x}",
        &eye[..3], clip[0] / clip[3], clip[1] / clip[3], clip[2] / clip[3]
    );
    println!("      projection {pr:?}
      modelview {mv:?}");
}

#[cfg(test)]
mod tests {
    #[test]
    fn triangulate_concave() {
        // An L shape (area 3): 4 triangles covering it, in either winding.
        let l = [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (1.0, 1.0), (1.0, 2.0), (0.0, 2.0)];
        for pts in [l.to_vec(), l.iter().rev().copied().collect()] {
            let t = super::triangulate(&pts);
            assert_eq!(t.len(), 4);
            let area: f32 = t
                .iter()
                .map(|&[a, b, c]| {
                    let (a, b, c) = (pts[a], pts[b], pts[c]);
                    ((b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)).abs() / 2.0
                })
                .sum();
            assert!((area - 3.0).abs() < 1e-5);
        }
    }
}
