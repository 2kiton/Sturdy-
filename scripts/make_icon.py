#!/usr/bin/env python3
"""Draws the app icon and saves it as assets/AppIcon.icns.

Only needed if the default pet picture (assets/pet.png) or the icon's look
changes. Run

    python3 scripts/make_icon.py

The icon is the default pet on a tomato-red rounded square ("pomodoro" is
Italian for tomato). It is drawn once at 1024 pixels, then shrunk for the
smaller sizes macOS uses. macOS's own `iconutil` tool packs the sizes into
one .icns file. Only Python's built-in libraries are used.
"""

import struct
import subprocess
import tempfile
import zlib
from pathlib import Path

ASSETS = Path(__file__).parent.parent / "assets"

SIZE = 1024
# Apple's icon layout: the rounded square is 824 of the 1024 pixels, which
# leaves room for the shadow macOS adds around it.
SQUARE = 824
# How round the corners are. Higher is squarer; 5 is close to Apple's shape.
ROUNDNESS = 5.0
# How wide the pet is drawn, as a share of the rounded square.
PET_WIDTH = 0.78
# How far below the middle the pet sits, in pixels, leaving room for its
# shadow without looking top-heavy.
PET_DROP = 20

TOP_COLOUR = (240, 84, 66)  # Tomato red, lighter at the top...
BOTTOM_COLOUR = (196, 44, 40)  # ...and darker at the bottom.
# The soft oval shadow under the pet: its colour and darkest opacity.
SHADOW_COLOUR = (110, 20, 20)
SHADOW_STRENGTH = 0.35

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


# ----- Reading and writing PNG files -----


def read_png(path):
    """Reads an 8-bit RGBA PNG (as saved by most apps) into rows of
    (red, green, blue, alpha) pixels."""
    data = path.read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", f"{path} is not a PNG"
    width = height = None
    compressed = b""
    position = 8
    while position < len(data):
        (length,) = struct.unpack(">I", data[position : position + 4])
        kind = data[position + 4 : position + 8]
        body = data[position + 8 : position + 8 + length]
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
            assert (depth, colour, interlace) == (8, 6, 0), "the PNG must be 8-bit RGBA"
        elif kind == b"IDAT":
            compressed += body
        position += 12 + length

    # Each row starts with a "filter" byte saying how it was squeezed:
    # relative to the pixel to the left, the one above, or a mix.
    raw = zlib.decompress(compressed)
    stride = width * 4
    rows = []
    previous = bytearray(stride)
    for y in range(height):
        start = y * (stride + 1)
        kind = raw[start]
        line = bytearray(raw[start + 1 : start + 1 + stride])
        for i in range(stride):
            left = line[i - 4] if i >= 4 else 0
            up = previous[i]
            up_left = previous[i - 4] if i >= 4 else 0
            if kind == 1:
                line[i] = (line[i] + left) & 255
            elif kind == 2:
                line[i] = (line[i] + up) & 255
            elif kind == 3:
                line[i] = (line[i] + (left + up) // 2) & 255
            elif kind == 4:
                guess = left + up - up_left
                # "Paeth": whichever neighbour is closest to the guess.
                nearest = min(
                    (abs(guess - left), left),
                    (abs(guess - up), up),
                    (abs(guess - up_left), up_left),
                    key=lambda pair: pair[0],
                )[1]
                line[i] = (line[i] + nearest) & 255
        rows.append([tuple(line[x * 4 : x * 4 + 4]) for x in range(width)])
        previous = line
    return rows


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


# ----- Drawing -----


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


def sample(picture, x, y):
    """The picture's colour at a point between pixels, blended from the four
    nearest ones ("bilinear"), so enlarging it looks smooth.

    Returns red, green and blue already multiplied by alpha, so see-through
    pixels don't leave dark fringes.
    """
    height, width = len(picture), len(picture[0])
    x = min(max(x - 0.5, 0), width - 1)
    y = min(max(y - 0.5, 0), height - 1)
    x0, y0 = int(x), int(y)
    x1, y1 = min(x0 + 1, width - 1), min(y0 + 1, height - 1)
    fx, fy = x - x0, y - y0
    total = [0.0, 0.0, 0.0, 0.0]
    for px, py, weight in (
        (x0, y0, (1 - fx) * (1 - fy)),
        (x1, y0, fx * (1 - fy)),
        (x0, y1, (1 - fx) * fy),
        (x1, y1, fx * fy),
    ):
        r, g, b, a = picture[py][px]
        alpha = a / 255 * weight
        total[0] += r * alpha
        total[1] += g * alpha
        total[2] += b * alpha
        total[3] += alpha
    return total


def blend(under, over, alpha):
    """`over` laid on top of `under` at the given opacity."""
    return tuple(u + (o - u) * alpha for u, o in zip(under, over))


def draw_icon(pet):
    """The full-size icon, as rows of (red, green, blue, alpha) pixels."""
    pet_height, pet_width = len(pet), len(pet[0])
    width = SQUARE * PET_WIDTH
    scale = width / pet_width
    height = pet_height * scale
    left = (SIZE - width) / 2
    top = (SIZE - height) / 2 + PET_DROP
    # The shadow: a flat oval under the pet's feet.
    shadow_x, shadow_y = SIZE / 2, top + height * 0.97
    shadow_rx, shadow_ry = width * 0.38, height * 0.07

    image = []
    for y in range(SIZE):
        # Blend from the top colour to the bottom one.
        background = blend(TOP_COLOUR, BOTTOM_COLOUR, y / (SIZE - 1))
        row = []
        for x in range(SIZE):
            coverage = square_coverage(x, y)
            if coverage == 0:
                row.append((0, 0, 0, 0))
                continue
            colour = background

            # Darkest in the middle of the oval, fading out at its edge.
            distance = ((x - shadow_x) / shadow_rx) ** 2 + ((y - shadow_y) / shadow_ry) ** 2
            if distance < 1:
                colour = blend(colour, SHADOW_COLOUR, SHADOW_STRENGTH * (1 - distance))

            if left <= x < left + width and top <= y < top + height:
                r, g, b, a = sample(pet, (x + 0.5 - left) / scale, (y + 0.5 - top) / scale)
                if a > 0:
                    # Undo the alpha multiplication from `sample`, then lay
                    # the pet over what is already there.
                    colour = blend(colour, (r / a, g / a, b / a), a)

            row.append((*(round(c) for c in colour), round(255 * coverage)))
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


if __name__ == "__main__":
    target = ASSETS / "AppIcon.icns"
    full = draw_icon(read_png(ASSETS / "pet.png"))
    # The separate sizes go in a temporary folder, which is deleted
    # afterwards even if something fails. Only the .icns file is kept.
    with tempfile.TemporaryDirectory() as temporary:
        iconset = Path(temporary) / "AppIcon.iconset"
        iconset.mkdir()
        for name, size in ICONSET.items():
            write_png(iconset / name, full if size == SIZE else shrink(full, size))
        subprocess.run(["iconutil", "-c", "icns", str(iconset), "-o", str(target)], check=True)
    print(f"Saved {target}")
