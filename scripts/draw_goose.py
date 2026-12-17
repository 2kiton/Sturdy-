#!/usr/bin/env python3
"""Draws the default pet and saves it as assets/goose.png.

Only needed if you want to change the goose: edit the picture below, then run

    python3 scripts/draw_goose.py

Each character is one pixel. The dark outline is added automatically, so leave
at least one empty pixel around the edges. The goose must face LEFT, because
the app mirrors the picture when the pet walks right.
"""

import struct
import zlib
from pathlib import Path

# Letter -> colour (red, green, blue). A dot is transparent.
COLOURS = {
    "W": (255, 255, 255),  # feathers
    "S": (214, 222, 235),  # shaded feathers
    "K": (43, 42, 51),     # eye and eyebrow
    "B": (250, 158, 40),   # beak and feet
    "D": (214, 116, 22),   # shaded beak and feet
}
OUTLINE = (43, 42, 51)

PICTURE = """
................................
................................
.......WWWWW....................
......WWWWWWW...................
.....WWWWKKWWW..................
.....WKKKWWWWW..................
.....WWKKWWWWW..................
..BBBBWWWWWWWW..................
.BBBBBWWWWWWWW..................
..DDDDWWWWWWWS..................
......WWWWWWSS..................
.......WWWWWS...................
.......WWWWWS...................
.......WWWWWS...................
.......WWWWWS................W..
.......WWWWWS..............WWW..
.......WWWWWWS..WWWWWW...WWWWW..
.......WWWWWWWWWWWWWWWWWWWWWW...
......WWWWWWWWWSSSSSSSSSWWWWW...
......WWWWWWWWSWWWWWWWWWSWWW....
......WWWWWWWWSWWWWWWWWWSWWS....
......WWWWWWWWWSWWWWWWWSWWWS....
.......WWWWWWWWWSSSSSSSWWWS.....
.......WWWWWWWWWWWWWWWWWWSS.....
........SWWWWWWWWWWWWWWWSS......
.........SSSWWWWWWWWSSSS........
...........SSSSSSSSSS...........
............BB.....BB...........
............BB.....BB...........
..........BBBD...BBBD...........
................................
................................
"""


def add_outline(rows):
    """Makes every empty pixel that touches the goose dark."""
    size = len(rows)
    filled = {(x, y) for y in range(size) for x in range(size) if rows[y][x] != "."}
    pixels = {position: COLOURS[rows[position[1]][position[0]]] for position in filled}
    for x, y in filled:
        for neighbour in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)):
            pixels.setdefault(neighbour, OUTLINE)
    return pixels


def write_png(path, pixels, size):
    """Saves the pixels as a PNG image with a transparent background."""

    def chunk(name, data):
        body = name + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    lines = b""
    for y in range(size):
        lines += b"\0"  # Each row starts with its filter type: 0, none.
        for x in range(size):
            lines += bytes((*pixels[x, y], 255)) if (x, y) in pixels else bytes(4)

    # 8 bits per colour, type 6: red, green, blue and transparency.
    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(lines, 9))
        + chunk(b"IEND", b"")
    )


if __name__ == "__main__":
    rows = PICTURE.split()
    assert all(len(row) == len(rows) for row in rows), "the picture must be square"
    target = Path(__file__).parent.parent / "assets" / "goose.png"
    target.parent.mkdir(exist_ok=True)
    write_png(target, add_outline(rows), len(rows))
    print(f"Saved {target}")
