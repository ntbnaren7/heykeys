"""Build the HeyClicks app icon for Windows and macOS."""

import argparse
from pathlib import Path
import struct
import zlib


def inside(x, y, left, top, right, bottom, radius):
    dx = max(left + radius - x, x - right + radius, 0)
    dy = max(top + radius - y, y - bottom + radius, 0)
    return dx * dx + dy * dy <= radius * radius


def color(x, y):
    if any(inside(x, y, left, top, right, bottom, radius) for left, top, right, bottom, radius in (
        (0.30, 0.37, 0.70, 0.68, 0.065),
        (0.37, 0.24, 0.63, 0.32, 0.025),
        (0.26, 0.73, 0.74, 0.79, 0.025),
    )):
        if not inside(x, y, 0.373, 0.445, 0.627, 0.605, 0.025):
            return (153, 234, 200, 255)
    if inside(x, y, 0.07, 0.07, 0.93, 0.93, 0.20):
        return (25, 37, 40, 255)
    return (0, 0, 0, 0)


def chunk(name, data):
    return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))


def png(size):
    pixels = bytearray()
    offsets = (0.25, 0.75)
    for y in range(size):
        pixels.append(0)
        for x in range(size):
            colors = [color((x + dx) / size, (y + dy) / size) for dy in offsets for dx in offsets]
            alpha = sum(pixel[3] for pixel in colors)
            if alpha:
                pixels.extend(sum(pixel[i] * pixel[3] for pixel in colors) // alpha for i in range(3))
            else:
                pixels.extend((0, 0, 0))
            pixels.append(alpha // len(colors))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(pixels)) + chunk(b"IEND", b""))


def ico():
    sizes = (16, 32, 48, 256)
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
