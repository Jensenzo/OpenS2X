//! A plain pixel font of our own: capitals, digits and the common signs
//! drawn on a 5 x 7 grid, doubled. Not part of the original game: the
//! stand-in for a font a set does not have, and the font of the test set
//! of our own (`docs/extending.md`, "A set of the project's own"). Small
//! letters are drawn as capitals; a character it has no picture for is an
//! empty box.

use crate::bmfont::{Font, Glyph};
use std::collections::HashMap;

/// The pixels of one glyph cell: 5 x 7 drawn, doubled.
const SCALE: u32 = 2;
const COLUMNS: u32 = 5;
const ROWS: u32 = 7;
/// A cell on the page: the glyph and one pixel of space around it.
const CELL_W: u32 = COLUMNS * SCALE + 2;
const CELL_H: u32 = ROWS * SCALE + 2;
/// Glyphs per row of the page.
const PER_ROW: u32 = 16;

/// The page's file name in a `.fnt` file of the font.
pub const PAGE_SUFFIX: &str = "_00.tga";

/// The glyphs, row by row, `#` set.
const GLYPHS: &[(char, [&str; 7])] = &[
    (
        ' ',
        [
            ".....", ".....", ".....", ".....", ".....", ".....", ".....",
        ],
    ),
    (
        '!',
        [
            "..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#..",
        ],
    ),
    (
        '"',
        [
            ".#.#.", ".#.#.", ".....", ".....", ".....", ".....", ".....",
        ],
    ),
    (
        '#',
        [
            ".#.#.", "#####", ".#.#.", ".#.#.", ".#.#.", "#####", ".#.#.",
        ],
    ),
    (
        '%',
        [
            "##..#", "##..#", "...#.", "..#..", ".#...", "#..##", "#..##",
        ],
    ),
    (
        '&',
        [
            ".##..", "#..#.", ".##..", ".#...", "#.#.#", "#..#.", ".##.#",
        ],
    ),
    (
        '\'',
        [
            "..#..", "..#..", ".....", ".....", ".....", ".....", ".....",
        ],
    ),
    (
        '(',
        [
            "...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#.",
        ],
    ),
    (
        ')',
        [
            ".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#...",
        ],
    ),
    (
        '*',
        [
            ".....", "..#..", "#.#.#", ".###.", "#.#.#", "..#..", ".....",
        ],
    ),
    (
        '+',
        [
            ".....", "..#..", "..#..", "#####", "..#..", "..#..", ".....",
        ],
    ),
    (
        ',',
        [
            ".....", ".....", ".....", ".....", "..#..", "..#..", ".#...",
        ],
    ),
    (
        '-',
        [
            ".....", ".....", ".....", "#####", ".....", ".....", ".....",
        ],
    ),
    (
        '.',
        [
            ".....", ".....", ".....", ".....", ".....", ".##..", ".##..",
        ],
    ),
    (
        '/',
        [
            "....#", "....#", "...#.", "..#..", ".#...", "#....", "#....",
        ],
    ),
    (
        '0',
        [
            ".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###.",
        ],
    ),
    (
        '1',
        [
            "..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###.",
        ],
    ),
    (
        '2',
        [
            ".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####",
        ],
    ),
    (
        '3',
        [
            "#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###.",
        ],
    ),
    (
        '4',
        [
            "...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#.",
        ],
    ),
    (
        '5',
        [
            "#####", "#....", "####.", "....#", "....#", "#...#", ".###.",
        ],
    ),
    (
        '6',
        [
            "..##.", ".#...", "#....", "####.", "#...#", "#...#", ".###.",
        ],
    ),
    (
        '7',
        [
            "#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#...",
        ],
    ),
    (
        '8',
        [
            ".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###.",
        ],
    ),
    (
        '9',
        [
            ".###.", "#...#", "#...#", ".####", "....#", "...#.", ".##..",
        ],
    ),
    (
        ':',
        [
            ".....", ".##..", ".##..", ".....", ".##..", ".##..", ".....",
        ],
    ),
    (
        ';',
        [
            ".....", ".##..", ".##..", ".....", ".##..", "..#..", ".#...",
        ],
    ),
    (
        '<',
        [
            "...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#.",
        ],
    ),
    (
        '=',
        [
            ".....", ".....", "#####", ".....", "#####", ".....", ".....",
        ],
    ),
    (
        '>',
        [
            ".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#...",
        ],
    ),
    (
        '?',
        [
            ".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#..",
        ],
    ),
    (
        'A',
        [
            ".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#",
        ],
    ),
    (
        'B',
        [
            "####.", "#...#", "#...#", "####.", "#...#", "#...#", "####.",
        ],
    ),
    (
        'C',
        [
            ".###.", "#...#", "#....", "#....", "#....", "#...#", ".###.",
        ],
    ),
    (
        'D',
        [
            "###..", "#..#.", "#...#", "#...#", "#...#", "#..#.", "###..",
        ],
    ),
    (
        'E',
        [
            "#####", "#....", "#....", "####.", "#....", "#....", "#####",
        ],
    ),
    (
        'F',
        [
            "#####", "#....", "#....", "####.", "#....", "#....", "#....",
        ],
    ),
    (
        'G',
        [
            ".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".####",
        ],
    ),
    (
        'H',
        [
            "#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#",
        ],
    ),
    (
        'I',
        [
            ".###.", "..#..", "..#..", "..#..", "..#..", "..#..", ".###.",
        ],
    ),
    (
        'J',
        [
            "..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##..",
        ],
    ),
    (
        'K',
        [
            "#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#",
        ],
    ),
    (
        'L',
        [
            "#....", "#....", "#....", "#....", "#....", "#....", "#####",
        ],
    ),
    (
        'M',
        [
            "#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#",
        ],
    ),
    (
        'N',
        [
            "#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#",
        ],
    ),
    (
        'O',
        [
            ".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###.",
        ],
    ),
    (
        'P',
        [
            "####.", "#...#", "#...#", "####.", "#....", "#....", "#....",
        ],
    ),
    (
        'Q',
        [
            ".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#",
        ],
    ),
    (
        'R',
        [
            "####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#",
        ],
    ),
    (
        'S',
        [
            ".####", "#....", "#....", ".###.", "....#", "....#", "####.",
        ],
    ),
    (
        'T',
        [
            "#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#..",
        ],
    ),
    (
        'U',
        [
            "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###.",
        ],
    ),
    (
        'V',
        [
            "#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#..",
        ],
    ),
    (
        'W',
        [
            "#...#", "#...#", "#...#", "#.#.#", "#.#.#", "#.#.#", ".#.#.",
        ],
    ),
    (
        'X',
        [
            "#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#",
        ],
    ),
    (
        'Y',
        [
            "#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#..",
        ],
    ),
    (
        'Z',
        [
            "#####", "....#", "...#.", "..#..", ".#...", "#....", "#####",
        ],
    ),
    (
        '[',
        [
            ".###.", ".#...", ".#...", ".#...", ".#...", ".#...", ".###.",
        ],
    ),
    (
        '\\',
        [
            "#....", "#....", ".#...", "..#..", "...#.", "....#", "....#",
        ],
    ),
    (
        ']',
        [
            ".###.", "...#.", "...#.", "...#.", "...#.", "...#.", ".###.",
        ],
    ),
    (
        '_',
        [
            ".....", ".....", ".....", ".....", ".....", ".....", "#####",
        ],
    ),
];

