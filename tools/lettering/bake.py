#!/usr/bin/env python3
"""Build core/assets/lettering/overpass.bin from tools/lettering/Overpass.ttf.

    python3 tools/lettering/bake.py [--size 64] [--out FILE] [--preview FILE.png]

It needs only Python with Pillow and numpy (Pillow's FreeType must know variable fonts, and Raqm for kerning).
What it makes is committed, so nobody needs it to build the game. At the end it reads its own file back and
draws lines from what it read, so a file that does not say what was drawn is not written.

The file is one atlas of signed distances, one byte a texel, and the tables that set type with it.

  Header (24 bytes, little-endian):
    magic   [u8; 4]  b"GOTF"
    version u8       1
    em      u8       the size the letters were drawn at, in texels
    spread  u8       how far from its edge a texel clamps, in texels times 16
    faces   u8       1
    cap     u16      height of a capital, in 1/1024 em
    glyphs  u16      records that follow
    pairs   u16      kerning pairs
    marks   u16      accented letters, each a letter and a mark
    wide    u16      atlas width in texels
    high    u16      atlas height in texels
    bytes   u32      length of the atlas

  Glyph (14 bytes): code u16, x u16, y u16, wide u8, high u8, left i16, foot i16, advance u16.
    `left` runs from the origin to the left of the cell and `foot` from the bottom of the cell up to the line,
    both in 1/1024 em. The cell holds the ink and the spread around it.

  Pair (3 bytes): first u8, second u8, kern i8. Glyph numbers; the kerning is in 1/1024 em.

  Mark (8 bytes): code u16, letter u8, mark u8, right i16, up i16. Where the mark's origin stands beside the letter's.

  Atlas: rows of texels from the top, each from the left, one plain byte a texel and nothing to decode them.

A texel is 128 at the edge of the letter, and 127 further out for each `spread` texels: 1 far inside, 255 far outside.
"""
import argparse
import struct
import sys
import unicodedata
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
DEFAULT_OUT = HERE.parent.parent / "core" / "assets" / "lettering" / "overpass.bin"
BUDGET = 450 * 1000

UNIT = 1024  # a 1024th of an em, so that a letter 200 pixels tall is set to a quarter of a pixel
SS = 8  # samples a texel is drawn at, to find its edge to an eighth of one
REACH = 48  # samples over which the nearest edge is looked for
HEAD = struct.Struct("<4sBBBBHHHHHHI")
GLYPH = struct.Struct("<HHHBBhhH")
PAIR = struct.Struct("<BBb")
MARK = struct.Struct("<HBBhh")

PRINTABLE = "".join(chr(c) for c in range(0x20, 0x7F))
# The letters of western Europe that are not a plain letter with a mark above it.
SINGLE = "ÆØæøŒœßŞşĞğİıĄąĘęĆćŁłŃńŚśŹźŻżĂăŢţ"
# Marks, and under each the letters it goes over: those of western Europe, and a few more that cost nothing.
MARKS = {
    0x300: "ÀÈÌÒÙàèìòù",
    0x301: "ÁĆÉÍĹŃÓŚÚÝŹáćéíĺńóśúýź",
    0x302: "ÂÊÎÔÛâêîôû",
    0x303: "ÃÑÕãñõ",
    0x308: "ÄËÏÖÜŸäëïöüÿ",
    0x30A: "ÅŮåů",
    0x30C: "ČŠŽčšž",
    0x327: "ÇŞŢçşţ",
}
# The table above names letters that are already accented; what is set is each one's plain letter under its mark.
ACCENTED = sorted({unicodedata.normalize("NFC", unicodedata.normalize("NFD", base)[0] + chr(mark)) for mark, bases in MARKS.items() for base in bases})
SIGNS = "©°·×÷–—‘’“”…«»‹›•←→↑↓"
BASE = "a"  # what a mark alone is drawn over, to find its shape and its place
KERN = 5  # the smallest kerning kept, in 1/1024 em


def font_at(path, size, weight):
    font = ImageFont.truetype(str(path), size)
    font.set_variation_by_name(weight)
    return font


def picture(font, text, size, at):
    """`text` in white with its origin at `at`, on a black field `size` wide and high."""
    image = Image.new("L", size, 0)
    ImageDraw.Draw(image).text(at, text, font=font, fill=255, anchor="ls")
    return image


