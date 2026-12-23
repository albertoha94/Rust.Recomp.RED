//! Words in the game's own menu font, for the port's rows among the game's
//! (the achievements page). The picture is the game's texture (textures.rs
//! `menu_font_tex`, there as long as the title is); nothing of it is kept
//! here, only where its letters are.

/// The sheet's size and a line's height (texels; a texel is a point).
pub const SHEET: (f32, f32) = (128.0, 256.0);
pub const LINE: f32 = 24.0;
const SPACE: f32 = 7.0;

/// Its lines: the letters, and where the ink of each starts and how wide it is.
const LINES: [(&str, &[(u8, u8)]); 10] = [
    ("!\"#$%'()*", &[(21, 3), (27, 6), (35, 13), (51, 11), (65, 15), (83, 3), (88, 6), (97, 5), (105, 11)]),
    ("+,-./012345", &[(0, 15), (17, 3), (22, 10), (34, 3), (41, 9), (52, 11), (66, 7), (75, 10), (88, 11), (101, 12), (116, 10)]),
    ("6789:;>?AB", &[(0, 11), (14, 9), (25, 11), (38, 11), (51, 4), (58, 3), (64, 8), (74, 11), (87, 17), (107, 13)]),
    ("CDEFGHIJ", &[(0, 14), (17, 15), (35, 13), (52, 13), (67, 16), (86, 16), (105, 5), (113, 9)]),
    ("KLMNOPQ", &[(1, 16), (20, 13), (36, 17), (56, 16), (74, 16), (93, 12), (107, 16)]),
    ("RSTUVWX", &[(1, 14), (18, 11), (32, 16), (51, 16), (69, 17), (88, 20), (110, 16)]),
    ("YZ[~]abcd", &[(0, 16), (19, 12), (34, 5), (42, 15), (60, 5), (67, 12), (81, 12), (95, 10), (107, 13)]),
    ("efghijklmn", &[(1, 10), (13, 8), (23, 13), (38, 13), (54, 5), (61, 6), (70, 12), (85, 5), (93, 19), (115, 12)]),
    ("opqrstuvw", &[(0, 12), (14, 12), (28, 12), (44, 8), (54, 10), (66, 7), (77, 12), (91, 13), (106, 19)]),
    ("xyz", &[(1, 12), (15, 14), (31, 10)]),
];

/// The two accented capitals the port writes: in the font's second sheet (as
/// big as the first), on its first line, and how high they are: under them
/// that line has the dots of the letters below.
const SECOND: [(char, u8, u8); 2] = [('Ä', 19, 17), ('É', 71, 14)];
const SECOND_HIGH: f32 = 22.0;

/// Space after a letter, as the game sets its menus (measured 2026-12-19).
fn gap(ch: char) -> f32 {
    match ch {
        'A' | 'X' | 'V' | 'W' | 'Y' | 'a' | 'b' | 'c' => 0.9,
        'T' => 1.4,
        _ => 2.0,
    }
}

fn find(ch: char) -> Option<(f32, f32, f32)> {
    LINES.iter().enumerate().find_map(|(row, (letters, at))| {
        let i = letters.chars().position(|c| c == ch)?;
        Some((at[i].0 as f32, row as f32 * LINE, at[i].1 as f32))
    })
}

/// Each letter's left edge (from 0) and its place in the sheet (x, y, w),
/// and the width of the whole.
pub fn layout(text: &str) -> (Vec<(f32, [f32; 3])>, f32) {
    let (mut x, mut end) = (0.0, 0.0);
    let mut v = Vec::new();
    for ch in text.chars() {
        match find(ch) {
            Some((sx, sy, w)) => {
                v.push((x, [sx, sy, w]));
                end = x + w;
                x = end + gap(ch);
            }
            None => x += SPACE,
        }
    }
    (v, end)
}

/// A letter's picture: in the font's second sheet or its first, x, y, w, h.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Picture {
    pub second: bool,
    pub at: [f32; 4],
}

/// As `layout`, with the accents, and with numbers set about as the game sets
/// its own (the money, the case; to a point or so, measured 2026-12-23):
/// closer after a digit, a little apart before a "1" and a "/". (The port's older lines keep
/// `layout`: they were approved with it.)
pub fn set(text: &str) -> (Vec<(f32, Picture)>, f32) {
    let (mut x, mut end) = (0.0, 0.0);
    let mut v: Vec<(f32, Picture)> = Vec::new();
    for ch in text.chars() {
        let second = SECOND.iter().find(|s| s.0 == ch).map(|s| Picture { second: true, at: [s.1 as f32, 0.0, s.2 as f32, SECOND_HIGH] });
        let Some(p) = second.or_else(|| find(ch).map(|(sx, sy, w)| Picture { second: false, at: [sx, sy, w, LINE] })) else {
            x += SPACE;
            continue;
        };
        if matches!(ch, '1' | '/') && !v.is_empty() {
            x += 1.0;
        }
        v.push((x, p));
        end = x + p.at[2];
        x = end
            + match ch {
                '0'..='9' | '/' | '$' => 1.0,
                'Ä' => gap('A'),
                _ => gap(ch),
            };
    }
    (v, end)
}

pub fn width(text: &str) -> f32 {
    layout(text).1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the game's own rows (points, 1080p screenshots of Extras).
    #[test]
    fn spaced_as_the_game_spaces() {
        for (text, want) in [
            ("About", &[206.9, 224.4, 237.1, 251.6, 265.6][..]),
            ("EXTRAS", &[192.1, 208.1, 224.7, 242.1, 258.1, 275.9]),
            ("Mercenary", &[183.2, 202.1, 214.0, 224.1, 235.0, 247.2, 261.1, 274.1, 284.2]),
        ] {
            let (v, w) = layout(text);
            let left = 240.0 - w / 2.0;
            for (l, x) in v.iter().zip(want) {
                assert!((l.0 + left - x).abs() < 1.6, "{text}: {} for {x}", l.0 + left);
            }
        }
    }

    /// The money against the game's (points, a 1080p screenshot): $3000 from
    /// 368.3 to 426.1.
    #[test]
    fn numbers_as_the_game_sets_them() {
        assert!((set("$3000").1 - 57.8).abs() < 1.5, "{}", set("$3000").1);
        // Words as before, an accented letter with its own width.
        assert_eq!(set("TESOROS").1, width("TESOROS"));
        assert_eq!(set("TRÉSORS").1, width("TRESORS") - 13.0 + 14.0);
        let (v, _) = set("É1");
        assert_eq!((v[0].1.second, v[0].1.at, v[1].1.second), (true, [71.0, 0.0, 14.0, 22.0], false));
    }

    #[test]
    fn every_title_can_be_written() {
        for a in &crate::achievements::LIST {
            assert!(a.1.chars().all(|c| c == ' ' || find(c).is_some()), "{}", a.1);
            assert!(width(a.1) < 280.0, "{}", a.1);
        }
    }
}
