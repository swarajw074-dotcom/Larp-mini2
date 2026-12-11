//! The overlay's font: our own glyphs for the printable ASCII characters,
//! five pixels wide and nine high (seven above the baseline, two below
//! it), drawn here by hand. `#` is a pixel set; rows top to bottom, split
//! by `/`. [`glyph`] smooths them to ten by eighteen (Scale2x), which
//! rounds the diagonals.
//!
//! Chinese is drawn from the glyphs in `zh_cn` and `zh_tw`, eighteen
//! pixels square, which [`glyph`] gives as they are and which take two
//! columns each. They stand in the same eighteen rows as the ASCII
//! glyphs, their em box reaching a little below the ASCII baseline as in
//! the fonts the two are usually set in. Those tables are made from Noto
//! Sans CJK by `scripts/gen-overlay-font.py`, which is to be run again
//! whenever a translation in [`super::i18n`] uses a character they lack.

mod zh_cn;
mod zh_tw;

use super::i18n::Lang;

/// Glyphs from 0x20 (space) to 0x7E (tilde).
const GLYPHS: [&str; 95] = [
    "...../...../...../...../...../...../...../...../.....", // space
    "..#../..#../..#../..#../..#../...../..#../...../.....", // !
    ".#.#./.#.#./...../...../...../...../...../...../.....", // "
    ".#.#./.#.#./#####/.#.#./#####/.#.#./.#.#./...../.....", // #
    "..#../.####/#.#../.###./..#.#/####./..#../...../.....", // $
    "##.../##..#/...#./..#../.#.../#..##/...##/...../.....", // %
    ".##../#..#./#.#../.#.../#.#.#/#..#./.##.#/...../.....", // &
    "..#../..#../...../...../...../...../...../...../.....", // '
    "...#./..#../.#.../.#.../.#.../..#../...#./...../.....", // (
    ".#.../..#../...#./...#./...#./..#../.#.../...../.....", // )
    "...../..#../#.#.#/.###./#.#.#/..#../...../...../.....", // *
    "...../..#../..#../#####/..#../..#../...../...../.....", // +
    "...../...../...../...../...../..#../..#../.#.../.....", // ,
    "...../...../...../#####/...../...../...../...../.....", // -
    "...../...../...../...../...../...../..#../...../.....", // .
    "...../....#/...#./..#../.#.../#..../...../...../.....", // /
    ".###./#...#/#..##/#.#.#/##..#/#...#/.###./...../.....", // 0
    "..#../.##../..#../..#../..#../..#../.###./...../.....", // 1
    ".###./#...#/....#/...#./..#../.#.../#####/...../.....", // 2
    "#####/...#./..#../...#./....#/#...#/.###./...../.....", // 3
    "...#./..##./.#.#./#..#./#####/...#./...#./...../.....", // 4
    "#####/#..../####./....#/....#/#...#/.###./...../.....", // 5
    "..##./.#.../#..../####./#...#/#...#/.###./...../.....", // 6
    "#####/....#/...#./..#../.#.../.#.../.#.../...../.....", // 7
    ".###./#...#/#...#/.###./#...#/#...#/.###./...../.....", // 8
    ".###./#...#/#...#/.####/....#/...#./.##../...../.....", // 9
    "...../...../..#../...../...../..#../...../...../.....", // :
    "...../...../..#../...../...../..#../.#.../...../.....", // ;
    "...#./..#../.#.../#..../.#.../..#../...#./...../.....", // <
    "...../...../#####/...../#####/...../...../...../.....", // =
    ".#.../..#../...#./....#/...#./..#../.#.../...../.....", // >
    ".###./#...#/....#/...#./..#../...../..#../...../.....", // ?
    ".###./#...#/....#/.##.#/#.#.#/#.#.#/.###./...../.....", // @
    ".###./#...#/#...#/#####/#...#/#...#/#...#/...../.....", // A
    "####./#...#/#...#/####./#...#/#...#/####./...../.....", // B
    ".###./#...#/#..../#..../#..../#...#/.###./...../.....", // C
    "###../#..#./#...#/#...#/#...#/#..#./###../...../.....", // D
    "#####/#..../#..../####./#..../#..../#####/...../.....", // E
    "#####/#..../#..../####./#..../#..../#..../...../.....", // F
    ".###./#...#/#..../#.###/#...#/#...#/.####/...../.....", // G
    "#...#/#...#/#...#/#####/#...#/#...#/#...#/...../.....", // H
    ".###./..#../..#../..#../..#../..#../.###./...../.....", // I
    "..###/...#./...#./...#./...#./#..#./.##../...../.....", // J
    "#...#/#..#./#.#../##.../#.#../#..#./#...#/...../.....", // K
    "#..../#..../#..../#..../#..../#..../#####/...../.....", // L
    "#...#/##.##/#.#.#/#.#.#/#...#/#...#/#...#/...../.....", // M
    "#...#/#...#/##..#/#.#.#/#..##/#...#/#...#/...../.....", // N
    ".###./#...#/#...#/#...#/#...#/#...#/.###./...../.....", // O
    "####./#...#/#...#/####./#..../#..../#..../...../.....", // P
    ".###./#...#/#...#/#...#/#.#.#/#..#./.##.#/...../.....", // Q
    "####./#...#/#...#/####./#.#../#..#./#...#/...../.....", // R
    ".####/#..../#..../.###./....#/....#/####./...../.....", // S
    "#####/..#../..#../..#../..#../..#../..#../...../.....", // T
    "#...#/#...#/#...#/#...#/#...#/#...#/.###./...../.....", // U
    "#...#/#...#/#...#/#...#/#...#/.#.#./..#../...../.....", // V
    "#...#/#...#/#...#/#.#.#/#.#.#/#.#.#/.#.#./...../.....", // W
    "#...#/#...#/.#.#./..#../.#.#./#...#/#...#/...../.....", // X
    "#...#/#...#/#...#/.#.#./..#../..#../..#../...../.....", // Y
    "#####/....#/...#./..#../.#.../#..../#####/...../.....", // Z
    ".###./.#.../.#.../.#.../.#.../.#.../.###./...../.....", // [
    "...../#..../.#.../..#../...#./....#/...../...../.....", // backslash
    ".###./...#./...#./...#./...#./...#./.###./...../.....", // ]
    "..#../.#.#./#...#/...../...../...../...../...../.....", // ^
    "...../...../...../...../...../...../#####/...../.....", // _
    ".#.../..#../...../...../...../...../...../...../.....", // `
    "...../...../.###./....#/.####/#...#/.####/...../.....", // a
    "#..../#..../#.##./##..#/#...#/#...#/####./...../.....", // b
    "...../...../.###./#..../#..../#...#/.###./...../.....", // c
    "....#/....#/.##.#/#..##/#...#/#...#/.####/...../.....", // d
    "...../...../.###./#...#/#####/#..../.###./...../.....", // e
    "..##./.#..#/.#.../###../.#.../.#.../.#.../...../.....", // f
    "...../...../.####/#...#/#...#/#...#/.####/....#/.###.", // g
    "#..../#..../#.##./##..#/#...#/#...#/#...#/...../.....", // h
    "..#../...../.##../..#../..#../..#../.###./...../.....", // i
    "...#./...../..##./...#./...#./...#./...#./#..#./.##..", // j
    "#..../#..../#..#./#.#../##.../#.#../#..#./...../.....", // k
    ".##../..#../..#../..#../..#../..#../.###./...../.....", // l
    "...../...../##.#./#.#.#/#.#.#/#.#.#/#.#.#/...../.....", // m
    "...../...../#.##./##..#/#...#/#...#/#...#/...../.....", // n
    "...../...../.###./#...#/#...#/#...#/.###./...../.....", // o
    "...../...../####./#...#/#...#/#...#/####./#..../#....", // p
    "...../...../.####/#...#/#...#/#...#/.####/....#/....#", // q
    "...../...../#.##./##..#/#..../#..../#..../...../.....", // r
    "...../...../.###./#..../.###./....#/####./...../.....", // s
    ".#.../.#.../###../.#.../.#.../.#..#/..##./...../.....", // t
    "...../...../#...#/#...#/#...#/#..##/.##.#/...../.....", // u
    "...../...../#...#/#...#/#...#/.#.#./..#../...../.....", // v
    "...../...../#...#/#...#/#.#.#/#.#.#/.#.#./...../.....", // w
    "...../...../#...#/.#.#./..#../.#.#./#...#/...../.....", // x
    "...../...../#...#/#...#/#...#/#...#/.####/....#/.###.", // y
    "...../...../#####/...#./..#../.#.../#####/...../.....", // z
    "...#./..#../..#../.#.../..#../..#../...#./...../.....", // {
    "..#../..#../..#../..#../..#../..#../..#../...../.....", // |
    ".#.../..#../..#../...#./..#../..#../.#.../...../.....", // }
    "...../...../.#.../#.#.#/...#./...../...../...../.....", // ~
];

