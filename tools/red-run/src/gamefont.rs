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

/// The accented letters of the game's languages: most in the font's second
/// sheet (as big as the first), the last ones under the first's `LINES`;
/// their line (`LINE` high), and each with where its ink starts, how wide it
/// is and the plain letter it is spaced as.
#[rustfmt::skip]
const ACCENTS: [(u8, &[(char, u8, u8, char)]); 5] = [
    (0, &[('Â', 0, 17, 'A'), ('Ä', 19, 17, 'A'), ('Ç', 38, 14, 'C'), ('È', 54, 14, 'E'), ('É', 71, 14, 'E'), ('Ê', 88, 14, 'E'), ('Ì', 105, 7, 'I'), ('Í', 114, 7, 'I')]),
    (1, &[('Î', 0, 7, 'I'), ('Ñ', 9, 17, 'N'), ('Ó', 28, 16, 'O'), ('Ö', 46, 16, 'O'), ('Ù', 64, 17, 'U'), ('Ú', 83, 17, 'U'), ('Ü', 102, 17, 'U')]),
    (2, &[('ß', 0, 14, 's'), ('à', 17, 12, 'a'), ('á', 31, 12, 'a'), ('â', 45, 12, 'a'), ('ä', 59, 12, 'a'), ('ç', 73, 10, 'c'), ('è', 85, 11, 'e'), ('é', 98, 11, 'e'), ('ê', 111, 11, 'e')]),
    (3, &[('ì', 0, 6, 'i'), ('í', 8, 6, 'i'), ('î', 16, 7, 'i'), ('ï', 25, 6, 'i'), ('ñ', 33, 13, 'n'), ('ò', 48, 12, 'o'), ('ó', 62, 12, 'o'), ('ô', 76, 12, 'o'), ('ö', 90, 12, 'o'), ('ù', 105, 12, 'u')]),
    (4, &[('ú', 1, 12, 'u'), ('û', 16, 12, 'u'), ('ü', 31, 12, 'u'), ('œ', 45, 16, 'e')]),
];
const FIRST_TOO: [(char, u8, u8, char); 4] = [('¡', 43, 2, '!'), ('¿', 81, 8, '?'), ('À', 91, 17, 'A'), ('Á', 110, 17, 'A')];
const FIRST_TOO_LINE: u8 = 9;
/// How high they are: under them a line has the dots of the letters below.
const ACCENT_HIGH: f32 = 22.0;

/// An accented letter's picture and its plain letter.
fn accented(ch: char) -> Option<(Picture, char)> {
    let all = ACCENTS.iter().map(|l| (true, l.0, l.1)).chain([(false, FIRST_TOO_LINE, &FIRST_TOO[..])]);
    all.into_iter().find_map(|(second, line, letters)| {
        let &(_, x, w, plain) = letters.iter().find(|l| l.0 == ch)?;
        // (These reach to the line's end.)
        let high = if matches!(ch, 'ç' | 'Ç' | '¡' | '¿') { LINE } else { ACCENT_HIGH };
        Some((Picture { second, at: [x as f32, line as f32 * LINE, w as f32, high] }, plain))
    })
}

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
        let plain = || find(ch).map(|(sx, sy, w)| (Picture { second: false, at: [sx, sy, w, LINE] }, ch));
        let Some((p, plain)) = accented(ch).or_else(plain) else {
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
                _ => gap(plain),
            };
    }
    (v, end)
}

/// `text` needs `set`: it has a letter only that one can write.
fn has_accents(text: &str) -> bool {
    text.chars().any(|c| accented(c).is_some())
}

pub fn width(text: &str) -> f32 {
    if has_accents(text) { set(text).1 } else { layout(text).1 }
}

/// A line of it, its left edge and middle at `at`, `k` times the font's size.
pub fn line(at: (f32, f32), text: &str, k: f32, c: [f32; 4]) -> crate::gfx::Ui {
    use crate::gfx::Ui;
    if k != 1.0 || has_accents(text) { Ui::GameSet(at, text.into(), k, c) } else { Ui::Game(at, text.into(), c) }
}

/// The size for a line with this much room: the font's own, or a little
/// smaller.
pub fn fit(text: &str, room: f32) -> f32 {
    if width(text) <= room { 1.0 } else { SMALLER }
}
pub const SMALLER: f32 = 0.87;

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

    /// Every letter the port's own words need in the game's languages.
    #[test]
    fn accents_have_a_picture() {
        for c in "ÄÉÈÇÑÓÖÜÌÍßàáäçèéêìíñòóöùúûüœ¿¡ÀÁ".chars() {
            assert!(accented(c).is_some(), "{c}");
        }
        // Spaced as the plain letter, with its own width.
        assert_eq!(width("Velocità mouse"), width("Velocita mouse"));
        assert!((width("Schärfe") - width("Scharfe")).abs() < 0.01);
        assert_eq!(fit("Full screen", 500.0), 1.0);
    }

    #[test]
    fn every_title_can_be_written() {
        for a in &crate::achievements::LIST {
            assert!(a.1.chars().all(|c| c == ' ' || find(c).is_some()), "{}", a.1);
            assert!(width(a.1) < 280.0, "{}", a.1);
        }
    }
}
