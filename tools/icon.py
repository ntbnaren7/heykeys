"""Build the HeyKeys app icon for Windows and macOS: a keycap that says "hey".

It is the logo from app/src/ui/draw.rs in the default switch's colour, with the letters from app/font.bin.
"""

import argparse
from math import ceil, floor, hypot
from pathlib import Path
import struct
import zlib

FONT = Path(__file__).resolve().parent.parent / "app/font.bin"
WORD = "hey"
TIGHTER = 0.035  # Of the letters' size, taken from every gap between them.
FACE, SIDE, FOOT, INK = (1, 0.71, 0.18), (0.82, 0.5, 0), (0.62, 0.34, 0), (0.13, 0.1, 0.07)


def word():
    """The letters as lines in font units, starting at 0 on the baseline with y down, and their total width in ems."""
    data = FONT.read_bytes()
    em, _, _, count, pairs = struct.unpack_from("<HhhHH", data)
    glyphs = [struct.unpack_from("<IHHII", data, 10 + 16 * at) for at in range(count)]
    places = {chr(glyph[0]): at for at, glyph in enumerate(glyphs)}
    kerning = {}
    for at in range(pairs):
        left, right, _, bold = struct.unpack_from("<HHhh", data, 10 + 16 * count + 8 * at)
        kerning[left, right] = bold
    outlines = 10 + 16 * count + 8 * pairs
    lines, pen = [], 0
    for index, letter in enumerate(WORD):
        _, _, advance, offset, contours = glyphs[places[letter]]
        if index:
            pen += kerning.get((places[WORD[index - 1]], places[letter]), 0) / em - TIGHTER
        at = outlines + offset
        for _ in range(contours):
            points = struct.unpack_from("<H", data, at)[0]
            outline = [struct.unpack_from("<Hhhhh", data, at + 2 + 10 * point) for point in range(points)]
            at += 2 + 10 * points
            lines += flatten([(on, pen + x / em, -y / em) for on, _, _, x, y in outline])
        pen += advance / em
    return lines, pen


def flatten(points):
    """Turns a TrueType outline, where two curve points in a row imply a point between them, into lines."""
    full = []
    for (on, x, y), (after, next_x, next_y) in zip(points, points[1:] + points[:1]):
        full.append((on, x, y))
        if not on and not after:
            full.append((1, (x + next_x) / 2, (y + next_y) / 2))
    start = next(at for at, point in enumerate(full) if point[0])
    full = full[start:] + full[:start + 1]
    lines, at = [], 0
    while at < len(full) - 1:
        _, x0, y0 = full[at]
        on, x1, y1 = full[at + 1]
        if on:
            lines.append((x0, y0, x1, y1))
            at += 1
            continue
        _, x2, y2 = full[at + 2]
        before = (x0, y0)
        for step in range(1, 9):
            t = step / 8
            here = tuple((1 - t) ** 2 * a + 2 * t * (1 - t) * b + t * t * c for a, b, c in ((x0, x1, x2), (y0, y1, y2)))
            lines.append((*before, *here))
            before = here
        at += 2
    return lines


def letters(size, left, width, middle):
    """How much of each pixel the word covers when it spans `width` from `left`, centred on `middle`."""
    lines, total = word()
    scale = width / total
    base = middle + scale * 0.285  # The word has a tall h and a tail, so its middle is not the middle of a line.
    lines = [(left + x0 * scale, base + y0 * scale, left + x1 * scale, base + y1 * scale) for x0, y0, x1, y1 in lines]
    rows = []
    for y in range(size):
        row = [0.0] * size
        for step in range(8):
            level = y + (step + 0.5) / 8
            crossings = sorted((x0 + (level - y0) * (x1 - x0) / (y1 - y0), 1 if y1 > y0 else -1)
                               for x0, y0, x1, y1 in lines if min(y0, y1) <= level < max(y0, y1))
            winding = 0
            for (start, turn), (end, _) in zip(crossings, crossings[1:]):
                winding += turn
                if winding:
                    for x in range(max(floor(start), 0), min(ceil(end), size)):
                        row[x] += max(min(end, x + 1) - max(start, x), 0) / 8
        rows.append(row)
    return rows


def box(left, top, right, bottom, radius):
    """How far a point is outside a rounded box. Inside, it is negative."""
    middle_x, middle_y = (left + right) / 2, (top + bottom) / 2
    half_x, half_y = (right - left) / 2 - radius, (bottom - top) / 2 - radius

    def away(x, y):
        dx, dy = abs(x - middle_x) - half_x, abs(y - middle_y) - half_y
        return hypot(max(dx, 0), max(dy, 0)) + min(max(dx, dy), 0) - radius
    return away


def png(size):
    unit = size / 32
    body = box(0, 0, size, size, 9 * unit)
    left, top, right, bottom = 3.5 * unit, 1.5 * unit, 28.5 * unit, 25 * unit
    rim = max(round(unit * 0.7), 1)
    face, lit = box(left, top, right, bottom, 7 * unit), box(left, top + rim, right, bottom + rim, 7 * unit)
    text = letters(size, left + 2.5 * unit, right - left - 5 * unit, (top + bottom) / 2)

    def cover(away):
        return min(max(0.5 - away, 0), 1)

    def mix(under, over, amount):
        return tuple(a + (b - a) * amount for a, b in zip(under, over))

    pixels = bytearray()
    for y in range(size):
        pixels.append(0)
        for x in range(size):
            at = (x + 0.5, y + 0.5)
            alpha = cover(body(*at))
            if not alpha:
                pixels.extend(bytes(4))
                continue
            color = mix(SIDE, FOOT, max(at[1] / size * 2 - 1, 0))
            color = mix(color, (0, 0, 0), 0.12 * max(1 - min(at[0], size - at[0]) / (6 * unit), 0))
            top_cover = cover(face(*at))
            if top_cover:
                shine = 0.05 + 0.19 * max(1 - abs((at[0] - left) / (right - left) * 2 - 1), 0)
                top_color = mix(FACE, (1, 1, 1), shine)
                if at[1] < top + 8 * unit:
                    top_color = mix(top_color, (1, 1, 1), 0.6 * (1 - cover(lit(*at))))
                color = mix(color, mix(top_color, INK, min(text[y][x], 1)), top_cover)
            pixels.extend(round(channel * 255) for channel in (*color, alpha))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(pixels, 9)) + chunk(b"IEND", b""))


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))


def ico():
    sizes = (16, 20, 24, 32, 48, 256)
    directory = bytearray(struct.pack("<HHH", 0, 1, len(sizes)))
    images = bytearray()
    for size in sizes:
        image = png(size)
        directory.extend(struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32,
                                     len(image), 6 + 16 * len(sizes) + len(images)))
        images.extend(image)
    return directory + images


def icns():
    entries = bytearray()
    for size, name in ((32, b"icp5"), (128, b"ic07"), (256, b"ic08"), (512, b"ic09")):
        image = png(size)
        entries.extend(name + struct.pack(">I", len(image) + 8) + image)
    return b"icns" + struct.pack(">I", len(entries) + 8) + entries


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output
    output.write_bytes(ico() if output.suffix == ".ico" else icns())
