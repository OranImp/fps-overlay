"""Builds the overlay's static fonts from the downloaded originals.

For each family: instance a Regular-ish and a Bold weight from variable fonts, make tabular
(fixed-width) digits the default where the font offers them, so numbers do not jitter as they
change, and keep only Basic Latin plus a few symbols to keep the program small.

usage: make_fonts.py <work dir with downloaded fonts> <output dir>
"""

import subprocess
import sys
from pathlib import Path

from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

work, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)

# (output name, source, axis locations or None for a static source, weight class)
FONTS = [
    ("JetBrainsMono-Regular", "JetBrainsMono-VF.ttf", {"wght": 500}, 400),
    ("JetBrainsMono-Bold", "JetBrainsMono-VF.ttf", {"wght": 700}, 700),
    ("Inter-Regular", "Inter-VF.ttf", {"wght": 500, "opsz": 24}, 400),
    ("Inter-Bold", "Inter-VF.ttf", {"wght": 700, "opsz": 24}, 700),
    ("Rajdhani-Regular", "Rajdhani-Medium.ttf", None, 400),
    ("Rajdhani-Bold", "Rajdhani-Bold.ttf", None, 700),
    ("FOOrbital-Regular", "Orbitron-VF.ttf", {"wght": 500}, 400),
    ("FOOrbital-Bold", "Orbitron-VF.ttf", {"wght": 700}, 700),
]

# Family names shown to users.
FAMILY_NAMES = {"JetBrainsMono": "JetBrains Mono", "FOOrbital": "FO Orbital"}
# Orbitron's licence reserves the name "Orbitron" (SIL OFL 1.1, clause 3), and the copy built here
# is modified (subset, fixed-width digits), so it goes by another name and says where it is from.
DERIVED_FROM = {"FOOrbital": "Orbitron"}

UNICODES = list(range(0x20, 0x7F)) + [0xB7, 0x2013, 0x2014, 0x2026, 0x2212]


def force_tabular_digits(font: TTFont) -> None:
    """Gives all digits the widest digit's advance, centring each glyph in it."""
    cmap = font.getBestCmap()
    glyf, hmtx = font["glyf"], font["hmtx"]
    digits = [cmap[ord(c)] for c in "0123456789" if ord(c) in cmap]
    width = max(hmtx[g][0] for g in digits)
    for g in digits:
        advance, lsb = hmtx[g]
        delta = (width - advance) // 2
        glyph = glyf[g]
        if glyph.isComposite():
            for component in glyph.components:
                component.x += delta
        elif glyph.numberOfContours > 0:
            glyph.coordinates.translate((delta, 0))
        glyph.recalcBounds(glyf)
        hmtx[g] = (width, getattr(glyph, "xMin", lsb + delta) if glyph.numberOfContours else lsb + delta)


def build(name: str, source: str, axes, weight: int) -> None:
    font = TTFont(work / source)
    if axes is not None:
        font = instantiateVariableFont(font, axes, updateFontNames=False)
    family = name.split("-")[0]
    family_name = FAMILY_NAMES.get(family, family)
    style = "Bold" if weight >= 700 else "Regular"
    # Consistent names on every platform: one family, Regular and Bold styles.
    names = font["name"]
    renamed = (1, 2, 3, 4, 6, 16, 17, 18, 21, 22, 25) + ((10,) if family in DERIVED_FROM else ())
    names.names = [record for record in names.names if record.nameID not in renamed]
    names.setName(family_name, 1, 3, 1, 0x409)
    names.setName(style, 2, 3, 1, 0x409)
    names.setName(f"{family}-{style}", 3, 3, 1, 0x409)
    names.setName(f"{family_name} {style}", 4, 3, 1, 0x409)
    names.setName(f"{family}-{style}", 6, 3, 1, 0x409)
    if family in DERIVED_FROM:
        names.setName(
            f"Modified from {DERIVED_FROM[family]} for FPS Overlay: Basic Latin subset, fixed-width digits.",
            10,
            3,
            1,
            0x409,
        )
    font["OS/2"].usWeightClass = weight
    font["OS/2"].fsSelection = (font["OS/2"].fsSelection & ~0b1100001) | (0b100000 if weight >= 700 else 0b1000000)
    font["head"].macStyle = 1 if weight >= 700 else 0
    if "STAT" in font:
        del font["STAT"]

    options = Options()
    options.layout_features = ["*"]
    options.name_IDs = ["*"]
    options.notdef_outline = True
    subsetter = Subsetter(options)
    subsetter.populate(unicodes=UNICODES)
    subsetter.subset(font)
    tmp = out / f"{name}.tmp.ttf"
    font.save(tmp)

    # Tabular digits by default (a no-op for fonts whose digits are already fixed-width).
    final = out / f"{name}.ttf"
    result = subprocess.run(
        [str(Path(sys.executable).with_name("pyftfeatfreeze")), "-f", "tnum", str(tmp), str(final)],
        capture_output=True,
        text=True,
    )
    if result.returncode != 0 or not final.exists():
        print(f"{name}: no tnum feature frozen ({result.stderr.strip() or result.stdout.strip()})")
        tmp.replace(final)
    else:
        tmp.unlink()
    font = TTFont(final)
    cmap, hmtx = font.getBestCmap(), font["hmtx"]
    if len({hmtx[cmap[ord(c)]][0] for c in "0123456789"}) > 1:
        force_tabular_digits(font)
        # Kerning between digits would make widths vary again.
        if "GPOS" in font:
            del font["GPOS"]
        font.save(final)
        print(f"{name}: digits made fixed-width")
    print(f"{name}: {final.stat().st_size // 1024} KiB")


for spec in FONTS:
    build(*spec)
