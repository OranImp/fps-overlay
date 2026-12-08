"""Draws the application icon: a rounded tile with a teal-to-blue gradient and three rising bars.

Writes assets/icon.ico (16-256 px, used by the exe and the tray) and assets/icon-64.rgba
(raw 64x64 RGBA for the window icon).

usage: make_icon.py <assets dir>
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw

out = Path(sys.argv[1])
S = 1024  # supersampled master


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def master() -> Image.Image:
    top_left, bottom_right = (20, 184, 166), (59, 130, 246)  # teal-500 -> blue-500
    gradient = Image.new("RGBA", (S, S))
    px = gradient.load()
    for y in range(S):
        for x in range(S):
            t = (x + y) / (2 * (S - 1))
            px[x, y] = lerp(top_left, bottom_right, t) + (255,)
    mask = Image.new("L", (S, S), 0)
    ImageDraw.Draw(mask).rounded_rectangle((32, 32, S - 32, S - 32), radius=230, fill=255)
    tile = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    tile.paste(gradient, (0, 0), mask)

    draw = ImageDraw.Draw(tile)
    # Three rising bars.
    bar_w, gap, base = 150, 70, 780
    heights = [260, 400, 560]
    x0 = (S - (3 * bar_w + 2 * gap)) // 2
    for i, h in enumerate(heights):
        x = x0 + i * (bar_w + gap)
        draw.rounded_rectangle((x, base - h, x + bar_w, base), radius=48, fill=(255, 255, 255, 255))
    return tile


big = master()
sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
images = [big.resize((s, s), Image.LANCZOS) for s in sizes]
images[-1].save(out / "icon.ico", format="ICO", sizes=[(s, s) for s in sizes], append_images=images[:-1])
big.resize((64, 64), Image.LANCZOS).tobytes()
(out / "icon-64.rgba").write_bytes(big.resize((64, 64), Image.LANCZOS).tobytes())
big.resize((256, 256), Image.LANCZOS).save(out / "icon-256.png")
print("icon written")
