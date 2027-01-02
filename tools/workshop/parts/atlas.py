#!/usr/bin/env python3
"""Pillow + NumPy texture generator for workshop preview screens and PBR atlases.

Invoked by `tools/workshop/build.py` using the pyenv Python with Pillow & NumPy so
Blender's bundled Python never loads mismatched C extensions.
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

RECIPES_DEFAULTS: dict[str, tuple[str, float, float, float, float, str]] = {
    "paint_satin":    ("#5b6166", 0.44, 0.08,  320.0, 0.025, "satin"),
    "paint_crinkle":  ("#222529", 0.62, 0.05, 1600.0, 0.160, "crinkle"),
    "paint_gloss":    ("#3c5870", 0.18, 0.10,  180.0, 0.010, "gloss"),
    "metal_bare":     ("#9aa0a6", 0.34, 0.94,  650.0, 0.045, "brushed"),
    "metal_anodised": ("#3a4048", 0.36, 0.88,  520.0, 0.030, "brushed"),
    "metal_cast":     ("#686c70", 0.56, 0.85,  900.0, 0.110, "cast"),
    "metal_chrome":   ("#cfd4d8", 0.10, 0.98,  200.0, 0.008, "chrome"),
    "plastic_hard":   ("#32363b", 0.46, 0.00,  480.0, 0.035, "satin"),
    "plastic_soft":   ("#3d4147", 0.64, 0.00, 1250.0, 0.110, "grain"),
    "rubber":         ("#242629", 0.78, 0.00,  900.0, 0.085, "grain"),
    "rubber_grip":    ("#202226", 0.84, 0.00, 1400.0, 0.140, "grain"),
    "vinyl_coaming":  ("#373a40", 0.58, 0.00, 1100.0, 0.125, "grain"),
    "leather":        ("#5c3d28", 0.54, 0.00,  950.0, 0.130, "leather"),
    "cloth_seat":     ("#5a5f66", 0.88, 0.00, 1600.0, 0.180, "weave"),
    "cloth_suit":     ("#434e44", 0.85, 0.00, 1400.0, 0.140, "weave"),
    "webbing":        ("#8f826a", 0.86, 0.00, 1800.0, 0.200, "weave"),
    "carpet":         ("#343639", 0.94, 0.00, 2200.0, 0.260, "grain"),
    "foam":           ("#2c2e32", 0.90, 0.00, 1700.0, 0.200, "grain"),
    "wood":           ("#7a5230", 0.36, 0.00,  160.0, 0.060, "wood"),
    "lamp":           ("#d89020", 0.22, 0.00,    0.0, 0.000, "lamp"),
    "lettering":      ("#e8e4d8", 0.42, 0.00,    0.0, 0.000, "satin"),
    "decal":          ("#d8d4c8", 0.38, 0.00,  220.0, 0.015, "satin"),
    "placard":        ("#25282c", 0.45, 0.06,  320.0, 0.020, "satin"),
    "hazard":         ("#d8a418", 0.44, 0.04,  340.0, 0.030, "hazard"),
    "wire":           ("#30445c", 0.42, 0.00,  400.0, 0.025, "satin"),
    "hose":           ("#26282c", 0.72, 0.00,  750.0, 0.090, "grain"),
    "skin_glove":     ("#8c623d", 0.62, 0.00,  950.0, 0.140, "leather"),
}


def load_font(sz: int) -> ImageFont.FreeTypeFont | ImageFont.ImageFont:
    for p in ("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"):
        if Path(p).exists():
            return ImageFont.truetype(p, sz)
    return ImageFont.load_default()


def parse_recipe_srgb(name: str) -> tuple[str, tuple[int, int, int], float, float, float, float, str]:
    base, *rest = name.split(":", 1)
    base_key = base.split(".")[0]
    default_hex, rough, metal, _bscale, bstr, mode = RECIPES_DEFAULTS.get(base_key, RECIPES_DEFAULTS["paint_satin"])
    color_hex = default_hex
    wear = 0.18
    if rest:
        for tok in (t.strip() for t in rest[0].split(",") if t.strip()):
            if tok.startswith("#") and len(tok) in (4, 7):
                color_hex = tok
            else:
                try:
                    wear = max(0.0, min(1.0, float(tok)))
                except ValueError:
                    pass
    h = color_hex.lstrip("#")
    if len(h) == 3:
        h = "".join(c * 2 for c in h)
    rgb = (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16))
    return base_key, rgb, rough, metal, bstr, wear, mode


def generate_preview_screens(out_dir: Path) -> None:
    out_dir.mkdir(parents=True, exist_ok=True)

    def draw_round_dial(path: Path, title: str, labels: list[str], red_from: int = 999, minor_per: int = 4) -> None:
        s = 512
        img = Image.new("RGBA", (s, s), (15, 17, 20, 255))
        d = ImageDraw.Draw(img)
        cx = cy = s // 2
        r = int(s * 0.46)
        d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(20, 22, 26, 255), outline=(74, 78, 86, 255), width=4)
        # Subtle inner concentric track ring.
        r_trk = int(r * 0.78)
        d.ellipse((cx - r_trk, cy - r_trk, cx + r_trk, cy + r_trk), outline=(42, 46, 52, 255), width=2)
        n_major = len(labels) - 1
        total = n_major * minor_per
        for i in range(total + 1):
            ang = math.radians(-125.0 + 250.0 * i / max(1, total))
            sn, cs = math.sin(ang), -math.cos(ang)
            major = (i % minor_per == 0)
            r0 = r * (0.74 if major else 0.84)
            r1 = r * 0.94
            ink = (218, 52, 32, 255) if (i / max(1, minor_per)) >= red_from else (238, 234, 222, 255)
            d.line((cx + sn * r0, cy + cs * r0, cx + sn * r1, cy + cs * r1), fill=ink, width=7 if major else 3)
        f_num = load_font(40 if len(labels) <= 6 else 32)
        for k, txt in enumerate(labels):
            ang = math.radians(-125.0 + 250.0 * k / max(1, n_major))
            sn, cs = math.sin(ang), -math.cos(ang)
            rn = r * 0.58
            ink = (218, 52, 32, 255) if k >= red_from else (240, 236, 224, 255)
            d.text((cx + sn * rn, cy + cs * rn), txt, font=f_num, fill=ink, anchor="mm")
        d.text((cx, cy + int(r * 0.56)), title, font=load_font(26), fill=(198, 194, 182, 255), anchor="mm")
        if "MPH" in title:
            d.rectangle((cx - 76, cy + 38, cx + 76, cy + 78), fill=(12, 14, 16, 255), outline=(96, 100, 108, 255), width=2)
            d.text((cx, cy + 58), "148293", font=load_font(26), fill=(232, 228, 214, 255), anchor="mm")
        img.save(path)

    def draw_lcd(path: Path, text: str, sub: str = "", tint: tuple[int, int, int] = (92, 220, 152)) -> None:
        img = Image.new("RGBA", (384, 160), (14, 19, 17, 255))
        d = ImageDraw.Draw(img)
        d.rectangle((6, 6, 378, 154), outline=(44, 52, 48, 255), width=3)
        d.text((192, 64 if sub else 80), text, font=load_font(52), fill=(*tint, 255), anchor="mm")
        if sub:
            d.text((192, 126), sub, font=load_font(24), fill=(176, 210, 188, 255), anchor="mm")
        img.save(path)

    draw_round_dial(out_dir / "screen_main.png", "MPH", ["0", "20", "40", "60", "80", "100", "120"], minor_per=4)
    draw_round_dial(out_dir / "screen_left.png", "RPM x1000", ["0", "1", "2", "3", "4", "5"], red_from=4, minor_per=4)
    draw_round_dial(out_dir / "screen_right.png", "FUEL", ["E", "1/2", "F"], minor_per=4)
    draw_round_dial(out_dir / "screen_lower.png", "TEMP", ["C", "NORM", "H"], red_from=2, minor_per=4)
    draw_lcd(out_dir / "screen_upfront_l.png", "1 2 [3] 4 5 R", "4HI", tint=(236, 172, 56))
    draw_lcd(out_dir / "screen_upfront_r.png", "98.5 FM", "STEREO", tint=(92, 220, 152))


def generate_pbr_atlas(recipes: list[str], out_color: Path, out_detail: Path, out_uv: Path) -> None:
    SIZE = 2048
    n = max(1, len(recipes))
    grid = 1
    while grid * grid < n:
        grid += 1
    cell = SIZE // grid
    pad = max(4, cell // 32)

    col_arr = np.zeros((SIZE, SIZE, 4), dtype=np.uint8)
    det_arr = np.zeros((SIZE, SIZE, 4), dtype=np.uint8)
    col_arr[..., :3] = 56
    col_arr[..., 3] = 160
    det_arr[..., 0] = 128
    det_arr[..., 1] = 128
    det_arr[..., 2] = 236
    det_arr[..., 3] = 0

    rng = np.random.default_rng(42)
    uv_map: dict[str, list[float]] = {}

    for idx, rec in enumerate(recipes):
        r_i = idx // grid
        c_i = idx % grid
        x0, y0 = c_i * cell, r_i * cell
        x1, y1 = x0 + cell, y0 + cell
        h = y1 - y0
        w = x1 - x0

        base_key, rgb_t, rough, metal, bstr, wear, mode = parse_recipe_srgb(rec)
        rgb = np.array(rgb_t, dtype=np.float32)

        yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
        u = xx / max(1, w)
        v = yy / max(1, h)

        macro = (
            np.sin(u * math.tau * 2.0 + idx * 1.3) * np.cos(v * math.tau * 2.0 + idx * 0.7) * 0.5
            + np.sin((u + v) * math.tau * 3.0) * 0.3
            + np.cos((u - v * 1.5) * math.tau * 4.0) * 0.2
        )
        noise = rng.normal(0.0, 1.0, (h, w)).astype(np.float32)
        grain = (
            noise
            + np.roll(noise, 1, 0) + np.roll(noise, -1, 0)
            + np.roll(noise, 1, 1) + np.roll(noise, -1, 1)
        ) * 0.2

        height_map = np.zeros((h, w), dtype=np.float32)
        tone = 1.0 + macro * (0.05 + 0.06 * wear) + grain * (0.03 + 0.03 * wear)
        rough_map = np.full((h, w), rough, dtype=np.float32) + macro * 0.06 + grain * 0.03
        ao_map = np.full((h, w), 240.0 - 14.0 * wear, dtype=np.float32)

        if mode in ("grain", "leather", "crinkle"):
            pebble = np.sin(xx * 0.90 + grain * 1.7) * np.cos(yy * 0.90 - grain * 1.7)
            amp = 1.45 if mode == "crinkle" else (1.15 if mode == "leather" else 0.95)
            height_map = (pebble * 0.55 + grain * 0.45) * amp
            tone *= 1.0 + pebble * 0.04
            ao_map -= np.clip(-pebble, 0.0, 1.0) * 20.0
        elif mode == "weave":
            warp = np.sin(xx * 1.65)
            weft = np.sin(yy * 1.65 + (xx // 2) * 0.65)
            weave = warp * 0.5 + weft * 0.5
            height_map = weave * 1.2
            tone *= 1.0 + weave * 0.085
            ao_map -= np.clip(-weave, 0.0, 1.0) * 28.0
        elif mode == "brushed":
            streak = rng.normal(0.0, 1.0, (h, 1)).astype(np.float32)
            height_map = streak * 0.65 + grain * 0.2
            tone *= 1.0 + streak * 0.05
            rough_map += streak * 0.04
        elif mode == "wood":
            rings = np.sin((u * 9.0 + np.sin(v * 6.0) * 0.4) * math.tau)
            height_map = rings * 0.4
            tone *= 1.0 + rings * 0.11

        if mode == "hazard":
            stripes = (((u * 6.0 + v * 6.0) % 1.0) > 0.5).astype(np.float32)
            tile_rgb = np.zeros((h, w, 3), dtype=np.float32)
            for ch in range(3):
                tile_rgb[..., ch] = stripes * rgb[ch] + (1.0 - stripes) * 22.0
            rgb_img = np.clip(tile_rgb * tone[..., None], 0, 255).astype(np.uint8)
        else:
            rgb_img = np.clip(rgb[None, None, :] * tone[..., None], 0, 255).astype(np.uint8)

        gx = (np.roll(height_map, -1, 1) - np.roll(height_map, 1, 1)) * 0.5
        gy = (np.roll(height_map, -1, 0) - np.roll(height_map, 1, 0)) * 0.5
        strength = min(1.8, max(0.0, bstr * 9.5))
        nx = np.clip(128.0 - gx * strength * 42.0, 16, 240).astype(np.uint8)
        ny = np.clip(128.0 - gy * strength * 42.0, 16, 240).astype(np.uint8)

        col_arr[y0:y1, x0:x1, :3] = rgb_img
        col_arr[y0:y1, x0:x1, 3] = np.clip(rough_map * 255.0, 12, 252).astype(np.uint8)
        det_arr[y0:y1, x0:x1, 0] = nx
        det_arr[y0:y1, x0:x1, 1] = ny
        det_arr[y0:y1, x0:x1, 2] = np.clip(ao_map, 32, 255).astype(np.uint8)
        det_arr[y0:y1, x0:x1, 3] = int(round(metal * 255.0))

        uv_map[rec] = [
            (x0 + pad) / SIZE,
            (y0 + pad) / SIZE,
            (x1 - pad) / SIZE,
            (y1 - pad) / SIZE,
        ]

    # Quantize roughness alpha to step 8 & detail normals to step 8 (matching pack.py & cub.py for compact WebP).
    col_arr[..., 3] = np.clip((col_arr[..., 3].astype(int) + 4) // 8 * 8, 0, 255).astype(np.uint8)
    det_arr[..., 0] = np.clip((det_arr[..., 0].astype(int) + 4) // 8 * 8, 16, 240).astype(np.uint8)
    det_arr[..., 1] = np.clip((det_arr[..., 1].astype(int) + 4) // 8 * 8, 16, 240).astype(np.uint8)
    det_arr[..., 2] = np.clip((det_arr[..., 2].astype(int) + 4) // 8 * 8, 32, 255).astype(np.uint8)
    det_arr[..., 3] = np.clip((det_arr[..., 3].astype(int) + 8) // 16 * 16, 0, 255).astype(np.uint8)
    Image.fromarray(col_arr, "RGBA").save(out_color, "WEBP", quality=93, method=6, alpha_quality=100, exact=True)
    Image.fromarray(det_arr, "RGBA").save(out_detail, "WEBP", lossless=True, exact=True, method=6)
    out_uv.write_text(json.dumps(uv_map))


def main() -> int:
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p1 = sub.add_parser("preview-screens")
    p1.add_argument("out_dir", type=Path)
    p2 = sub.add_parser("pbr-atlas")
    p2.add_argument("recipes_json", type=Path)
    p2.add_argument("out_color", type=Path)
    p2.add_argument("out_detail", type=Path)
    p2.add_argument("out_uv", type=Path)
    args = ap.parse_args()
    if args.cmd == "preview-screens":
        generate_preview_screens(args.out_dir)
    else:
        recipes = json.loads(args.recipes_json.read_text())
        generate_pbr_atlas(recipes, args.out_color, args.out_detail, args.out_uv)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
