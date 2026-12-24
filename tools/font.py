"""Bake the window's typeface into app/font.bin, which the Rust app and tools/icon.py draw from.

    pip install fonttools brotli uharfbuzz
    python tools/font.py

Only needed when web/fonts/red-hat-display.woff2 changes. The file holds every outline at two weights, and any weight
between them is a mix of the two. Everything is little-endian:

    u16 units per em, i16 ascent, i16 descent, u16 glyphs, u16 pairs
    glyph: u32 character, u16 advance (500), u16 advance (900), u32 offset of its outline, u32 contours
    pair:  u16 left, u16 right (places in the glyph list), i16 kerning (500), i16 kerning (900)
    contour: u16 points, then for each: u16 1 if on the curve, i16 x and y (500), i16 x and y (900)
"""

from io import BytesIO
from pathlib import Path
import struct

import uharfbuzz as hb
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import OverlapMode, instantiateVariableFont

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "web/fonts/red-hat-display.woff2"
WEIGHTS = (500, 900)


def instance(weight):
    font = instantiateVariableFont(TTFont(SOURCE), {"wght": weight}, overlap=OverlapMode.KEEP_AND_DONT_SET_FLAGS)
    font.flavor = None
    data = BytesIO()
    font.save(data)
    return font, hb.Font(hb.Face(data.getvalue()))


def advance(font, text):
    buffer = hb.Buffer()
    buffer.add_str(text)
    buffer.guess_segment_properties()
    hb.shape(font, buffer, {"liga": False, "calt": False, "clig": False})
    return sum(position.x_advance for position in buffer.glyph_positions)


def main():
    fonts = [instance(weight) for weight in WEIGHTS]
    light, bold = (font for font, _ in fonts)
    characters = sorted(char for char in light.getBestCmap() if char >= 32)
    glyphs, outlines = bytearray(), bytearray()
    for char in characters:
        name = light.getBestCmap()[char]
        shapes = [font["glyf"][name].getCoordinates(font["glyf"]) for font in (light, bold)]
        (points, ends, flags), (heavy, heavy_ends, _) = shapes
        assert list(ends) == list(heavy_ends), name
        glyphs += struct.pack("<IHHII", char, light["hmtx"][name][0], bold["hmtx"][name][0], len(outlines), len(ends))
        start = 0
        for end in ends:
            outlines += struct.pack("<H", end + 1 - start)
            for at in range(start, end + 1):
                outlines += struct.pack("<Hhhhh", flags[at] & 1, *map(round, points[at]), *map(round, heavy[at]))
            start = end + 1
    pairs = bytearray()
    plain = [char for char in characters if char < 127 or char == 0x2019]
    alone = [{char: advance(font, chr(char)) for char in plain} for _, font in fonts]
    for left in plain:
        for right in plain:
            kerning = [advance(font, chr(left) + chr(right)) - widths[left] - widths[right] for (_, font), widths in zip(fonts, alone)]
            if any(kerning):
                pairs += struct.pack("<HHhh", characters.index(left), characters.index(right), *kerning)
    head = struct.pack("<HhhHH", light["head"].unitsPerEm, light["hhea"].ascent, light["hhea"].descent, len(characters), len(pairs) // 8)
    target = ROOT / "app/font.bin"
    target.write_bytes(head + glyphs + pairs + outlines)
    print(f"{target}: {len(characters)} characters, {len(pairs) // 8} pairs, {target.stat().st_size:,} bytes")
    # A middle weight tells whether mixing the two is right.
    middle, _ = instance(700)
    worst = max(abs(middle["hmtx"][name][0] - (light["hmtx"][name][0] + bold["hmtx"][name][0]) / 2) for name in map(light.getBestCmap().get, characters))
    print(f"mixing is off by at most {worst} units in {light['head'].unitsPerEm} at weight 700")


if __name__ == "__main__":
    main()