/// The box drawn for a character the font has no picture for.
const BOX: [&str; 7] = [
    "#####", "#...#", "#...#", "#...#", "#...#", "#...#", "#####",
];

/// The font: its metrics and its page (RGBA, white glyphs on clear).
pub struct PixelFont {
    pub font: Font,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The rows of `c`'s picture: small letters as capitals, a character
/// without a picture the box.
fn rows_of(c: char) -> [&'static str; 7] {
    let c = c.to_ascii_uppercase();
    GLYPHS
        .iter()
        .find(|(g, _)| *g == c)
        .map_or(BOX, |(_, rows)| *rows)
}

/// The font: one glyph for each byte 32 to 126 (the small letters drawn as
/// capitals), the box for 127 to 255. Every byte is its own character
/// (FMT-3.8a: the texts' bytes key the glyphs).
pub fn font() -> PixelFont {
    let codes: Vec<u32> = (32..=255).collect();
    let rows = (codes.len() as u32).div_ceil(PER_ROW);
    let (width, height) = (
        (PER_ROW * CELL_W).next_power_of_two(),
        (rows * CELL_H).next_power_of_two(),
    );
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    let mut glyphs = HashMap::new();
    for (i, &code) in codes.iter().enumerate() {
        let (cx, cy) = ((i as u32 % PER_ROW) * CELL_W, (i as u32 / PER_ROW) * CELL_H);
        let c = char::from_u32(code).unwrap_or(' ');
        let picture = if code < 127 { rows_of(c) } else { BOX };
        for (y, row) in picture.iter().enumerate() {
            for (x, bit) in row.bytes().enumerate() {
                if bit != b'#' {
                    continue;
                }
                for (dx, dy) in (0..SCALE).flat_map(|dx| (0..SCALE).map(move |dy| (dx, dy))) {
                    let px = cx + 1 + x as u32 * SCALE + dx;
                    let py = cy + 1 + y as u32 * SCALE + dy;
                    let at = ((py * width + px) * 4) as usize;
                    rgba[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        glyphs.insert(
            code,
            Glyph {
                x: cx,
                y: cy,
                width: CELL_W,
                height: CELL_H,
                x_offset: -1,
                y_offset: 1,
                x_advance: (COLUMNS * SCALE + SCALE) as i32,
                page: 0,
            },
        );
    }
    let line = (ROWS * SCALE + 4 * SCALE) as i32;
    PixelFont {
        font: Font {
            size: line,
            line_height: line,
            base: (ROWS * SCALE + SCALE) as i32,
            pages: Vec::new(),
            glyphs,
            kernings: HashMap::new(),
        },
        width,
        height,
        rgba,
    }
}

/// The font as an AngelCode BMFont text file whose page is `page`.
pub fn fnt_text(font: &PixelFont, face: &str, page: &str) -> String {
    let f = &font.font;
    let mut out = format!(
        "info face=\"{face}\" size={} bold=0 italic=0 charset=\"\" unicode=0 stretchH=100 smooth=0 aa=1 padding=0,0,0,0 spacing=0,0\n\
         common lineHeight={} base={} scaleW={} scaleH={} pages=1 packed=0\n\
         page id=0 file=\"{page}\"\n\
         chars count={}\n",
        f.size,
        f.line_height,
        f.base,
        font.width,
        font.height,
        f.glyphs.len()
    );
    let mut codes: Vec<&u32> = f.glyphs.keys().collect();
    codes.sort();
    for code in codes {
        let g = &f.glyphs[code];
        out.push_str(&format!(
            "char id={code} x={} y={} width={} height={} xoffset={} yoffset={} xadvance={} page=0 chnl=0\n",
            g.x, g.y, g.width, g.height, g.x_offset, g.y_offset, g.x_advance
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: none (our own stand-in font, docs/extending.md "A set of the project's own"; the file format is FMT-3.8b's BMFont text)
    #[test]
    fn the_font_reads_back_from_its_own_file() {
        let font = font();
        assert!(GLYPHS
            .iter()
            .all(|(_, rows)| rows.iter().all(|r| r.len() == 5)));
        let parsed = Font::parse(&fnt_text(&font, "own", "own_00.tga"));
        assert_eq!(parsed.glyphs, font.font.glyphs);
        assert_eq!(parsed.line_height, font.font.line_height);
        assert_eq!(parsed.pages, ["own_00.tga"]);
        // 'a' is drawn as 'A'; both have a glyph, 'A' has set pixels.
        let a = parsed.glyphs[&u32::from(b'A')];
        let set = (a.y..a.y + a.height)
            .flat_map(|y| (a.x..a.x + a.width).map(move |x| (x, y)))
            .filter(|(x, y)| font.rgba[((y * font.width + x) * 4 + 3) as usize] == 255)
            .count();
        assert!(set > 0);
        assert!(parsed.glyphs.contains_key(&u32::from(b'a')));
        assert!(parsed.glyphs.contains_key(&255));
    }
}
