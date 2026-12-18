#!/usr/bin/env python3
"""Draws the app icon and saves it as assets/AppIcon.icns.

Only needed if you change the goose or the icon's look. Run

    python3 scripts/make_icon.py

The icon is the goose from draw_goose.py on a tomato-red rounded square
("pomodoro" is Italian for tomato). It is drawn once at 1024 pixels, then
shrunk for the smaller sizes macOS uses. macOS's own `iconutil` tool packs
the sizes into one .icns file.
"""

import struct
import subprocess
import tempfile
import zlib
from pathlib import Path

from draw_goose import PICTURE, add_outline

SIZE = 1024
# Apple's icon layout: the rounded square is 824 of the 1024 pixels, which
# leaves room for the shadow macOS adds around it.
SQUARE = 824
# How round the corners are. Higher is squarer; 5 is close to Apple's shape.
ROUNDNESS = 5.0
# Each goose pixel becomes a block this many icon pixels wide.
GOOSE_SCALE = 20

TOP_COLOUR = (240, 84, 66)  # Tomato red, lighter at the top...
BOTTOM_COLOUR = (196, 44, 40)  # ...and darker at the bottom.

# The file names `iconutil` expects, and their sizes in pixels.
ICONSET = {
    "icon_16x16.png": 16,
    "icon_16x16@2x.png": 32,
    "icon_32x32.png": 32,
    "icon_32x32@2x.png": 64,
    "icon_128x128.png": 128,
    "icon_128x128@2x.png": 256,
    "icon_256x256.png": 256,
    "icon_256x256@2x.png": 512,
    "icon_512x512.png": 512,
    "icon_512x512@2x.png": 1024,
}


def square_coverage(x, y):
    """How much of pixel (x, y) is inside the rounded square, from 0 to 1.

    Checks 4 points inside the pixel, which smooths the edge.
    """
    half = SQUARE / 2
    inside = 0
    for dx, dy in ((0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)):
        u = abs(x + dx - SIZE / 2) / half
        v = abs(y + dy - SIZE / 2) / half
        if u**ROUNDNESS + v**ROUNDNESS <= 1:
            inside += 1
    return inside / 4


def draw_icon():
    """The full-size icon, as rows of (red, green, blue, alpha) pixels."""
    rows = PICTURE.split()
    goose = add_outline(rows)
    goose_size = len(rows) * GOOSE_SCALE
    # Centred, and nudged down a little so the goose looks balanced.
    left = (SIZE - goose_size) // 2
    top = (SIZE - goose_size) // 2 + GOOSE_SCALE

    image = []
    for y in range(SIZE):
        # Blend from the top colour to the bottom one.
        mix = y / (SIZE - 1)
        background = tuple(
            round(t + (b - t) * mix) for t, b in zip(TOP_COLOUR, BOTTOM_COLOUR)
        )
        row = []
        for x in range(SIZE):
            coverage = square_coverage(x, y)
            if coverage == 0:
                row.append((0, 0, 0, 0))
                continue
            colour = background
            gx, gy = (x - left) // GOOSE_SCALE, (y - top) // GOOSE_SCALE
            if 0 <= x - left < goose_size and 0 <= y - top < goose_size:
                colour = goose.get((gx, gy), background)
            row.append((*colour, round(255 * coverage)))
        image.append(row)
    return image


def shrink(image, size):
    """Shrinks the icon by averaging blocks of pixels, so edges stay smooth.

    Colours are weighted by how opaque they are, so the see-through corners
    don't darken the edge.
    """
    block = len(image) // size
    result = []
    for y in range(size):
        row = []
        for x in range(size):
            totals = [0, 0, 0, 0]
            for py in range(y * block, (y + 1) * block):
                for r, g, b, a in image[py][x * block : (x + 1) * block]:
                    totals[0] += r * a
                    totals[1] += g * a
                    totals[2] += b * a
                    totals[3] += a
            alpha = totals[3]
            if alpha == 0:
                row.append((0, 0, 0, 0))
            else:
                colour = (round(totals[i] / alpha) for i in range(3))
                row.append((*colour, round(alpha / block**2)))
        result.append(row)
    return result


def write_png(path, image):
    """Saves rows of (red, green, blue, alpha) pixels as a PNG file."""

    def chunk(name, data):
        body = name + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    # Each row starts with its filter type: 0, none.
    lines = b"".join(b"\0" + bytes(v for pixel in row for v in pixel) for row in image)
    header = struct.pack(">IIBBBBB", len(image[0]), len(image), 8, 6, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(lines, 9))
        + chunk(b"IEND", b"")
    )


if __name__ == "__main__":
    target = Path(__file__).parent.parent / "assets" / "AppIcon.icns"
    full = draw_icon()
    # The separate sizes go in a temporary folder, which is deleted
    # afterwards even if something fails. Only the .icns file is kept.
    with tempfile.TemporaryDirectory() as temporary:
        iconset = Path(temporary) / "AppIcon.iconset"
        iconset.mkdir()
        for name, size in ICONSET.items():
            write_png(iconset / name, full if size == SIZE else shrink(full, size))
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(target)], check=True)
    print(f"Saved {target}")
