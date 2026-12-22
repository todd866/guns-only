#!/usr/bin/env python3
"""Draws the placeholder icons and top shelf pictures, and writes both asset catalogs.

    uv run --with pillow apps/apple/scripts/make-art.py

tvOS icons are layers the system moves against each other: an opaque back, then transparent layers.
Keep anything that matters away from the edges, because the system crops the front layers most.
"""

import json
import math
import shutil
from pathlib import Path

from PIL import Image, ImageDraw

CATALOG = Path(__file__).resolve().parent.parent / "tvOS" / "Assets.xcassets"
MAC_CATALOG = CATALOG.parent.parent / "macOS" / "Assets.xcassets"
BRAND = CATALOG / "App Icon & Top Shelf Image.brandassets"
INFO = {"author": "xcode", "version": 1}
SMOOTH = 3  # draw this many times larger, then shrink

SKY_TOP, SKY_LOW = (13, 41, 92), (241, 160, 92)
GROUND, GRID = (24, 30, 26), (96, 104, 84)
PAPER, SHADE = (236, 240, 246, 255), (120, 132, 150, 255)


def back(size):
    """Dusk over a surveyed plain."""
    width, height = size
    picture = Image.new("RGB", size)
    draw = ImageDraw.Draw(picture)
    horizon = int(height * 0.64)
    for y in range(horizon):
        mix = (y / horizon) ** 1.6
        draw.line([(0, y), (width, y)], fill=tuple(round(a + (b - a) * mix) for a, b in zip(SKY_TOP, SKY_LOW)))
    draw.rectangle([0, horizon, width, height], fill=GROUND)
    middle, thin = width / 2, max(1, height // 240)
    for step in range(1, 9):
        y = horizon + (height - horizon) * (step / 8) ** 2.2
        draw.line([(0, y), (width, y)], fill=GRID, width=thin)
    for step in range(-14, 15):
        draw.line([(middle + step * width * 0.012, horizon), (middle + step * width * 0.20, height)], fill=GRID, width=thin)
    return picture


def sun(size):
    """A low sun, half behind the horizon's haze."""
    picture = Image.new("RGBA", size)
    draw = ImageDraw.Draw(picture)
    x, y, radius = size[0] * 0.5, size[1] * 0.42, size[1] * 0.24
    for step in range(12, 0, -1):
        halo = radius * (1 + step * 0.05)
        draw.ellipse([x - halo, y - halo, x + halo, y + halo], fill=(255, 214, 150, 14 + (12 - step) * 3))
    draw.ellipse([x - radius, y - radius, x + radius, y + radius], fill=(255, 236, 200, 255))
    return picture


def dart(size):
    """The stand-in aircraft, climbing past the sun."""
    picture = Image.new("RGBA", size)
    draw = ImageDraw.Draw(picture)
    unit, x, y = size[1] * 0.30, size[0] * 0.5, size[1] * 0.70
    lean = math.radians(-24)

    def place(points):
        return [(x + unit * (a * math.cos(lean) - b * math.sin(lean)), y + unit * (a * math.sin(lean) + b * math.cos(lean))) for a, b in points]

    draw.polygon(place([(0, -1.0), (0.78, 0.48), (0.24, 0.40), (0, 0.62)]), fill=SHADE)
    draw.polygon(place([(0, -1.0), (-0.78, 0.48), (-0.24, 0.40), (0, 0.62)]), fill=PAPER)
    draw.polygon(place([(0.20, 0.05), (0.34, 0.62), (0.20, 0.44)]), fill=PAPER)
    draw.polygon(place([(-0.20, 0.05), (-0.34, 0.62), (-0.20, 0.44)]), fill=SHADE)
    return picture


def render(layer, size):
    large = layer((size[0] * SMOOTH, size[1] * SMOOTH))
    return large.resize(size, Image.LANCZOS)


def write_json(folder, body):
    folder.mkdir(parents=True, exist_ok=True)
    text = json.dumps(body | {"info": INFO}, indent=2, separators=(",", " : "))
    (folder / "Contents.json").write_text(text + "\n")


def image_set(folder, pictures):
    write_json(folder, {"images": [entry | {"filename": name} for name, entry, _ in pictures]})
    for name, _, picture in pictures:
        picture.save(folder / name, optimize=True)


def stack(name, sizes):
    layers = [("Front", dart), ("Middle", sun), ("Back", back)]
    write_json(BRAND / name, {"layers": [{"filename": f"{layer}.imagestacklayer"} for layer, _ in layers]})
    for layer, paint in layers:
        folder = BRAND / name / f"{layer}.imagestacklayer"
        write_json(folder, {})
        pictures = []
        for scale, size in sizes:
            entry = {"idiom": "tv"} | ({"scale": f"{scale}x"} if len(sizes) > 1 else {})
            pictures.append((f"{layer.lower()}@{scale}x.png", entry, render(paint, size)))
        image_set(folder / "Content.imageset", pictures)


def shelf(name, size):
    def paint(area):
        picture = back(area).convert("RGBA")
        for layer in (sun, dart):
            picture.alpha_composite(layer(area))
        return picture.convert("RGB")

    pictures = []
    for scale in (1, 2):
        picture = render(paint, (size[0] * scale, size[1] * scale))
        pictures.append((f"shelf@{scale}x.png", {"idiom": "tv", "scale": f"{scale}x"}, picture))
    image_set(BRAND / f"{name}.imageset", pictures)


def mac_icon():
    """One flat picture in the rounded square that a Mac expects, with its margin."""
    size = 1024
    picture = back((size, size)).convert("RGBA")
    for layer in (sun, dart):
        picture.alpha_composite(layer((size, size)))
    mask = Image.new("L", (size, size))
    ImageDraw.Draw(mask).rounded_rectangle([100, 100, size - 100, size - 100], radius=185, fill=255)
    picture.putalpha(mask)
    shutil.rmtree(MAC_CATALOG, ignore_errors=True)
    write_json(MAC_CATALOG, {})
    pictures = []
    for points in (16, 32, 128, 256, 512):
        for scale in (1, 2):
            entry = {"idiom": "mac", "scale": f"{scale}x", "size": f"{points}x{points}"}
            pictures.append((f"icon-{points}@{scale}x.png", entry, picture.resize((points * scale,) * 2, Image.LANCZOS)))
    image_set(MAC_CATALOG / "AppIcon.appiconset", pictures)


def main():
    mac_icon()
    shutil.rmtree(CATALOG, ignore_errors=True)
    write_json(CATALOG, {})
    parts = [
        ("App Icon - App Store.imagestack", "primary-app-icon", (1280, 768)),
        ("App Icon.imagestack", "primary-app-icon", (400, 240)),
        ("Top Shelf Image Wide.imageset", "top-shelf-image-wide", (2320, 720)),
        ("Top Shelf Image.imageset", "top-shelf-image", (1920, 720)),
    ]
    assets = [
        {"filename": name, "idiom": "tv", "role": role, "size": f"{size[0]}x{size[1]}"}
        for name, role, size in parts
    ]
    write_json(BRAND, {"assets": assets})
    stack(parts[0][0], [(1, parts[0][2])])
    stack(parts[1][0], [(1, (400, 240)), (2, (800, 480))])
    shelf("Top Shelf Image Wide", parts[2][2])
    shelf("Top Shelf Image", parts[3][2])


if __name__ == "__main__":
    main()
