//! The port's UI colours, in one place: every piece it draws (the selection
//! box, the pointer, the actions bar, prompts, the scheme notice, the
//! controls picture) takes them from here, so restyling is this table.
//! Picked from RE:D's own menus: the grey-teal of its phone / radio frames
//! (about 112, 168, 168 for the fills and 128, 200, 200 for the lines in a
//! screenshot), and very dark teals for the plates.

/// Glow, keycap rim gradient end, pointer base.
pub const ACCENT: [f32; 3] = [0.47, 0.74, 0.74];
/// Bright edges, underlines, prompt letters and symbols.
pub const ACCENT_HI: [f32; 3] = [0.70, 0.94, 0.93];
/// The selection box's corner brackets.
pub const CORNER: [f32; 3] = [0.88, 1.0, 0.98];
/// Dark lines.
pub const PLATE: [f32; 3] = [0.02, 0.05, 0.05];
/// Plates (at 50 %) and button centres.
pub const INK: [f32; 3] = [0.03, 0.07, 0.07];
/// The top of a keycap's face (a gradient down to INK).
pub const FACE: [f32; 3] = [0.07, 0.16, 0.16];
/// Label text.
pub const WHITE: [f32; 3] = [0.93, 0.95, 0.94];

/// Dark and dim shades of the accent (controls picture drawings).
pub const DIM: [f32; 3] = [0.27, 0.40, 0.40];
pub const BODY: [f32; 3] = [0.09, 0.17, 0.17];
pub const BODY_LOW: [f32; 3] = [0.05, 0.09, 0.09];
pub const WELL: [f32; 3] = [0.02, 0.05, 0.05];
pub const DEEP: [f32; 3] = [0.17, 0.30, 0.30];
pub const STICK_TOP: [f32; 3] = [0.62, 0.86, 0.86];

/// A palette colour with an opacity.
pub const fn rgba(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}
