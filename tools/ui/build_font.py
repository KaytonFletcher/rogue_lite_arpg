"""Builds assets/ui/pixelify_sans_grid.ttf: Pixelify Sans snapped to whole pixels.

python3 tools/ui/build_font.py PixelifySans[wght].ttf

The source is `ofl/pixelifysans` in github.com/google/fonts (SIL Open Font License, no reserved
font name; the licence is `assets/ui/pixelify_sans_OFL.txt`). Its outlines sit about 0.1 px off
the grid and its advances are fractions of a pixel, so text drawn at 2x mixes 1 px and 2 px
strokes. Here every outline point and advance lands on the grid: 11 units of font size are
11 pixels of art, so sizes that are multiples of 11 are exact. The digits and the letters in
`REDRAWN` are replaced, because the source's 5 reads as S, its 2 as 8 and its B as G at this
size. Needs `fonttools`.
"""
import os
import re
import sys

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

OUT = os.path.join(os.path.dirname(__file__), "..", "..", "assets", "ui", "pixelify_sans_grid.ttf")

SOURCE_PIXEL = 1000 / 11  # source units per pixel
LEFT, BASELINE = 65, -7  # where the source's pixel grid starts
PIXEL = 100  # units per pixel in the built font
EM = 11 * PIXEL
ASCENT, DESCENT = 10 * PIXEL, -3 * PIXEL

# Rows from the top, the last one on the baseline.
REDRAWN = {
    "0": ".###. #...# #..## #.#.# ##..# #...# .###.",
    "1": ".#. ##. .#. .#. .#. .#. ###",
    "2": ".###. #...# ....# ...#. ..#.. .#... #####",
    "3": "####. ....# ....# .###. ....# ....# ####.",
    "4": "...#. ..##. .#.#. #..#. ##### ...#. ...#.",
    "5": "##### #.... ####. ....# ....# #...# .###.",
    "6": ".###. #.... #.... ####. #...# #...# .###.",
    "7": "##### ....# ...#. ...#. ..#.. ..#.. ..#..",
    "8": ".###. #...# #...# .###. #...# #...# .###.",
    "9": ".###. #...# #...# .#### ....# ....# .###.",
    "B": "####. #...# #...# ####. #...# #...# ####.",
    "C": ".###. #...# #.... #.... #.... #...# .###.",
    "E": "##### #.... #.... ####. #.... #.... #####",
    "F": "##### #.... #.... ####. #.... #.... #....",
    "G": ".###. #...# #.... #.### #...# #...# .###.",
    "P": "####. #...# #...# ####. #.... #.... #....",
    "R": "####. #...# #...# ####. #.#.. #..#. #...#",
    "S": ".#### #.... #.... .###. ....# ....# ####.",
    "T": "##### ..#.. ..#.. ..#.. ..#.. ..#.. ..#..",
    "Z": "##### ....# ...#. ..#.. .#... #.... #####",
    "e": ".###. #...# ##### #.... .###.",
}


def draw_rows(rows):
    """A glyph of one box per run of pixels, and its advance."""
    pen, rows = TTGlyphPen(None), rows.split()
    for index, row in enumerate(rows):
        bottom = (len(rows) - 1 - index) * PIXEL
        for run in re.finditer("#+", row):
            left, right = run.start() * PIXEL, run.end() * PIXEL
            corners = [(left, bottom), (left, bottom + PIXEL), (right, bottom + PIXEL), (right, bottom)]
            pen.moveTo(corners[0])
            for corner in corners[1:]:
                pen.lineTo(corner)
            pen.closePath()
    return pen.glyph(), (len(rows[0]) + 1) * PIXEL


def snap(point):
    x, y = point
    return (round((x - LEFT) / SOURCE_PIXEL) * PIXEL, round((y - BASELINE) / SOURCE_PIXEL) * PIXEL)


def main():
    font = instantiateVariableFont(TTFont(sys.argv[1]), {"wght": 400})
    glyph_set = font.getGlyphSet()
    glyphs = {}
    for name in font.getGlyphOrder():
        recording = DecomposingRecordingPen(glyph_set)
        glyph_set[name].draw(recording)
        pen = TTGlyphPen(None)
        for operator, points in recording.value:
            getattr(pen, operator)(*[snap(point) for point in points])
        glyphs[name] = pen.glyph()
    advances = {name: max(0, round(font["hmtx"][name][0] / SOURCE_PIXEL)) * PIXEL for name in glyphs}
    advances[font.getBestCmap()[ord(" ")]] = 4 * PIXEL  # the source's 3 runs words together
    for character, rows in REDRAWN.items():
        name = font.getBestCmap()[ord(character)]
        glyphs[name], advances[name] = draw_rows(rows)
    for name, glyph in glyphs.items():
        font["glyf"][name] = glyph
        glyph.recalcBounds(font["glyf"])
        font["hmtx"][name] = (advances[name], getattr(glyph, "xMin", 0))

    font["head"].unitsPerEm = EM
    for table, ascent, descent, gap in [("hhea", "ascent", "descent", "lineGap"),
                                        ("OS/2", "sTypoAscender", "sTypoDescender", "sTypoLineGap")]:
        setattr(font[table], ascent, ASCENT)
        setattr(font[table], descent, DESCENT)
        setattr(font[table], gap, 0)
    font["OS/2"].usWinAscent, font["OS/2"].usWinDescent = ASCENT, -DESCENT
    for record in font["name"].names:
        if record.nameID in (1, 3, 4, 6, 16):
            text = "PixelifySansGrid" if record.nameID == 6 else "Pixelify Sans Grid"
            font["name"].setName(text, record.nameID, record.platformID, record.platEncID, record.langID)
    # Kerning and marks move glyphs by fractions of a pixel.
    for tag in ("GPOS", "GSUB", "GDEF", "STAT", "gasp", "prep", "fpgm", "cvt ", "HVAR", "MVAR", "avar", "DSIG"):
        if tag in font:
            del font[tag]
    font.save(OUT)
    print("wrote", os.path.normpath(OUT), os.path.getsize(OUT), "bytes")


if __name__ == "__main__":
    main()
