#!/usr/bin/env python3
"""Makes the overlay's Chinese glyph tables from Noto Sans CJK.

The in-game panels (F9 / F10) draw their text with hand-made ASCII glyphs
and, for Chinese, with the tables this script writes: one 18 x 18 pixel
glyph for every character the Chinese strings in
`crates/larp-gpu/src/overlay/i18n/{zh_cn,zh_tw}.rs` use, taken from the
Medium weight of Noto Sans CJK SC and TC at 18 pixels per em, which gives
strokes near the two pixels of the ASCII glyphs'. Run it again whenever a
string there uses a character the tables lack; the Rust tests say which one.

    python scripts/gen-overlay-font.py --sc NotoSansSC-Medium.otf --tc NotoSansTC-Medium.otf

The fonts are not in the repository: take them from
https://github.com/notofonts/noto-cjk (Sans/SubsetOTF/SC and .../TC), which
licenses them under the SIL Open Font License 1.1. Needs Python 3 and Pillow.
"""
import argparse
import re
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OVERLAY = ROOT / "crates" / "larp-gpu" / "src" / "overlay"
EM = 18  # a glyph's size, in pixels
SS = 4  # the picture is drawn this many times larger and averaged down
THRESHOLD = 110  # of 255: the coverage at which a pixel is ink
MARGIN = 2  # pixels drawn around the glyph box, to see that nothing is cut
# Noto CJK's descent is 120/1000 em: the baseline is that far above the
# bottom of the em box.
BASELINE = EM * (1 - 0.12)

STRING = re.compile(r'^\s*\("((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)"\),\s*$')


def strings(path):
    """The texts of a Rust string table."""
    texts = []
    for line in path.read_text(encoding="utf-8").splitlines():
        match = STRING.match(line)
        if match:
            key, text = match.groups()
            texts.append(text.replace('\\"', '"').replace("\\\\", "\\"))
    return texts


def inked(box):
    """The smallest box (left, top, right, bottom) with ink in it."""
    return box.getbbox()


def drawn(font, c, dx, dy):
    """`c` drawn `dx`, `dy` pixels off its place, averaged down to the
    glyph box and two pixels around it."""
    size = (EM + 2 * MARGIN) * SS
    big = Image.new("L", (size, size), 0)
    ImageDraw.Draw(big).text(
        ((MARGIN + dx) * SS, (MARGIN + BASELINE + dy) * SS), c, font=font, fill=255, anchor="ls"
    )
    return big.resize((EM + 2 * MARGIN, EM + 2 * MARGIN), Image.BOX)


def fits(picture):
    """Whether nothing is cut at the edge of `picture`'s glyph box."""
    outside = picture.copy()
    outside.paste(0, (MARGIN, MARGIN, MARGIN + EM, MARGIN + EM))
    return inked(outside) is None


def glyph(font, c):
    """`c` as 18 rows of 18 bits, the leftmost pixel in the top bit."""
    # A glyph narrower than its em (the degree sign, say) is centred in the
    # box; the full-width ones keep their place, which is where the marks
    # around them expect them.
    dx = 0
    if font.getlength(c) / (EM * SS) < 0.9:
        left, _, right, _ = inked(drawn(font, c, 0, 0))
        if left is not None:
            dx = ((EM + 2 * MARGIN) - (right - left)) / 2 / SS - left / SS
    # One that reaches over the edge of its box (the tail of a semicolon)
    # is moved by a pixel to fit.
    for dy in (0, -1, 1):
        picture = drawn(font, c, dx, dy)
        if fits(picture):
            break
    else:
        raise ValueError(f"{c!r} (U+{ord(c):04X}) does not fit its glyph box")
    box = picture.crop((MARGIN, MARGIN, MARGIN + EM, MARGIN + EM))
    box = box.point(lambda v: 255 if v >= THRESHOLD else 0)
    if inked(box) is None:
        raise ValueError(f"{c!r} (U+{ord(c):04X}) has no ink")
    return [sum(1 << (EM - 1 - x) for x in range(EM) if box.getpixel((x, y))) for y in range(EM)]


def table(lang, title, font_file, texts):
    """The Rust table of the glyphs `texts` need."""
    chars = sorted({c for text in texts for c in text if ord(c) > 0x7F})
    font = ImageFont.truetype(str(font_file), EM * SS)
    rows = []
    for c in chars:
        bits = ", ".join(f"0x{row:05x}" for row in glyph(font, c))
        rows.append(f"    ({c!r}, [{bits}]),")
    return (
        f"//! {title} glyphs of the overlay font, by character, in the order a\n"
        f"//! binary search finds them in: eighteen rows of eighteen pixels each,\n"
        f"//! the leftmost pixel of a row in its top bit.\n"
        f"//!\n"
        f"//! Made by `scripts/gen-overlay-font.py` from the {title} strings in\n"
        f"//! `../i18n/{lang}.rs`, with Noto Sans CJK (© Adobe; SIL Open Font\n"
        f"//! License 1.1). Run the script again when a string uses a character\n"
        f"//! this table lacks.\n"
        f"\n"
        f"#[rustfmt::skip]\n"
        f"pub(super) const GLYPHS: &[(char, [u32; 18])] = &[\n" + "\n".join(rows) + "\n];\n"
    ), len(chars)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sc", required=True, type=Path, help="NotoSansSC-Regular.otf")
    parser.add_argument("--tc", required=True, type=Path, help="NotoSansTC-Regular.otf")
    args = parser.parse_args()
    (OVERLAY / "font").mkdir(parents=True, exist_ok=True)
    for lang, title, font_file in (
        ("zh_cn", "Simplified Chinese", args.sc),
        ("zh_tw", "Traditional Chinese", args.tc),
    ):
        texts = strings(OVERLAY / "i18n" / f"{lang}.rs")
        if not texts:
            sys.exit(f"no strings found in i18n/{lang}.rs")
        try:
            text, count = table(lang, title, font_file, texts)
        except (OSError, ValueError) as error:
            sys.exit(f"{lang}: {error}")
        (OVERLAY / "font" / f"{lang}.rs").write_text(text, encoding="utf-8")
        print(f"font/{lang}.rs: {count} glyphs")


if __name__ == "__main__":
    main()