def distance(binary):
    """How far each sample is from the nearest 1, as far as REACH and a little past it."""
    f = np.where(binary, np.float32(0.0), np.float32(1e5))
    best = f.copy()
    for k in range(1, REACH + 1):
        d = np.float32(k * k)
        best[:, k:] = np.minimum(best[:, k:], f[:, :-k] + d)
        best[:, :-k] = np.minimum(best[:, :-k], f[:, k:] + d)
    g = best
    best = g.copy()
    for k in range(1, REACH + 1):
        d = np.float32(k * k)
        best[k:, :] = np.minimum(best[k:, :], g[:-k, :] + d)
        best[:-k, :] = np.minimum(best[:-k, :], g[k:, :] + d)
    return np.sqrt(best)


def from_picture(ink, origin_x, origin_y, spread):
    """A picture of ink, as signed distances in texels about the origin at (`origin_x`, `origin_y`) in samples:
    (rows with y downwards, left, top, wide, high). `top` is the top of the cell above the line and `left` the left of
    the cell right of the origin, both in texels."""
    ink = np.asarray(ink) >= 128
    signed = distance(ink) - distance(~ink)  # positive outside the ink
    (ys, xs) = np.nonzero(ink)
    reach = spread * SS
    (ix0, iy0, ix1, iy1) = (xs.min() - origin_x, ys.min() - origin_y, xs.max() + 1 - origin_x, ys.max() + 1 - origin_y)
    (cx0, cy0, cx1, cy1) = ((ix0 - reach) // SS * SS, (iy0 - reach) // SS * SS, -(-(ix1 + reach) // SS) * SS, -(-(iy1 + reach) // SS) * SS)
    (left, top, wide, high) = (cx0 // SS, -cy0 // SS, (cx1 - cx0) // SS, (cy1 - cy0) // SS)
    rows = signed[origin_y + cy0:origin_y + cy1, origin_x + cx0:origin_x + cx1]
    return rows.reshape(high, SS, wide, SS).mean(axis=(1, 3)) / SS, left, top, wide, high


def cell(font, path, weight, text, spread):
    """What is drawn at the origin, as [`from_picture`] gives it."""
    big = font_at(path, font.size * SS, weight)
    box = big.getbbox(text, anchor="ls")
    if box is None or box[2] <= box[0] or box[3] <= box[1]:
        return None
    pad = 8 * SS
    image = picture(big, text, (box[2] - box[0] + 2 * pad, box[3] - box[1] + 2 * pad), (pad - box[0], pad - box[1]))
    return from_picture(image, pad - box[0], pad - box[1], spread)


class Glyph:
    def __init__(self, char, made, advance):
        (self.rows, self.left, self.top, self.wide, self.high) = made
        (self.char, self.advance, self.x, self.y) = (char, advance, 0, 0)


def bake_face(path, weight, em, spread):
    """Every glyph of one weight, with its kerning and its accented letters. Measures are in 1/1024 em."""
    font = font_at(path, em, weight)
    unit = UNIT / em
    big = font_at(path, em * SS, weight)
    glyphs = {}

    def keep(char, made):
        if made is not None:
            glyphs[char] = Glyph(char, made, round(font.getlength(char) * unit))

    for char in sorted(PRINTABLE + SINGLE + SIGNS):
        if char != " ":
            keep(char, cell(font, path, weight, char, spread))

    # A mark alone has no place of its own, so it is drawn over a letter that is then taken away.
    def over(base, mark):
        size, at = (em * SS * 4, em * SS * 4), (em * SS, 2 * em * SS)
        rest = np.asarray(picture(big, base + mark, size, at)).astype(np.int16) - np.asarray(picture(big, base, size, at)).astype(np.int16)
        return np.where(rest > 96, 255, 0).astype(np.uint8), at

    alone = {}
    for mark in sorted(chr(m) for m in MARKS):
        (rest, at) = over(BASE, mark)
        if rest.any():
            alone[mark] = rest
            keep(mark, from_picture(rest, at[0], at[1], spread))
            glyphs[mark].advance = 0
    marks = []
    for char in ACCENTED:
        parts = [c for c in unicodedata.normalize("NFD", char) if c in glyphs]
        if len(parts) != 2:
            continue
        (base, mark) = parts
        # Where the mark stands over this letter: the letter with it, less the letter, against the mark alone.
        (rest, _) = over(base, mark)
        (ys, xs), (my, mx) = np.nonzero(rest > 96), np.nonzero(alone[mark] > 96)
        if len(xs) and len(mx):
            marks.append((char, base, mark, round((xs.min() - mx.min()) / SS * unit), round((my.min() - ys.min()) / SS * unit)))
    pairs = []
    for a in glyphs:
        for b in glyphs:
            if glyphs[a].advance * glyphs[b].advance == 0:
                continue
            kern = round((font.getlength(a + b) - font.getlength(a) - font.getlength(b)) * unit)
            if KERN <= abs(kern) <= 127:
                pairs.append((a, b, kern))
    box = font.getbbox("H", anchor="ls")
    return glyphs, pairs, marks, round((box[3] - box[1]) * unit)


def build(path, em, spread):
    glyphs, pairs, marks, cap = bake_face(path, "Bold", em, spread)
    number = {char: i for i, char in enumerate(glyphs)}
    # Shelves: the tallest cells first.
    area = sum(g.wide * g.high for g in glyphs.values())
    wide = int(16 * np.ceil(np.sqrt(area * 1.2) / 16))
    (x, y, tall) = (0, 0, 0)
    for g in sorted(glyphs.values(), key=lambda g: (-g.high, -g.wide)):
        if x + g.wide > wide:
            (x, y, tall) = (0, y + tall, 0)
        (g.x, g.y) = (x, y)
        x += g.wide
        tall = max(tall, g.high)
    high = y + tall
    # What no letter fills is as far outside one as a texel can say: the filter on the card blends a cell's first
    # row and column with the texels beside them in the atlas.
    atlas = np.full((high, wide), 255, dtype=np.int16)
    for g in glyphs.values():
        assert g.wide < 256 and g.high < 256 and g.x < 65536 and g.y < 65536
        atlas[g.y:g.y + g.high, g.x:g.x + g.wide] = np.clip(np.rint(128 + 127 * g.rows / spread), 1, 255)
    plain = atlas.astype(np.uint8).tobytes()  # plain bytes, one a texel
    head = HEAD.pack(b"GOTF", 2, em, round(spread * 16), 1, cap, len(glyphs), len(pairs), len(marks), wide, high, len(plain))
    table = b"".join(GLYPH.pack(ord(g.char), g.x, g.y, g.wide, g.high, round(g.left * UNIT / em), round((g.top - g.high) * UNIT / em), g.advance)
                     for g in glyphs.values())
    table += b"".join(PAIR.pack(number[a], number[b], k) for (a, b, k) in pairs)
    table += b"".join(MARK.pack(ord(c), number[a], number[b], right, up) for (c, a, b, right, up) in marks)
    blob = head + table + plain
    return blob, dict(glyphs=len(glyphs), pairs=len(pairs), marks=len(marks), atlas=f"{wide}x{high}", table=len(table), atlas_bytes=len(plain))


def read(blob):
    """Everything in the file, as it was written. Fails if it is not whole."""
    (_, version, em, spread, faces, cap, glyphs, pairs, marks, wide, high, size) = HEAD.unpack_from(blob)
    if version != 2 or faces != 1 or em == 0 or spread == 0 or wide == 0 or high == 0:
        raise ValueError("not a file of lettering")
    at = HEAD.size
    table = {}
    for _ in range(glyphs):
        (code, x, y, w, h, left, foot, advance) = GLYPH.unpack_from(blob, at)
        table[chr(code)] = (x, y, w, h, left, foot, advance)
        at += GLYPH.size
    names = list(table)
    kern = {}
    for _ in range(pairs):
        (a, b, k) = PAIR.unpack_from(blob, at)
        kern[names[a], names[b]] = k
        at += PAIR.size
    accent = {}
    for _ in range(marks):
        (code, a, b, right, up) = MARK.unpack_from(blob, at)
        accent[chr(code)] = (names[a], names[b], right, up)
        at += MARK.size
    atlas = np.frombuffer(blob[at:at + size], dtype=np.uint8).astype(np.int16).reshape(high, wide).copy()
    return dict(em=em, spread=spread / 16, cap=cap, glyphs=table, kern=kern, marks=accent, atlas=atlas)


def bilinear(tile, u, v):
    """The tile at texel places `u` (across) and `v` (down), between its texels."""
    (u0, v0) = (np.floor(u).astype(int), np.floor(v).astype(int))
    (fu, fv) = (u - u0, v - v0)
    (h, w) = tile.shape

    def at(a, b):
        return tile[np.clip(b, 0, h - 1)[:, None], np.clip(a, 0, w - 1)[None, :]]

    return at(u0, v0) * (1 - fu)[None, :] * (1 - fv)[:, None] + at(u0 + 1, v0) * fu[None, :] * (1 - fv)[:, None] \
        + at(u0, v0 + 1) * (1 - fu)[None, :] * fv[:, None] + at(u0 + 1, v0 + 1) * fu[None, :] * fv[:, None]


def render(face, line, pixels):
    """A line set from what the file says, white on black, its capitals `pixels` tall."""
    em_px = pixels * UNIT / face["cap"]  # an em, in pixels
    texel = em_px / face["em"]  # a texel, in pixels
    (glyphs, atlas) = (face["glyphs"], face["atlas"])
    place = []
    pad = 4
    (x, y) = (2.0 + pad, pixels * 1.5 + 2.0 + pad)
    for char in line:
        if char in face["marks"]:
            (base, mark, right, up) = face["marks"][char]
            place += [(base, x, y), (mark, x + right * em_px / UNIT, y - up * em_px / UNIT)]
            x += glyphs[base][6] * em_px / UNIT
        elif char in glyphs:
            place.append((char, x, y))
            x += glyphs[char][6] * em_px / UNIT
        else:
            x += em_px * 0.5
    wide = int(x + 2 * em_px) + 2 * pad
    image = np.zeros((int(pixels * 3.4) + 4 + 2 * pad, wide), dtype=np.float32)
    for (char, x, y) in place:
        (tx, ty, w, h, left, foot, _) = glyphs[char]
        if w == 0:
            continue
        # The cell's top left on the picture, and every pixel of it in texels.
        (cx, cy) = (x + left * em_px / UNIT, y - foot * em_px / UNIT - h * texel)
        (c0, r0) = (int(np.floor(cx)) - 1, int(np.floor(cy)) - 1)
        u = (np.arange(c0, int(np.ceil(cx + w * texel)) + 1) + 0.5 - cx) / texel - 0.5
        v = (np.arange(r0, int(np.ceil(cy + h * texel)) + 1) + 0.5 - cy) / texel - 0.5
        away = (bilinear(atlas[ty:ty + h, tx:tx + w].astype(np.float32), u, v) - 128) / 127 * face["spread"] * texel
        image[r0:r0 + len(v), c0:c0 + len(u)] = np.maximum(image[r0:r0 + len(v), c0:c0 + len(u)], np.clip(0.5 - away, 0.0, 1.0))
    return (image * 255).astype(np.uint8)


def sheet(face, lines):
    """The lines at the heights they are read at: from the least that is allowed to the most that is asked."""
    shown = {9: lines[:2], 14: lines[:2], 24: lines, 60: lines[:3], 200: lines[:1]}
    rows = []
    for pixels, its in shown.items():
        for line in its:
            rows.append(render(face, line, pixels)[: int(pixels * 2.3) + 4])
    wide = max(r.shape[1] for r in rows) + 8  # every row stands 4 texels in from either edge
    out = np.zeros((sum(r.shape[0] + 6 for r in rows) + 4, wide), dtype=np.uint8)
    at = 4
    for r in rows:
        out[at:at + r.shape[0], 4:4 + r.shape[1]] = r
        at += r.shape[0] + 6
    return out


def main():
    parser = argparse.ArgumentParser(description="Bake the Overpass typeface into one file of signed distances.")
    parser.add_argument("--size", type=int, default=64, help="the size in texels that the letters are drawn at (64)")
    parser.add_argument("--spread", type=int, default=0, help="how far in texels the distances run before they clamp (a sixteenth of the size)")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--preview", type=Path, help="also draw lines from the file made, as a picture")
    args = parser.parse_args()
    spread = int(args.spread or max(2, round(args.size / 18)))
    path = HERE / "Overpass.ttf"
    (blob, facts) = build(path, args.size, spread)
    face = read(blob)  # the file must read back whole
    if args.preview:
        args.preview.parent.mkdir(parents=True, exist_ok=True)
        Image.fromarray(sheet(face, ["Photographs for Dot", "FLY ABOUT: PYLONS 489 FT", "Hatcher Pass, ÀÉÎÕ Üß Œuf ångström"])).save(args.preview)
    size = len(blob)
    print(f"{args.out}: {size} bytes ({size / 1000:.1f} KB), {facts}")
    if size > BUDGET:
        print(f"too large: at most {BUDGET} bytes", file=sys.stderr)
        return 2
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_bytes(blob)
    return 0


if __name__ == "__main__":
    sys.exit(main())