/// A glyph's size before smoothing.
pub(crate) const WIDTH: usize = 5;
pub(crate) const HEIGHT: usize = 9;
/// A Chinese glyph's size, in pixels: it stands in the middle of two
/// columns (24 pixels) of the 18 the ASCII glyphs are smoothed to.
const WIDE: usize = 18;

/// A glyph: `2 * HEIGHT` rows of `width` pixels, the leftmost pixel of a
/// row in its top bit.
pub(crate) struct Glyph {
    pub(crate) width: usize,
    pub(crate) rows: [u32; 2 * HEIGHT],
}

/// The columns `c` takes on the grid in `lang`: two for a Chinese glyph,
/// one for anything else.
pub(crate) fn cells(c: char, lang: Lang) -> usize {
    1 + usize::from(wide(c, lang).is_some())
}

/// Whether the font draws `c` in `lang` as a Chinese glyph.
#[cfg(test)]
pub(crate) fn has(c: char, lang: Lang) -> bool {
    wide(c, lang).is_some()
}

/// The glyph of `c` in `lang`: the Chinese one if the font has it, else
/// the ASCII one smoothed, a box for what the font does not have, and
/// nothing for a space.
pub(crate) fn glyph(c: char, lang: Lang) -> Option<Glyph> {
    if let Some(rows) = wide(c, lang) {
        return Some(Glyph { width: WIDE, rows });
    }
    (c != ' ').then(|| Glyph {
        width: 2 * WIDTH,
        rows: narrow(c),
    })
}

