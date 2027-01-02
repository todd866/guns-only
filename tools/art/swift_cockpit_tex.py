"""Enhance swift_cockpit_color.webp and swift_cockpit_detail.webp in place.

Preserves all existing instrument dials (x=0..1024, y=0..1024), attitude ball/compass
(x=1440..1860, y=0..820), and the placard.rs runtime stamp region (x=0..512, y=1024..1536).
Replaces duplicated console text with authentic trainer console labels and paints physically
differentiated material swatches (matte crackle paint, EPDM rubber, worn bare alloy, dark
gunmetal, Nomex flight-suit cloth, dark flight-glove leather, yellow/black hazard stripes,
canvas map pocket, ivory chart paper, and tinted lenses) in the unused bottom-right quadrant.
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

MODELS = Path(__file__).resolve().parents[2] / "core/assets/models"


def load_font(size):
    for candidate in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ):
        if Path(candidate).exists():
            return ImageFont.truetype(candidate, size)
    return ImageFont.load_default()


def main():
    color_path = MODELS / "swift_cockpit_color.webp"
    detail_path = MODELS / "swift_cockpit_detail.webp"
    col = np.asarray(Image.open(color_path).convert("RGBA")).copy()
    det = np.asarray(Image.open(detail_path).convert("RGBA")).copy()
    rng = np.random.default_rng(38)

    # 1. Fix duplicated dummy console panel titles in x=1080..1400, y=0..960.
    col_im = Image.fromarray(col, "RGBA")
    draw = ImageDraw.Draw(col_im)
    font = load_font(17)
    left_panels = [
        (1148, 44, "FLIGHT CTRL"),
        (1148, 148, "FUEL SYS"),
        (1148, 250, "TRIM / FLAP"),
        (1148, 353, "EXT LIGHTS"),
        (1148, 456, "OXYGEN"),
        (1148, 559, "ANTI-G"),
        (1148, 661, "UHF COMM"),
        (1148, 764, "INT LIGHTS"),
        (1148, 867, "ECS / DEFOG"),
    ]
    right_panels = [
        (1319, 44, "TACAN"),
        (1319, 148, "ENG / TEMP"),
        (1319, 250, "CIRCUITS"),
        (1319, 353, "ILS / NAV"),
        (1319, 456, "UHF AUX"),
        (1319, 559, "IFF / XPDR"),
        (1319, 661, "BREAKERS"),
        (1319, 764, "BATT / GEN"),
        (1319, 867, "CABIN PRESS"),
    ]
    for cx, cy, title in left_panels + right_panels:
        draw.rectangle([cx - 64, cy - 13, cx + 64, cy + 13], fill=(32, 35, 37, 200))
        draw.text((cx, cy), title, fill=(214, 212, 196, 200), font=font, anchor="mm")
    col = np.asarray(col_im).copy()

    # 2. Give existing metallic swatches real metalness in detail_map (alpha channel).
    # Existing swatch row y=900..948: x=304 is STEEL, x=352 is bright alloy, x=640 is chrome.
    det[900:948, 280:328, 3] = 224  # STEEL
    det[900:948, 328:376, 3] = 232  # bright alloy
    det[900:948, 616:664, 3] = 240  # polished metal

    # 3. Paint crisp physically differentiated material tiles in the unused region (x=1024..1984, y=1088..1344).
    # Each tile is 96x96 px, centred at (1072 + k*96, 1136) for row 0 and (1072 + k*96, 1232) for row 1.
    def paint_tile(col_idx, row_idx, rgb, rough, metal, grain=4, bump=5, ao=236):
        x0 = 1024 + col_idx * 96
        y0 = 1088 + row_idx * 96
        noise = rng.integers(-grain, grain + 1, size=(96, 96, 1))
        r_noise = rng.integers(-8, 9, size=(96, 96))
        patch = np.empty((96, 96, 4), dtype=np.uint8)
        patch[:, :, :3] = np.clip(np.array(rgb)[None, None, :] + noise, 0, 255)
        patch[:, :, 3] = np.clip(rough + r_noise, 16, 248) // 8 * 8
        col[y0 : y0 + 96, x0 : x0 + 96] = patch
        dp = np.empty((96, 96, 4), dtype=np.uint8)
        dp[:, :, 0] = np.clip(128 + rng.integers(-bump, bump + 1, size=(96, 96)), 0, 255)
        dp[:, :, 1] = np.clip(128 + rng.integers(-bump, bump + 1, size=(96, 96)), 0, 255)
        dp[:, :, 2] = ao
        dp[:, :, 3] = metal
        det[y0 : y0 + 96, x0 : x0 + 96] = dp

    # Row 0 (cy = 1136): core structural & surface finishes
    paint_tile(0, 0, (46, 50, 53), 208, 0, grain=5, bump=7)      # Crackle dark-grey cockpit paint
    paint_tile(1, 0, (24, 26, 28), 232, 0, grain=3, bump=6)      # Matte EPDM canopy rubber
    paint_tile(2, 0, (158, 160, 156), 72, 232, grain=4, bump=3)  # Worn bright brushed aluminum
    paint_tile(3, 0, (92, 96, 98), 112, 216, grain=4, bump=4)    # Brushed dark gunmetal / steel
    paint_tile(4, 0, (74, 82, 62), 224, 0, grain=6, bump=9)      # Olive Nomex flight-suit cloth
    paint_tile(5, 0, (42, 46, 40), 168, 0, grain=4, bump=6)      # Supple dark flight-glove leather
    paint_tile(6, 0, (108, 114, 116), 192, 24, grain=4, bump=5)  # Aircraft interior light-grey wall
    paint_tile(7, 0, (218, 212, 194), 192, 0, grain=3, bump=3)   # Folded sectional map paper / ivory
    paint_tile(8, 0, (22, 44, 48), 24, 184, grain=1, bump=1)     # Mirror / optical glass tint
    paint_tile(9, 0, (148, 32, 26), 88, 0, grain=2, bump=2)      # Crimson switch guard / gear knob

    # Row 1 (cy = 1232): diagonal yellow/black hazard stripes for ejection handles & canopy latch
    x0, y0 = 1024, 1184
    yy, xx = np.indices((96, 96))
    stripe = ((xx + yy) // 16) % 2 == 0
    haz = np.where(stripe[:, :, None], np.array([218, 168, 28, 176], np.uint8), np.array([24, 24, 26, 208], np.uint8))
    col[y0 : y0 + 96, x0 : x0 + 96] = haz
    det[y0 : y0 + 96, x0 : x0 + 96] = [128, 128, 236, 0]

    # Quantize color alpha to step 8 as in pack.py for compact lossless-alpha WebP.
    col[:, :, 3] = np.clip((col[:, :, 3].astype(int) + 4) // 8 * 8, 0, 255)
    Image.fromarray(col, "RGBA").save(color_path, "WEBP", quality=94, method=6, alpha_quality=100, exact=True)
    Image.fromarray(det, "RGBA").save(detail_path, "WEBP", lossless=True, exact=True, method=6)
    print(f"Wrote {color_path.name}: {color_path.stat().st_size/1e3:.1f} kB, {detail_path.name}: {detail_path.stat().st_size/1e3:.1f} kB")


if __name__ == "__main__":
    main()