/// The Chinese glyph of `c` in `lang`, if it has one.
fn wide(c: char, lang: Lang) -> Option<[u32; 2 * HEIGHT]> {
    let glyphs = match lang {
        Lang::En => return None,
        Lang::ZhCn => zh_cn::GLYPHS,
        Lang::ZhTw => zh_tw::GLYPHS,
    };
    glyphs
        .binary_search_by_key(&c, |&(c, _)| c)
        .ok()
        .map(|at| glyphs[at].1)
}

/// The glyph of `c` as rows of bits (bit 4 the left column), a box for
/// what the font does not have.
fn rows(c: char) -> [u8; HEIGHT] {
    let code = c as u32;
    if !(0x20..0x7F).contains(&code) {
        return [0x1F, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1F, 0, 0];
    }
    let mut out = [0u8; HEIGHT];
    for (row, text) in GLYPHS[(code - 0x20) as usize]
        .split('/')
        .enumerate()
        .take(HEIGHT)
    {
        out[row] = text
            .bytes()
            .fold(0, |bits, b| (bits << 1) | u8::from(b == b'#'));
    }
    out
}

/// The glyph of `c` smoothed to twice its size (Scale2x, which rounds the
/// diagonals): `2 * HEIGHT` rows of `2 * WIDTH` pixels.
fn narrow(c: char) -> [u32; 2 * HEIGHT] {
    let rows = rows(c);
    let at = |x: isize, y: isize| {
        (0..WIDTH as isize).contains(&x)
            && (0..HEIGHT as isize).contains(&y)
            && rows[y as usize] >> (WIDTH as isize - 1 - x) & 1 != 0
    };
    let mut out = [0u32; 2 * HEIGHT];
    for y in 0..HEIGHT as isize {
        for x in 0..WIDTH as isize {
            // Each pixel becomes four, a corner taking the colour of the
            // two neighbours beside it when those agree and the two
            // across disagree.
            let p = at(x, y);
            let (up, left, right, down) = (at(x, y - 1), at(x - 1, y), at(x + 1, y), at(x, y + 1));
            let e0 = if left == up && left != down && up != right {
                up
            } else {
                p
            };
            let e1 = if up == right && up != left && right != down {
                right
            } else {
                p
            };
            let e2 = if down == left && down != right && left != up {
                left
            } else {
                p
            };
            let e3 = if right == down && right != up && down != left {
                down
            } else {
                p
            };
            let (ox, oy) = (2 * x as usize, 2 * y as usize);
            out[oy] |= u32::from(e0) << (2 * WIDTH - 1 - ox);
            out[oy] |= u32::from(e1) << (2 * WIDTH - 2 - ox);
            out[oy + 1] |= u32::from(e2) << (2 * WIDTH - 1 - ox);
            out[oy + 1] |= u32::from(e3) << (2 * WIDTH - 2 - ox);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A glyph's pixels, for the tests to look at.
    fn pixels(c: char, lang: Lang) -> Vec<Vec<bool>> {
        let glyph = glyph(c, lang).expect("a glyph");
        (0..glyph.rows.len()).map(|y| pixels_of(glyph.rows[y], glyph.width)).collect()
    }

    /// The pixels of a row of `width` bits.
    fn pixels_of(row: u32, width: usize) -> Vec<bool> {
        (0..width).map(|x| row >> (width - 1 - x) & 1 != 0).collect()
    }

    #[test]
    fn a_glyph_is_smoothed_to_twice_its_size() {
        // An `A`: the apex's two corners are rounded, its legs are straight.
        let a = pixels('A', Lang::En);
        assert_eq!((a.len(), a[0].len()), (18, 10));
        // The rows are compared as their bits: the leftmost pixel is the top bit.
        assert_eq!(a[0], pixels_of(0b0011_1111_00, 2 * WIDTH));
        assert_eq!(a[1], pixels_of(0b0111_1111_10, 2 * WIDTH));
        assert_eq!(a[4], pixels_of(0b1100_0000_11, 2 * WIDTH));
        assert!(a[9..14].iter().all(|row| *row == pixels_of(0b1100_0000_11, 2 * WIDTH)));
    }

    #[test]
    fn what_the_font_lacks_is_a_box_and_a_space_is_nothing() {
        assert!(glyph(' ', Lang::En).is_none());
        let unknown = glyph('é', Lang::En).expect("a box");
        assert_eq!(unknown.width, 2 * WIDTH);
        assert_eq!(unknown.rows[0], 0b0111_1111_10);
        assert_eq!(unknown.rows[1], 0b1111_1111_11);
        assert_eq!(unknown.rows[13], 0b0111_1111_10);
        assert_eq!(unknown.rows[14], 0);
    }

    /// The Chinese tables are sorted, as a binary search finds them by,
    /// and every glyph is inked inside its square (the script that makes
    /// them checks that none is cut at an edge).
    #[test]
    fn the_chinese_tables_are_sorted_and_inked() {
        for glyphs in [zh_cn::GLYPHS, zh_tw::GLYPHS] {
            assert!(glyphs.windows(2).all(|w| w[0].0 < w[1].0), "not sorted");
            for &(c, rows) in glyphs {
                assert!(!c.is_ascii(), "{c:?}");
                assert!(rows.iter().any(|row| *row != 0), "{c:?} is blank");
                assert!(
                    rows.iter().all(|row| row >> WIDE == 0),
                    "{c:?} is wider than {WIDE}"
                );
            }
        }
    }

    #[test]
    fn a_chinese_glyph_takes_two_columns() {
        assert_eq!(cells('a', Lang::ZhCn), 1);
        assert_eq!(cells(' ', Lang::ZhCn), 1);
        assert_eq!(cells('é', Lang::ZhCn), 1);
        let c = zh_cn::GLYPHS[0].0;
        assert_eq!(cells(c, Lang::ZhCn), 2);
        assert_eq!(cells(c, Lang::ZhTw), 2);
        assert_eq!(cells(c, Lang::En), 1);
        assert_eq!(glyph(c, Lang::En).map(|g| g.width), Some(2 * WIDTH));
        assert_eq!(glyph(c, Lang::ZhCn).map(|g| g.width), Some(WIDE));
    }
}
