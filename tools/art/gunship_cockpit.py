#!/usr/bin/env python3
"""High-detail enclosed tandem attack helicopter cockpit (rear pilot and front CPG stations).

Writes:
  core/assets/models/gunship_cockpit.glb
  core/assets/models/gunship_cockpit_color.webp
  core/assets/models/gunship_cockpit_detail.webp

Coordinates in this script are aircraft cockpit body axes (metres: +X right, +Y up, +Z forward)
relative to the rear pilot eye `loc_eye = (0.0, 0.79, 1.47)`.
Front CPG eye is at `(0.0, -0.42, 1.51)` relative to `loc_eye`.

Run with NumPy and Pillow (`uv run --with numpy --with pillow python3 tools/art/gunship_cockpit.py`).
Built-in checks enforce:
  1. Every lettered plate has <= 5% U/V pixel-per-metre difference and >= 1,500 px/m when within 0.8 m of an eye.
  2. 2,000-ray watertight and front-facing shell check from both seats.
  3. Triangle count <= 30,000.
  4. Window pixel share does not drop by more than 1 percentage point from baseline.
"""
import json
import math
import struct
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "core/assets/models"
TEX = 2048
REACH = 4.0

REAR_EYE = np.array([0.0, 0.0, 0.0])
FRONT_EYE = np.array([0.0, -0.42, 1.51])

# Baseline window shares (measured on R3 at 640x360, fov_y=79, pitch=-9):
BASELINE_WINDOW = {
    "rear_pilot_16x9": 59.13,
    "rear_pilot_split": 48.94,
    "front_cpg_16x9": 65.13,
    "front_cpg_split": 54.55,
}


# ---------------------------------------------------------------------------
# 1. Atlas layout & generation (2048x2048 RGBA color + detail)
#    Band 1 (y=0..256,    v=0.000..0.125): 16 non-backlit PBR swatches
#    Band 2 (y=264..1528, v=0.129..0.746): ALL backlit instrument/console plates
#    Band 3 (y=1536..2048,v=0.750..1.000): non-backlit surfaces (glare shield, kneeboard, data plate, walls, floor)
# ---------------------------------------------------------------------------

SWATCH_NAMES = [
    "charcoal", "panel_slate", "panel_warm", "olive",
    "enamel", "rubber", "worn_metal", "gunmetal",
    "suit", "glove", "seat_cloth", "webbing",
    "hazard", "red_cap", "amber_cap", "mirror",
]
# Base RGBA (roughness in A) and detail (normal neutral 128,128, AO, metallic)
SWATCH_SPEC = {
    "charcoal":    ((35, 39, 43, 184), 240, 24),
    "panel_slate": ((50, 55, 61, 168), 242, 42),
    "panel_warm":  ((44, 46, 42, 178), 238, 30),
    "olive":       ((58, 66, 53, 174), 240, 28),
    "enamel":      ((25, 28, 32, 152), 242, 34),
    "rubber":      ((26, 27, 29, 232), 236, 0),
    "worn_metal":  ((154, 158, 154, 92), 248, 212),
    "gunmetal":    ((82, 86, 92, 108), 244, 190),
    "suit":        ((64, 76, 58, 220), 234, 0),
    "glove":       ((48, 56, 46, 200), 236, 0),
    "seat_cloth":  ((40, 43, 42, 224), 230, 0),
    "webbing":     ((98, 94, 74, 216), 236, 0),
    "hazard":      ((216, 174, 30, 144), 244, 12),
    "red_cap":     ((186, 36, 30, 68), 248, 10),
    "amber_cap":   ((218, 148, 26, 74), 248, 10),
    "mirror":      ((158, 174, 186, 16), 252, 248),
}

# Atlas regions: (x, y, w, h) — verified non-overlapping at build time.
# Every lettered plate's (w, h) is derived from its 3D physical size at >= 1,800 px/m.
REGIONS = {
    # --- Band 2: Backlit plates (y = 272..1480, v in [0.133, 0.723]) ---
    "dial_att":      (16,   272, 176, 176),   # 0.066 m dia -> 2667 px/m
    "dial_ias":      (208,  272, 176, 176),   # 0.056 m dia -> 3143 px/m
    "dial_alt":      (400,  272, 176, 176),   # 0.056 m dia -> 3143 px/m
    "compass_face":  (592,  272, 92,  56),    # 0.036 x 0.022 m -> 2556 x 2545 px/m
    "eyebrow_l":     (700,  272, 520, 112),   # rear 0.260 x 0.056 m (2000 px/m), front 0.232 x 0.050 m (2240 px/m)
    "eyebrow_r":     (1236, 272, 500, 112),   # rear 0.250 x 0.056 m (2000 px/m), front 0.223 x 0.050 m (2240 px/m)
    "breakers":      (1752, 272, 280, 164),   # 0.156 x 0.092 m -> 1795 x 1783 px/m
    "keypad":        (16,   464, 268, 310),   # rear 0.128 x 0.148 m (2094 px/m), front 0.120 x 0.138 m (2233 px/m)
    "con_l0":        (300,  464, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "con_l1":        (604,  464, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "con_l2":        (908,  464, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "con_l3":        (1212, 464, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "lower_aux_l":   (1516, 464, 288, 164),   # 0.156 x 0.089 m -> 1846 x 1843 px/m
    "lower_aux_r":   (1516, 644, 288, 130),   # 0.156 x 0.070 m -> 1846 x 1857 px/m
    "con_r0":        (16,   796, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "con_r1":        (320,  796, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "con_r2":        (624,  796, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "con_r3":        (928,  796, 288, 310),   # 0.156 x 0.168 m -> 1846 x 1845 px/m
    "center_limits": (1232, 796, 280, 96),    # 0.140 x 0.048 m -> 2000 x 2000 px/m
    "front_aux":     (1232, 912, 280, 128),   # 0.140 x 0.064 m -> 2000 x 2000 px/m

    # --- Band 3: Non-backlit surface textures (y = 1544..2036, v in [0.754, 0.994]) ---
    "glare_shield":  (16,   1544, 620, 240),  # padded cover with stitched seam & hand-rest scuffs
    "panel_plates":  (16,   1800, 620, 232),  # subtle multi-tone fitted metal sheet with wear
    "kneeboard":     (652,  1544, 280, 368),  # 0.140 x 0.184 m -> 2000 x 2000 px/m
    "data_plate":    (948,  1544, 240, 128),  # 0.120 x 0.064 m -> 2000 x 2000 px/m
    "console_skirt": (948,  1688, 360, 344),  # bolted access-panel skirt with rivets & scuffs
    "sidewall":      (1324, 1544, 348, 244),  # quilted acoustic lining & structural ribs
    "bulkhead":      (1684, 1544, 348, 244),  # aft/inter-cockpit padded bulkhead
    "floor_tread":   (1324, 1800, 348, 232),  # worn diamond anti-skid floor pan
    "map_case":      (1684, 1800, 348, 232),  # stitched canvas/leather map pocket
}

# Console switch/knob layout normalized coordinates inside each 288x310 console panel:
# 2 rows of 3 controls -> (u_frac, v_frac) where (0,0) is top-left (forward-left)
CONSOLE_KNOB_GRID = [
    (0.20, 0.34), (0.50, 0.34), (0.80, 0.34),
    (0.20, 0.72), (0.50, 0.72), (0.80, 0.72),
]

CONSOLE_SPECS = {
    "con_l0": ("START / FUEL", [
        ("ENG 1", "toggle"), ("ENG 2", "toggle"), ("APU", "toggle"),
        ("XFEED", "knob"),   ("IGN", "knob"),     ("RTR BRK", "toggle"),
    ]),
    "con_l1": ("LIGHTING", [
        ("FLOOD", "knob"), ("INST", "knob"), ("CONS", "knob"),
        ("NVG", "toggle"), ("FORM", "knob"), ("TEST", "toggle"),
    ]),
    "con_l2": ("COMM / ICS", [
        ("VHF", "knob"),   ("UHF", "knob"),  ("FM 1", "knob"),
        ("FM 2", "knob"),  ("ICS", "knob"),  ("GUARD", "toggle"),
    ]),
    "con_l3": ("SIGHT / NAV", [
        ("FLIR", "toggle"), ("SYMB", "knob"), ("BRT", "knob"),
        ("CONT", "knob"),   ("MODE", "knob"), ("ZERO", "toggle"),
    ]),
    "con_r0": ("EXT LIGHTS", [
        ("ANTI-C", "toggle"), ("POS", "toggle"),  ("LDG", "toggle"),
        ("SRCH", "toggle"),   ("STROBE", "toggle"), ("DIM", "knob"),
    ]),
    "con_r1": ("AIR / DEFOG", [
        ("BLEED", "toggle"), ("HEAT", "knob"), ("DEFOG", "knob"),
        ("VENT", "knob"),    ("TEMP", "knob"), ("FAN", "toggle"),
    ]),
    "con_r2": ("TRIM / STAB", [
        ("PITCH", "toggle"), ("ROLL", "toggle"), ("YAW", "toggle"),
        ("COLL", "toggle"),  ("HOLD", "toggle"), ("TRIM", "knob"),
    ]),
    "con_r3": ("ELEC / HYD", [
        ("GEN 1", "toggle"), ("GEN 2", "toggle"), ("BATT", "toggle"),
        ("HYD 1", "toggle"), ("HYD 2", "toggle"), ("UTIL", "toggle"),
    ]),
}

# Breaker 2x6 grid normalized coordinates inside 280x164 breaker panel
# Studs sit slightly lower in each row so crisp labels sit cleanly ABOVE each protruding breaker!
BREAKER_GRID = [
    (0.115 + c * 0.154, 0.43 if r == 0 else 0.83)
    for r in range(2) for c in range(6)
]
BREAKER_LABELS = [
    "FLT 1", "FLT 2", "HYD 1", "HYD 2", "BUS 1", "BUS 2",
    "NAV",   "COMM",  "ENG 1", "ENG 2", "FUEL",  "LGT",
]


def _font(size):
    for cand in (
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ):
        if Path(cand).exists():
            return ImageFont.truetype(cand, size)
    try:
        return ImageFont.load_default(size)
    except TypeError:
        return ImageFont.load_default()


def swatch_uv(name):
    i = SWATCH_NAMES.index(name)
    col, row = i % 8, i // 8
    x0, y0 = col * 256 + 14, row * 128 + 14
    x1, y1 = col * 256 + 242, row * 128 + 114
    return (x0 / TEX, y0 / TEX, x1 / TEX, y1 / TEX)


def region_uv(name, pad=2):
    x, y, w, h = REGIONS[name]
    return ((x + pad) / TEX, (y + pad) / TEX, (x + w - pad) / TEX, (y + h - pad) / TEX)


def check_region_overlaps():
    items = list(REGIONS.items())
    for i in range(len(items)):
        n1, (x1, y1, w1, h1) = items[i]
        assert 0 <= x1 and x1 + w1 <= TEX and 256 <= y1 and y1 + h1 <= TEX, f"region {n1} out of bounds"
        for j in range(i + 1, len(items)):
            n2, (x2, y2, w2, h2) = items[j]
            if not (x1 + w1 <= x2 or x2 + w2 <= x1 or y1 + h1 <= y2 or y2 + h2 <= y1):
                raise AssertionError(f"Atlas regions overlap: {n1} and {n2}")


def _new_panel(w, h, bg=(28, 31, 35, 178), det_bg=(128, 128, 240, 20)):
    c = Image.new("RGBA", (w, h), bg)
    det = Image.new("RGBA", (w, h), det_bg)
    return c, ImageDraw.Draw(c), det, ImageDraw.Draw(det)


def paint_atlas():
    check_region_overlaps()
    rng = np.random.default_rng(6404)
    color = np.zeros((TEX, TEX, 4), dtype=np.uint8)
    color[:, :] = [35, 39, 43, 184]
    detail = np.zeros((TEX, TEX, 4), dtype=np.uint8)
    detail[:, :] = [128, 128, 240, 18]

    # --- Band 1 (y=0..256): 16 PBR Swatches (256x128 each) ---
    for i, name in enumerate(SWATCH_NAMES):
        col, row = i % 8, i // 8
        x0, y0 = col * 256, row * 128
        base, ao, met = SWATCH_SPEC[name]
        patch = np.empty((128, 256, 4), dtype=np.float32)
        patch[:] = base
        det = np.empty((128, 256, 4), dtype=np.float32)
        det[:] = [128, 128, ao, met]
        yy, xx = np.mgrid[0:128, 0:256]
        noise = rng.normal(0, 1.0, (128, 256))

        if name == "hazard":
            stripe = ((xx + yy) // 16) % 2 == 0
            patch[stripe, :3] = [218, 176, 30]
            patch[~stripe, :3] = [24, 25, 26]
            patch[:, :, :3] += noise[:, :, None] * 2.5
        elif name in ("suit", "seat_cloth", "webbing"):
            weave = np.sin((xx + yy) * 0.65) * 0.6 + np.sin((xx - yy) * 0.65) * 0.4
            if name == "seat_cloth":
                quilt = np.abs(np.sin((xx + yy) * 0.11)) * np.abs(np.sin((xx - yy) * 0.11))
                patch[:, :, :3] += (quilt[:, :, None] - 0.5) * 11.0
                det[:, :, 2] = np.clip(ao - (1.0 - quilt) * 34.0, 150, 255)
            patch[:, :, :3] += weave[:, :, None] * 3.5 + noise[:, :, None] * 2.0
            det[:, :, 0] += weave * 10.0
            det[:, :, 1] -= weave * 10.0
        elif name in ("worn_metal", "gunmetal"):
            streak = rng.normal(0, 1.0, (128, 1)) * 4.5 + noise * 2.0
            patch[:, :, :3] += streak[:, :, None]
            det[:, :, 1] += np.gradient(streak, axis=0) * 3.0
        elif name in ("charcoal", "panel_slate", "panel_warm"):
            # Subtle anodized grain + gentle tonal mottling so no surface looks flat plastic
            mottle = np.sin(xx * 0.045) * np.cos(yy * 0.06) * 3.2
            patch[:, :, :3] += mottle[:, :, None] + noise[:, :, None] * 2.8
            det[:, :, 0] += noise * 5.0
            det[:, :, 1] += rng.normal(0, 5.0, (128, 256))
        elif name == "mirror":
            pass
        else:
            patch[:, :, :3] += noise[:, :, None] * 2.4
            det[:, :, 0] += noise * 4.5
            det[:, :, 1] += rng.normal(0, 4.5, (128, 256))

        color[y0:y0 + 128, x0:x0 + 256] = np.clip(patch, 0, 255).astype(np.uint8)
        detail[y0:y0 + 128, x0:x0 + 256] = np.clip(det, 0, 255).astype(np.uint8)

    img = Image.fromarray(color, "RGBA")
    det_img = Image.fromarray(detail, "RGBA")

    def paste_region(name, pc, pd):
        x, y, w, h = REGIONS[name]
        assert pc.size == (w, h) and pd.size == (w, h), f"{name} size mismatch"
        img.paste(pc, (x, y))
        det_img.paste(pd, (x, y))

    # --- Standby Dials (each drawn in its own clipped canvas!) ---
    def draw_dial_base(key):
        _, _, w, h = REGIONS[key]
        pc, d, pd, dd = _new_panel(w, h, bg=(18, 20, 22, 160), det_bg=(128, 128, 220, 12))
        cx, cy, r = w / 2, h / 2, w / 2 - 4
        d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(14, 16, 18, 128), outline=(92, 96, 98, 120), width=3)
        dd.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(128, 128, 210, 8))
        return pc, d, pd, dd, cx, cy, r

    # 1. Standby Attitude
    pc, d, pd, dd, cx, cy, r = draw_dial_base("dial_att")
    ri = r - 6
    d.pieslice((cx - ri, cy - ri, cx + ri, cy + ri), 180, 360, fill=(32, 86, 140, 130))
    d.pieslice((cx - ri, cy - ri, cx + ri, cy + ri), 0, 180, fill=(92, 60, 36, 130))
    d.line((cx - ri, cy, cx + ri, cy), fill=(238, 240, 232, 150), width=3)
    for dy, span in ((-30, 24), (-15, 14), (15, 14), (30, 24)):
        d.line((cx - span, cy + dy, cx + span, cy + dy), fill=(230, 232, 224, 150), width=2)
    for deg_a in (-60, -45, -30, -20, -10, 0, 10, 20, 30, 45, 60):
        a = math.radians(deg_a - 90)
        r0 = ri - (11 if deg_a % 30 == 0 else 6)
        d.line((cx + r0 * math.cos(a), cy + r0 * math.sin(a), cx + ri * math.cos(a), cy + ri * math.sin(a)),
               fill=(232, 234, 226, 150), width=2)
    d.line((cx - 36, cy, cx - 12, cy), fill=(238, 170, 38, 140), width=4)
    d.line((cx + 12, cy, cx + 36, cy), fill=(238, 170, 38, 140), width=4)
    d.ellipse((cx - 5, cy - 5, cx + 5, cy + 5), fill=(238, 170, 38, 140))
    paste_region("dial_att", pc, pd)

    # 2. Standby Airspeed
    pc, d, pd, dd, cx, cy, r = draw_dial_base("dial_ias")
    f_num = _font(18)
    f_lbl = _font(12)
    for kt in range(0, 201, 10):
        a = math.radians(-90 + kt * 1.6)
        major = kt % 20 == 0
        r0 = r - (20 if major else 13)
        d.line((cx + r0 * math.cos(a), cy + r0 * math.sin(a), cx + (r - 5) * math.cos(a), cy + (r - 5) * math.sin(a)),
               fill=(234, 236, 226, 150), width=3 if major else 2)
        if kt % 40 == 0 and kt > 0:
            d.text((cx + (r - 36) * math.cos(a), cy + (r - 36) * math.sin(a)), str(kt), font=f_num,
                   fill=(236, 238, 228, 150), anchor="mm")
    a_vne = math.radians(-90 + 150 * 1.6)
    d.line((cx + (r - 24) * math.cos(a_vne), cy + (r - 24) * math.sin(a_vne),
            cx + (r - 4) * math.cos(a_vne), cy + (r - 4) * math.sin(a_vne)), fill=(215, 42, 34, 150), width=4)
    d.text((cx, cy - 20), "IAS", font=f_lbl, fill=(220, 224, 214, 150), anchor="mm")
    d.text((cx, cy + 24), "KNOTS", font=f_lbl, fill=(220, 224, 214, 150), anchor="mm")
    a_n = math.radians(-90 + 100 * 1.6)
    d.line((cx - 14 * math.cos(a_n), cy - 14 * math.sin(a_n), cx + (r - 15) * math.cos(a_n), cy + (r - 15) * math.sin(a_n)),
           fill=(240, 240, 232, 150), width=4)
    d.ellipse((cx - 8, cy - 8, cx + 8, cy + 8), fill=(62, 66, 70, 130))
    paste_region("dial_ias", pc, pd)

    # 3. Standby Altimeter
    pc, d, pd, dd, cx, cy, r = draw_dial_base("dial_alt")
    for k in range(50):
        a = math.radians(-90 + k * 7.2)
        major = k % 5 == 0
        r0 = r - (20 if major else 12)
        d.line((cx + r0 * math.cos(a), cy + r0 * math.sin(a), cx + (r - 5) * math.cos(a), cy + (r - 5) * math.sin(a)),
               fill=(234, 236, 226, 150), width=3 if major else 1)
    for k in range(10):
        a = math.radians(-90 + k * 36)
        d.text((cx + (r - 34) * math.cos(a), cy + (r - 34) * math.sin(a)), str(k), font=f_num,
               fill=(236, 238, 228, 150), anchor="mm")
    d.rectangle((cx + 14, cy - 10, cx + 50, cy + 10), fill=(26, 28, 30, 150), outline=(146, 150, 144, 150))
    d.text((cx + 32, cy), "2992", font=_font(11), fill=(228, 230, 218, 150), anchor="mm")
    d.text((cx, cy - 20), "ALT", font=f_lbl, fill=(220, 224, 214, 150), anchor="mm")
    a_h = math.radians(-90 + 42)
    d.line((cx, cy, cx + (r - 16) * math.cos(a_h), cy + (r - 16) * math.sin(a_h)), fill=(240, 240, 232, 150), width=4)
    d.ellipse((cx - 8, cy - 8, cx + 8, cy + 8), fill=(62, 66, 70, 130))
    paste_region("dial_alt", pc, pd)

    # 4. Standby Wet Compass Card Face (92x56)
    pc, d, pd, dd = _new_panel(92, 56, bg=(12, 14, 16, 110), det_bg=(128, 128, 220, 8))
    d.rectangle((2, 2, 89, 53), outline=(66, 70, 74, 160), width=2)
    d.line((6, 36, 85, 36), fill=(195, 200, 190, 150), width=1)
    for tx in range(10, 84, 8):
        th = 10 if (tx - 10) % 16 == 0 else 5
        d.line((tx, 36, tx, 36 - th), fill=(228, 232, 222, 150), width=2)
    d.text((20, 18), "33", font=_font(14), fill=(232, 236, 224, 150), anchor="mm")
    d.text((46, 18), "N", font=_font(16), fill=(242, 244, 234, 150), anchor="mm")
    d.text((72, 18), "03", font=_font(14), fill=(232, 236, 224, 150), anchor="mm")
    # Vertical white lubber line down center
    d.line((46, 4, 46, 51), fill=(236, 202, 56, 150), width=2)
    paste_region("compass_face", pc, pd)

    # 5. Eyebrow Left (520x112 — exact 4.64:1 aspect ratio, 100% clipped inside canvas!)
    w, h = REGIONS["eyebrow_l"][2], REGIONS["eyebrow_l"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(26, 29, 32, 178), det_bg=(128, 128, 236, 16))
    d.rectangle((1, 1, w - 2, h - 2), outline=(68, 72, 76, 160), width=2)
    # Left section (x=10..158): Master Warn / Master Caution buttons
    d.rounded_rectangle((12, 10, 152, 52), 5, fill=(148, 26, 22, 110), outline=(92, 96, 100, 150), width=2)
    d.text((82, 31), "MASTER WARN", font=_font(14), fill=(250, 220, 210, 130), anchor="mm")
    d.rounded_rectangle((12, 60, 152, 102), 5, fill=(162, 112, 20, 115), outline=(92, 96, 100, 150), width=2)
    d.text((82, 81), "MASTER CAUT", font=_font(14), fill=(252, 236, 172, 130), anchor="mm")
    # Right section (x=168..510): Hazard-framed Fire Handle bay (clipped cleanly to sub-image!)
    bay_w, bay_h = 342, 98
    bay = Image.new("RGBA", (bay_w, bay_h), (24, 25, 27, 175))
    bd = ImageDraw.Draw(bay)
    for k in range(-bay_h, bay_w + bay_h, 20):
        bd.line((k, 0, k - bay_h, bay_h), fill=(216, 172, 28, 150), width=9)
    bd.rectangle((8, 10, bay_w - 8, bay_h - 8), fill=(22, 24, 27, 180), outline=(88, 92, 96, 150), width=2)
    # Three evenly spaced fire handle bays aligned with 3D handles!
    # Centers at u_frac = 0.452, 0.654, 0.856 of 520px -> local bay x = 67, 172, 277
    for idx, lbl in enumerate(("ENG 1\nFIRE", "APU\nFIRE", "ENG 2\nFIRE")):
        bx = 67 + idx * 105
        bd.rounded_rectangle((bx - 42, 16, bx + 42, 72), 4, fill=(138, 24, 20, 105), outline=(216, 172, 28, 150), width=2)
        bd.text((bx, 44), lbl, font=_font(13), fill=(250, 236, 228, 130), anchor="mm", align="center")
        bd.text((bx, 81), "PULL", font=_font(10), fill=(228, 190, 44, 150), anchor="mm")
    pc.paste(bay, (168, 7))
    paste_region("eyebrow_l", pc, pd)

    # 6. Eyebrow Right (500x112 — exact 4.46:1 aspect ratio, 100% clipped inside canvas!)
    w, h = REGIONS["eyebrow_r"][2], REGIONS["eyebrow_r"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(216, 172, 28, 150), det_bg=(128, 128, 236, 16))
    for k in range(-h, w + h, 22):
        d.line((k, 0, k - h, h), fill=(24, 25, 27, 175), width=10)
    d.rectangle((10, 10, w - 10, h - 10), fill=(26, 29, 33, 178), outline=(92, 96, 100, 150), width=2)
    d.text((w / 2, 23), "STORES / EMER JETTISON", font=_font(15), fill=(238, 208, 66, 150), anchor="mm")
    for idx, lbl in enumerate(("L OUT", "L IN", "R IN", "R OUT")):
        bx = 34 + idx * 112
        d.rounded_rectangle((bx, 38, bx + 96, 68), 4, fill=(40, 44, 49, 170), outline=(146, 150, 146, 150), width=2)
        d.text((bx + 48, 53), lbl, font=_font(13), fill=(228, 230, 222, 150), anchor="mm")
    d.rounded_rectangle((174, 74, 326, 96), 4, fill=(148, 30, 24, 120), outline=(228, 188, 42, 150), width=2)
    d.text((250, 85), "JETT", font=_font(14), fill=(248, 238, 228, 140), anchor="mm")
    paste_region("eyebrow_r", pc, pd)

    # 7. Circuit Breaker Panel (280x164 — 2 rows of 6 labelled push-pull breakers!)
    w, h = REGIONS["breakers"][2], REGIONS["breakers"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(36, 40, 44, 174), det_bg=(128, 128, 236, 24))
    d.rectangle((2, 2, w - 3, h - 3), outline=(76, 80, 86, 160), width=2)
    d.text((w / 2, 14), "CIRCUIT BREAKERS", font=_font(13), fill=(226, 228, 218, 155), anchor="mm")
    d.line((14, 25, w - 14, 25), fill=(116, 120, 118, 160), width=1)
    d.line((14, 93, w - 14, 93), fill=(86, 90, 92, 160), width=1)
    for (uf, vf), lbl in zip(BREAKER_GRID, BREAKER_LABELS):
        bx, by = uf * w, vf * h
        d.text((bx, by - 22), lbl, font=_font(10), fill=(230, 234, 224, 155), anchor="mm")
        d.ellipse((bx - 10, by - 10, bx + 10, by + 10), fill=(18, 20, 22, 180), outline=(140, 144, 140, 140), width=2)
        dd.ellipse((bx - 10, by - 10, bx + 10, by + 10), fill=(128, 128, 168, 20))
    paste_region("breakers", pc, pd)

    # 8. Keyboard Unit (268x310 — true proportions, square-ish crisp keys, zero clipping!)
    w, h = REGIONS["keypad"][2], REGIONS["keypad"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(26, 29, 33, 174), det_bg=(128, 128, 236, 18))
    d.rectangle((2, 2, w - 3, h - 3), outline=(72, 76, 82, 150), width=3)
    # Green LED scratchpad bar at top
    d.rounded_rectangle((12, 12, w - 12, 50), 4, fill=(8, 30, 16, 120), outline=(66, 74, 70, 150), width=2)
    d.text((20, 31), "WPT 01  N61 15  W149", font=_font(14), fill=(92, 238, 128, 110), anchor="lm")
    keys_rows = [
        ["A", "B", "C", "D", "E", "F", "1", "2", "3"],
        ["G", "H", "I", "J", "K", "L", "4", "5", "6"],
        ["M", "N", "O", "P", "Q", "R", "7", "8", "9"],
        ["S", "T", "U", "V", "W", "X", ".", "0", "-"],
        ["Y", "Z", "/", "BKS", "SPC", "CLR", "WPT", "FRQ", "ENT"],
    ]
    kw, kh = 24, 34
    step_x, step_y = 27, 46
    for r_i, row_k in enumerate(keys_rows):
        for c_i, cap in enumerate(row_k):
            kx = 13 + c_i * step_x
            ky = 66 + r_i * step_y
            fill_k = (38, 48, 42, 168) if cap == "ENT" else (34, 38, 42, 172)
            d.rounded_rectangle((kx, ky, kx + kw, ky + kh), 3, fill=fill_k, outline=(104, 108, 112, 150), width=1)
            dd.rounded_rectangle((kx, ky, kx + kw, ky + kh), 3, fill=(138, 118, 248, 12), outline=(100, 100, 188, 16))
            d.text((kx + kw / 2, ky + kh / 2), cap, font=_font(9 if len(cap) > 1 else 12),
                   fill=(232, 236, 224, 155), anchor="mm")
    paste_region("keypad", pc, pd)

    # 9. Eight Individual Console Panels (each 288x310 -> exact 1846 x 1845 px/m!)
    for idx_c, (key, (title, items)) in enumerate(CONSOLE_SPECS.items()):
        w, h = REGIONS[key][2], REGIONS[key][3]
        # Subtle tone variation from plate to plate so no console looks uniform!
        tone_shift = ((idx_c % 3) - 1) * 5
        bg = (31 + tone_shift, 35 + tone_shift, 39 + tone_shift, 176)
        pc, d, pd, dd = _new_panel(w, h, bg=bg, det_bg=(128, 128, 236, 22))
        # Subtle recessed perimeter seam + light edge bevel
        d.rectangle((2, 2, w - 3, h - 3), outline=(74, 78, 84, 160), width=2)
        dd.rectangle((2, 2, w - 3, h - 3), outline=(102, 102, 180, 34), width=3)
        # Subtle title divider bar
        d.rectangle((14, 12, w - 14, 42), fill=(24, 27, 30, 180), outline=(88, 92, 96, 155), width=1)
        d.text((w / 2, 27), title, font=_font(16), fill=(232, 236, 224, 155), anchor="mm")
        # Horizontal bus divider line between top & bottom control rows
        d.line((18, 168, w - 18, 168), fill=(84, 88, 92, 160), width=2)
        for (uf, vf), (lbl, kind) in zip(CONSOLE_KNOB_GRID, items):
            ix, iy = uf * w, vf * h
            if kind == "knob":
                # Tick arc around rotary knob (centered at exact 3D knob base!)
                for a_deg in range(-135, 136, 45):
                    a = math.radians(a_deg - 90)
                    d.line((ix + 21 * math.cos(a), iy + 21 * math.sin(a),
                            ix + 28 * math.cos(a), iy + 28 * math.sin(a)),
                           fill=(218, 222, 212, 155), width=2)
                d.ellipse((ix - 18, iy - 18, ix + 18, iy + 18), fill=(18, 20, 22, 180), outline=(124, 128, 126, 145), width=2)
                dd.ellipse((ix - 18, iy - 18, ix + 18, iy + 18), fill=(128, 128, 175, 22))
            else:
                # Toggle switch bushing + ON/OFF marks
                d.ellipse((ix - 14, iy - 14, ix + 14, iy + 14), fill=(20, 22, 24, 180), outline=(136, 140, 138, 140), width=2)
                dd.ellipse((ix - 14, iy - 14, ix + 14, iy + 14), fill=(128, 128, 175, 22))
                d.text((ix, iy - 24), "ON", font=_font(9), fill=(208, 212, 202, 155), anchor="mm")
            d.text((ix, iy + 36), lbl, font=_font(13), fill=(228, 232, 220, 155), anchor="mm")
        paste_region(key, pc, pd)

    # 10. Lower Left Aux Panel (288x164 — Fuel / Hyd / Test lower panel)
    w, h = REGIONS["lower_aux_l"][2], REGIONS["lower_aux_l"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(38, 42, 44, 176), det_bg=(128, 128, 236, 22))
    d.rectangle((2, 2, w - 3, h - 3), outline=(78, 82, 86, 160), width=2)
    d.text((w / 2, 18), "FUEL / HYD / TEST", font=_font(14), fill=(230, 232, 220, 155), anchor="mm")
    d.line((14, 32, w - 14, 32), fill=(96, 100, 100, 160), width=1)
    for idx_a, lbl in enumerate(("BOOST", "XFER", "HYD", "LAMP")):
        ax = 42 + idx_a * 68
        d.ellipse((ax - 12, 58, ax + 12, 82), fill=(18, 20, 22, 180), outline=(140, 144, 140, 140), width=2)
        d.text((ax, 102), lbl, font=_font(11), fill=(226, 230, 218, 155), anchor="mm")
        d.rounded_rectangle((ax - 22, 122, ax + 22, 144), 3, fill=(22, 34, 24, 160), outline=(92, 98, 92, 150))
        d.text((ax, 133), "NORM" if idx_a < 3 else "TEST", font=_font(9), fill=(120, 232, 142, 140), anchor="mm")
    paste_region("lower_aux_l", pc, pd)

    # 11. Lower Right Aux / Park Brake Panel (288x130)
    w, h = REGIONS["lower_aux_r"][2], REGIONS["lower_aux_r"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(34, 38, 42, 176), det_bg=(128, 128, 236, 22))
    d.rectangle((2, 2, w - 3, h - 3), outline=(78, 82, 86, 160), width=2)
    d.text((w / 2, 18), "BRAKE / TAIL WHEEL", font=_font(14), fill=(230, 232, 220, 155), anchor="mm")
    d.line((14, 32, w - 14, 32), fill=(96, 100, 100, 160), width=1)
    for idx_b, lbl in enumerate(("LOCK", "PARK", "HOOK", "NORM")):
        bx = 42 + idx_b * 68
        d.rounded_rectangle((bx - 22, 48, bx + 22, 82), 4, fill=(40, 44, 48, 172), outline=(146, 150, 146, 145), width=2)
        d.text((bx, 65), lbl, font=_font(11), fill=(228, 230, 220, 155), anchor="mm")
    d.text((w / 2, 106), "PULL & TURN 90 DEG TO SET", font=_font(10), fill=(224, 194, 62, 155), anchor="mm")
    paste_region("lower_aux_r", pc, pd)

    # 12. Center Operating Limits Placard (280x96 — single clean placard, 2000 px/m!)
    w, h = REGIONS["center_limits"][2], REGIONS["center_limits"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(22, 25, 28, 176), det_bg=(128, 128, 238, 18))
    d.rectangle((3, 3, w - 4, h - 4), outline=(196, 198, 188, 155), width=2)
    d.text((w / 2, 18), "OPERATING LIMITS", font=_font(14), fill=(236, 202, 56, 155), anchor="mm")
    d.text((w / 2, 42), "VNE 150 KT   MAX TRQ 100%", font=_font(12), fill=(230, 232, 224, 155), anchor="mm")
    d.text((w / 2, 62), "NR 95-105%   ENG MAX 104%", font=_font(12), fill=(230, 232, 224, 155), anchor="mm")
    d.text((w / 2, 81), "CANOPY JETTISON: RIGHT SILL", font=_font(10), fill=(228, 182, 50, 155), anchor="mm")
    paste_region("center_limits", pc, pd)

    # 13. Front Aux Status / Sight Controls Plate (280x128 — 2000 px/m)
    w, h = REGIONS["front_aux"][2], REGIONS["front_aux"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(30, 34, 38, 176), det_bg=(128, 128, 236, 20))
    d.rectangle((3, 3, w - 4, h - 4), outline=(86, 90, 96, 155), width=2)
    d.text((w / 2, 18), "OPTICS / SENSOR", font=_font(14), fill=(232, 234, 224, 155), anchor="mm")
    d.line((14, 32, w - 14, 32), fill=(92, 96, 100, 160), width=1)
    for idx_f, lbl in enumerate(("DAY", "FLIR", "WIDE", "ZOOM")):
        fx = 40 + idx_f * 66
        d.rounded_rectangle((fx - 24, 46, fx + 24, 80), 4, fill=(40, 46, 44, 170), outline=(146, 150, 146, 145), width=2)
        d.text((fx, 63), lbl, font=_font(11), fill=(228, 232, 222, 155), anchor="mm")
    d.text((w / 2, 104), "STOW SENSOR BEFORE LANDING", font=_font(10), fill=(228, 192, 58, 155), anchor="mm")
    paste_region("front_aux", pc, pd)

    # --- Band 3: Non-backlit Surfaces (y >= 1544, v >= 0.754) ---

    # 14. Padded Glare Shield Texture (620x240) — pebble grain, stitched seam, hand-rest scuffs!
    w, h = REGIONS["glare_shield"][2], REGIONS["glare_shield"][3]
    gs_c = np.empty((h, w, 4), dtype=np.float32)
    gs_d = np.empty((h, w, 4), dtype=np.float32)
    yy, xx = np.mgrid[0:h, 0:w]
    # Leather/vinyl pebble grain + subtle tonal variation
    pebble = (np.sin(xx * 0.85 + np.sin(yy * 0.5)) * np.cos(yy * 0.85 + np.cos(xx * 0.45))) * 3.5
    fine = rng.normal(0, 2.6, (h, w))
    gs_c[:, :, 0] = 32 + pebble + fine
    gs_c[:, :, 1] = 34 + pebble + fine
    gs_c[:, :, 2] = 37 + pebble + fine
    gs_c[:, :, 3] = 216  # matte padded vinyl
    gs_d[:, :, 0] = 128 + np.gradient(pebble, axis=1) * 6.0 + rng.normal(0, 4.0, (h, w))
    gs_d[:, :, 1] = 128 + np.gradient(pebble, axis=0) * 6.0 + rng.normal(0, 4.0, (h, w))
    gs_d[:, :, 2] = 236
    gs_d[:, :, 3] = 6
    # Hand-rest scuffs on left and right near the aft lip (clearly visible burnished wear on padded vinyl!)
    for sc_x, sc_y, rx, ry in ((w * 0.24, h * 0.72, 82.0, 32.0), (w * 0.76, h * 0.72, 82.0, 32.0),
                               (w * 0.50, h * 0.56, 62.0, 22.0)):
        dist = ((xx - sc_x) / rx) ** 2 + ((yy - sc_y) / ry) ** 2
        scuff = np.exp(-dist * 1.25) * (0.70 + 0.30 * np.sin(xx * 0.20 + yy * 0.16))
        gs_c[:, :, 0] += scuff * 24.0
        gs_c[:, :, 1] += scuff * 22.0
        gs_c[:, :, 2] += scuff * 19.0
        # Rubbed hands polish matte vinyl noticeably smoother (lower roughness alpha!)
        gs_c[:, :, 3] -= scuff * 68.0
        gs_d[:, :, 2] = np.clip(gs_d[:, :, 2] + scuff * 16.0, 160, 255)
    # Dark creased seam groove & twin-needle stitched seam at y = int(h * 0.80)
    seam_y = int(h * 0.80)
    gs_c[seam_y - 2:seam_y + 2, :, :3] *= 0.48
    gs_d[seam_y - 2:seam_y + 2, :, 2] = 148
    gs_d[seam_y - 3:seam_y - 1, :, 1] = 88
    gs_d[seam_y + 1:seam_y + 3, :, 1] = 168
    pc = Image.fromarray(np.clip(gs_c, 0, 255).astype(np.uint8), "RGBA")
    pd = Image.fromarray(np.clip(gs_d, 0, 255).astype(np.uint8), "RGBA")
    d, dd = ImageDraw.Draw(pc), ImageDraw.Draw(pd)
    # Crisp stitched seam thread dashes on both sides of the seam groove
    for sx in range(8, w - 8, 12):
        d.line((sx, seam_y - 6, sx + 7, seam_y - 6), fill=(136, 138, 130, 184), width=2)
        d.line((sx, seam_y + 6, sx + 7, seam_y + 6), fill=(136, 138, 130, 184), width=2)
        dd.line((sx, seam_y - 6, sx + 7, seam_y - 6), fill=(128, 152, 250, 8), width=2)
        dd.line((sx, seam_y + 6, sx + 7, seam_y + 6), fill=(128, 104, 250, 8), width=2)
    paste_region("glare_shield", pc, pd)

    # 15. Fitted Panel Plates Texture (620x232) — multi-tone brushed wear + edge scuffing
    w, h = REGIONS["panel_plates"][2], REGIONS["panel_plates"][3]
    pp_c = np.empty((h, w, 4), dtype=np.float32)
    pp_d = np.empty((h, w, 4), dtype=np.float32)
    yy, xx = np.mgrid[0:h, 0:w]
    brush = rng.normal(0, 1.0, (h, 1)) * 2.8 + rng.normal(0, 2.2, (h, w))
    grad = np.sin(xx * 0.015) * 4.5 + np.cos(yy * 0.025) * 3.5
    pp_c[:, :, 0] = 42 + grad + brush
    pp_c[:, :, 1] = 46 + grad + brush
    pp_c[:, :, 2] = 50 + grad + brush
    pp_c[:, :, 3] = 172
    pp_d[:, :, :] = [128, 128, 236, 44]
    pc = Image.fromarray(np.clip(pp_c, 0, 255).astype(np.uint8), "RGBA")
    pd = Image.fromarray(np.clip(pp_d, 0, 255).astype(np.uint8), "RGBA")
    d, dd = ImageDraw.Draw(pc), ImageDraw.Draw(pd)
    # Subtle inner worn bevel highlight along edges (mimics chipped paint on fitted plates)
    d.rectangle((2, 2, w - 3, h - 3), outline=(74, 79, 82, 128), width=2)
    d.rectangle((5, 5, w - 6, h - 6), outline=(28, 31, 34, 190), width=1)
    dd.rectangle((2, 2, w - 3, h - 3), outline=(128, 128, 224, 140), width=2)
    paste_region("panel_plates", pc, pd)

    # 16. Kneeboard Card (280x368 — exact 2000 px/m, non-backlit!)
    w, h = REGIONS["kneeboard"][2], REGIONS["kneeboard"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(30, 32, 34, 188), det_bg=(128, 128, 234, 8))
    d.rounded_rectangle((14, 22, w - 14, h - 16), 6, fill=(214, 210, 196, 212), outline=(64, 66, 68, 170), width=2)
    d.rectangle((80, 8, w - 80, 34), fill=(98, 102, 106, 108), outline=(44, 46, 48, 150), width=2)
    dd.rectangle((80, 8, w - 80, 34), fill=(128, 128, 246, 190))
    d.text((w / 2, 54), "ALASKA FLIGHT BRIEF", font=_font(16), fill=(24, 28, 32, 200), anchor="mm")
    d.line((26, 70, w - 26, 70), fill=(42, 46, 52, 200), width=2)
    lines = [
        "DEP: JBER / TURNAGAIN",
        "ELEV: 212 FT  QNH 29.92",
        "TWR:  124.7 / 253.5",
        "HOVER TRQ:  68 - 74%",
        "CRUISE:     120 KT",
        "VNE:        150 KT",
        "NR LIMITS:  95 - 105%",
        "ENG FIRE:   PULL / DISCH",
        "MIN FUEL:   800 LB",
    ]
    for idx_l, ln in enumerate(lines):
        d.text((28, 90 + idx_l * 28), ln, font=_font(14), fill=(30, 34, 38, 200), anchor="lm")
    paste_region("kneeboard", pc, pd)

    # 17. Riveted Airframe Data Plate (240x128 — 2000 px/m, metallic etched!)
    w, h = REGIONS["data_plate"][2], REGIONS["data_plate"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(24, 26, 28, 132), det_bg=(128, 128, 244, 160))
    d.rectangle((4, 4, w - 5, h - 5), outline=(188, 192, 186, 100), width=3)
    d.rectangle((8, 8, w - 9, 34), fill=(182, 186, 180, 96))
    d.text((w / 2, 21), "AIRFRAME DATA PLATE", font=_font(13), fill=(22, 24, 26, 160), anchor="mm")
    d.text((w / 2, 52), "TANDEM ROTORCRAFT  AK-04", font=_font(12), fill=(214, 218, 210, 120), anchor="mm")
    d.text((w / 2, 74), "MAX WT 6838 KG  VNE 150 KT", font=_font(11), fill=(208, 212, 204, 120), anchor="mm")
    d.text((w / 2, 95), "NR 95-105%  TRQ 100% / 104%", font=_font(11), fill=(208, 212, 204, 120), anchor="mm")
    d.text((w / 2, 113), "INSPECT DAILY BEFORE FLIGHT", font=_font(9), fill=(192, 196, 186, 120), anchor="mm")
    for rx in (13, w - 13):
        for ry in (13, h - 13):
            d.ellipse((rx - 4, ry - 4, rx + 4, ry + 4), fill=(176, 180, 176, 88), outline=(56, 58, 60, 140))
    paste_region("data_plate", pc, pd)

    # 18. Console Inboard Skirt Access Panel Texture (360x344)
    w, h = REGIONS["console_skirt"][2], REGIONS["console_skirt"][3]
    cs_c = np.empty((h, w, 4), dtype=np.float32)
    cs_d = np.empty((h, w, 4), dtype=np.float32)
    yy, xx = np.mgrid[0:h, 0:w]
    cs_c[:, :, 0] = 40 + np.sin(xx * 0.03) * 4.0 + rng.normal(0, 2.5, (h, w))
    cs_c[:, :, 1] = 44 + np.sin(xx * 0.03) * 4.0 + rng.normal(0, 2.5, (h, w))
    cs_c[:, :, 2] = 47 + np.sin(xx * 0.03) * 4.0 + rng.normal(0, 2.5, (h, w))
    cs_c[:, :, 3] = 178
    # Boot/knee scuffing along lower half of console wall
    sc = np.clip((yy - h * 0.45) / (h * 0.55), 0.0, 1.0) * (0.5 + 0.5 * np.sin(xx * 0.09 + yy * 0.05))
    cs_c[:, :, :3] += sc[:, :, None] * 12.0
    cs_c[:, :, 3] -= sc * 30.0
    cs_d[:, :, :] = [128, 128, 232, 36]
    pc = Image.fromarray(np.clip(cs_c, 0, 255).astype(np.uint8), "RGBA")
    pd = Image.fromarray(np.clip(cs_d, 0, 255).astype(np.uint8), "RGBA")
    d, dd = ImageDraw.Draw(pc), ImageDraw.Draw(pd)
    # 3 distinct bolted access hatches with dark seams & flush fasteners
    for hx0, hx1 in ((10, 114), (124, 236), (246, 350)):
        d.rectangle((hx0, 18, hx1, h - 22), outline=(22, 24, 26, 200), width=3)
        d.rectangle((hx0 + 3, 21, hx1 - 3, h - 25), outline=(66, 70, 74, 150), width=1)
        dd.rectangle((hx0, 18, hx1, h - 22), outline=(104, 104, 168, 40), width=3)
        for fx in (hx0 + 11, hx1 - 11):
            for fy in (30, h // 2, h - 34):
                d.ellipse((fx - 3, fy - 3, fx + 3, fy + 3), fill=(118, 122, 120, 112))
                dd.ellipse((fx - 3, fy - 3, fx + 3, fy + 3), fill=(128, 128, 224, 170))
    paste_region("console_skirt", pc, pd)

    # 19. Sidewall & Bulkhead structural quilted textures (small realistic flush rivets, NOT polka dots!)
    for key, base_col in (("sidewall", (44, 49, 44, 192)), ("bulkhead", (38, 42, 42, 194))):
        w, h = REGIONS[key][2], REGIONS[key][3]
        pc, d, pd, dd = _new_panel(w, h, bg=base_col, det_bg=(128, 128, 232, 24))
        for gx in range(28, w, 76):
            d.line((gx, 0, gx, h), fill=(26, 29, 28, 205), width=2)
            dd.line((gx, 0, gx, h), fill=(116, 128, 185, 24), width=2)
            for ry in range(14, h - 10, 22):
                d.ellipse((gx + 4, ry - 1, gx + 7, ry + 2), fill=(76, 80, 76, 136))
                d.ellipse((gx - 7, ry - 1, gx - 4, ry + 2), fill=(76, 80, 76, 136))
        for gy in range(44, h, 82):
            d.line((0, gy, w, gy), fill=(26, 29, 28, 205), width=2)
            dd.line((0, gy, w, gy), fill=(128, 114, 185, 24), width=2)
        if key == "bulkhead":
            for k in range(-h, w + h, 26):
                d.line((k, 0, k + h, h), fill=(31, 35, 35, 210), width=1)
                d.line((k, h, k + h, 0), fill=(31, 35, 35, 210), width=1)
        paste_region(key, pc, pd)

    # 20. Floor Tread (348x232) & Map Case (348x232)
    w, h = REGIONS["floor_tread"][2], REGIONS["floor_tread"][3]
    yy, xx = np.mgrid[0:h, 0:w]
    rib = np.sin(xx * 0.45) * np.sin(yy * 0.45)
    ft_c = np.empty((h, w, 4), dtype=np.float32)
    ft_d = np.empty((h, w, 4), dtype=np.float32)
    heel = np.exp(-(((xx - w * 0.5) / 90.0) ** 2 + ((yy - h * 0.55) / 55.0) ** 2))
    ft_c[:, :, :3] = 44 + rib[:, :, None] * 9.0 + heel[:, :, None] * 22.0 + rng.normal(0, 2.5, (h, w, 1))
    ft_c[:, :, 3] = 164 - heel * 44.0
    ft_d[:, :, 0] = 128 + np.cos(xx * 0.45) * np.sin(yy * 0.45) * 18.0
    ft_d[:, :, 1] = 128 + np.sin(xx * 0.45) * np.cos(yy * 0.45) * 18.0
    ft_d[:, :, 2] = np.clip(226 + rib * 18.0, 160, 255)
    ft_d[:, :, 3] = np.clip(110 + heel * 65.0, 0, 255)
    paste_region("floor_tread",
                 Image.fromarray(np.clip(ft_c, 0, 255).astype(np.uint8), "RGBA"),
                 Image.fromarray(np.clip(ft_d, 0, 255).astype(np.uint8), "RGBA"))

    w, h = REGIONS["map_case"][2], REGIONS["map_case"][3]
    pc, d, pd, dd = _new_panel(w, h, bg=(54, 49, 41, 218), det_bg=(128, 128, 232, 0))
    d.rectangle((8, 8, w - 9, h - 9), outline=(34, 30, 24, 224), width=3)
    for sx in range(16, w - 16, 12):
        d.line((sx, 14, sx + 6, 14), fill=(96, 88, 74, 200), width=2)
        d.line((sx, h - 15, sx + 6, h - 15), fill=(96, 88, 74, 200), width=2)
    paste_region("map_case", pc, pd)

    # Subtle micro-grain over Band 2 & Band 3 + quantization matching pack.py
    c_arr = np.array(img, dtype=np.int16)
    grain = rng.normal(0, 1.4, (TEX, TEX, 1)).astype(np.int16)
    c_arr[256:, :, :3] = np.clip(c_arr[256:, :, :3] + grain[256:], 0, 255)
    c_arr[:, :, 3] = np.clip((c_arr[:, :, 3] + 4) // 8 * 8, 0, 255)
    d_arr = np.array(det_img, dtype=np.uint8)
    d_arr[:, :, 0] = np.clip((d_arr[:, :, 0].astype(int) + 2) // 4 * 4, 0, 255)
    d_arr[:, :, 1] = np.clip((d_arr[:, :, 1].astype(int) + 2) // 4 * 4, 0, 255)
    d_arr[:, :, 2] = np.clip((d_arr[:, :, 2].astype(int) + 2) // 4 * 4, 0, 255)
    d_arr[:, :, 3] = np.clip((d_arr[:, :, 3].astype(int) + 4) // 8 * 8, 0, 255)

    c_path = OUT / "gunship_cockpit_color.webp"
    d_path = OUT / "gunship_cockpit_detail.webp"
    Image.fromarray(c_arr.astype(np.uint8), "RGBA").save(c_path, "WEBP", quality=90, method=6, alpha_quality=100, exact=True)
    Image.fromarray(d_arr, "RGBA").save(d_path, "WEBP", lossless=True, exact=True, method=6)
    print(f"wrote {c_path.name} ({c_path.stat().st_size/1e3:.1f} kB) and {d_path.name} ({d_path.stat().st_size/1e3:.1f} kB)")


# ---------------------------------------------------------------------------
# 2. Geometry builder & plate proportion verifier
# ---------------------------------------------------------------------------

PLACED_PLATES = []


def _unit(v):
    v = np.asarray(v, dtype=np.float64)
    n = np.linalg.norm(v)
    return v / n if n > 1e-12 else np.array([0.0, 1.0, 0.0])


class PartBuilder:
    def __init__(self, name, pivot=(0.0, 0.0, 0.0), extras=None):
        self.name = name
        self.pivot = np.asarray(pivot, dtype=np.float64)
        self.extras = dict(extras or {})
        self.prims = {}

    def _bucket(self, mat):
        return self.prims.setdefault(mat, ([], [], [], []))

    def add_tri(self, p0, p1, p2, n0, n1, n2, uv0, uv1, uv2, mat="plain"):
        p0, p1, p2 = np.asarray(p0, float), np.asarray(p1, float), np.asarray(p2, float)
        g = np.cross(p1 - p0, p2 - p0)
        if np.dot(g, g) < 1e-15:
            return
        n0, n1, n2 = _unit(n0), _unit(n1), _unit(n2)
        if np.dot(g, n0 + n1 + n2) < 0.0:
            p1, p2 = p2, p1
            n1, n2 = n2, n1
            uv1, uv2 = uv2, uv1
        pos, nrm, uvs, idx = self._bucket(mat)
        base = len(pos)
        pos.extend((p0, p1, p2))
        nrm.extend((n0, n1, n2))
        uvs.extend((uv0, uv1, uv2))
        idx.extend((base, base + 1, base + 2))

    def quad(self, pts, toward, swatch="charcoal", mat="plain", uv_rect=None, uv_pts=None):
        pts = [np.asarray(p, float) for p in pts]
        n = _unit(np.cross(pts[1] - pts[0], pts[-1] - pts[0]))
        if np.dot(n, toward) < 0.0:
            n = -n
            pts = pts[::-1]
            if uv_pts is not None:
                uv_pts = uv_pts[::-1]
        if uv_pts is not None:
            u = uv_pts
        else:
            u0, v0, u1, v1 = uv_rect if uv_rect is not None else swatch_uv(swatch)
            if len(pts) == 4:
                u = [(u0, v0), (u1, v0), (u1, v1), (u0, v1)]
            else:
                uc, vc = (u0 + u1) * 0.5, (v0 + v1) * 0.5
                u = [(uc, vc)] * len(pts)
        for k in range(1, len(pts) - 1):
            self.add_tri(pts[0], pts[k], pts[k + 1], n, n, n, u[0], u[k], u[k + 1], mat)

    def box(self, center, half, swatch="charcoal", mat="plain", rot=None, front_uv=None, top_uv=None):
        c = np.asarray(center, float)
        hx, hy, hz = half
        R = np.eye(3) if rot is None else np.asarray(rot, float)
        def pt(sx, sy, sz):
            return c + R @ np.array([sx * hx, sy * hy, sz * hz])
        def dir_v(dx, dy, dz):
            return R @ np.array([dx, dy, dz])
        faces = [
            ([pt(-1, 1, -1), pt(1, 1, -1), pt(1, -1, -1), pt(-1, -1, -1)], dir_v(0, 0, -1), front_uv),
            ([pt(1, 1, 1), pt(-1, 1, 1), pt(-1, -1, 1), pt(1, -1, 1)], dir_v(0, 0, 1), None),
            ([pt(-1, 1, 1), pt(-1, 1, -1), pt(-1, -1, -1), pt(-1, -1, 1)], dir_v(-1, 0, 0), None),
            ([pt(1, 1, -1), pt(1, 1, 1), pt(1, -1, 1), pt(1, -1, -1)], dir_v(1, 0, 0), None),
            ([pt(-1, 1, 1), pt(1, 1, 1), pt(1, 1, -1), pt(-1, 1, -1)], dir_v(0, 1, 0), top_uv),
            ([pt(-1, -1, -1), pt(1, -1, -1), pt(1, -1, 1), pt(-1, -1, 1)], dir_v(0, -1, 0), None),
        ]
        for pts, n, uv in faces:
            self.quad(pts, n, swatch=swatch, mat=mat, uv_rect=uv)

    def tube(self, a, b, r0, swatch="gunmetal", sides=8, r1=None, caps=True, mat="plain"):
        a, b = np.asarray(a, float), np.asarray(b, float)
        d = b - a
        L = np.linalg.norm(d)
        if L < 1e-6:
            return
        d /= L
        r1 = r0 if r1 is None else r1
        ref = np.array([0.0, 1.0, 0.0]) if abs(d[1]) < 0.9 else np.array([1.0, 0.0, 0.0])
        u = _unit(np.cross(d, ref))
        v = np.cross(d, u)
        u0, v0, u1, v1 = swatch_uv(swatch)
        ring_a, ring_b, norms = [], [], []
        for i in range(sides):
            ang = i * math.tau / sides
            ca, sa = math.cos(ang), math.sin(ang)
            n = u * ca + v * sa
            norms.append(n)
            ring_a.append(a + n * r0)
            ring_b.append(b + n * r1)
        for i in range(sides):
            j = (i + 1) % sides
            ti = u0 + (u1 - u0) * (i / sides)
            tj = u0 + (u1 - u0) * ((i + 1) / sides)
            self.add_tri(ring_a[i], ring_a[j], ring_b[j], norms[i], norms[j], norms[j],
                         (ti, v0), (tj, v0), (tj, v1), mat)
            self.add_tri(ring_a[i], ring_b[j], ring_b[i], norms[i], norms[j], norms[i],
                         (ti, v0), (tj, v1), (ti, v1), mat)
        if caps:
            uc, vc = (u0 + u1) * 0.5, (v0 + v1) * 0.5
            for i in range(sides):
                j = (i + 1) % sides
                self.add_tri(a, ring_a[j], ring_a[i], -d, -d, -d, (uc, vc), (u0, v0), (u1, v0), mat)
                self.add_tri(b, ring_b[i], ring_b[j], d, d, d, (uc, vc), (u0, v1), (u1, v1), mat)

    def sweep(self, path, radii, swatch="suit", sides=8, caps=True, mat="plain", oval=(1.0, 1.0), uv_rect=None):
        pts = [np.asarray(p, float) for p in path]
        rings, norms = [], []
        prev_u = None
        for idx, p in enumerate(pts):
            if idx == 0:
                t = _unit(pts[1] - pts[0])
            elif idx == len(pts) - 1:
                t = _unit(pts[-1] - pts[-2])
            else:
                t = _unit(pts[idx + 1] - pts[idx - 1])
            if prev_u is None:
                ref = np.array([0.0, 1.0, 0.0]) if abs(t[1]) < 0.85 else np.array([1.0, 0.0, 0.0])
                u = _unit(np.cross(t, ref))
            else:
                u = _unit(prev_u - t * np.dot(prev_u, t))
            v = np.cross(t, u)
            prev_u = u
            r = radii[idx]
            ring, rn = [], []
            for k in range(sides):
                ang = k * math.tau / sides
                ca, sa = math.cos(ang), math.sin(ang)
                ring.append(p + u * (r * oval[0] * ca) + v * (r * oval[1] * sa))
                rn.append(_unit(u * (ca / oval[0]) + v * (sa / oval[1])))
            rings.append(ring)
            norms.append(rn)
        u0, v0, u1, v1 = uv_rect if uv_rect is not None else swatch_uv(swatch)
        for i in range(len(rings) - 1):
            va = v0 + (v1 - v0) * (i / (len(rings) - 1))
            vb = v0 + (v1 - v0) * ((i + 1) / (len(rings) - 1))
            for k in range(sides):
                m = (k + 1) % sides
                ua = u0 + (u1 - u0) * (k / sides)
                ub = u0 + (u1 - u0) * ((k + 1) / sides)
                self.add_tri(rings[i][k], rings[i][m], rings[i + 1][m],
                             norms[i][k], norms[i][m], norms[i + 1][m], (ua, va), (ub, va), (ub, vb), mat)
                self.add_tri(rings[i][k], rings[i + 1][m], rings[i + 1][k],
                             norms[i][k], norms[i + 1][m], norms[i + 1][k], (ua, va), (ub, vb), (ua, vb), mat)
        if caps:
            uc, vc = (u0 + u1) * 0.5, (v0 + v1) * 0.5
            t0 = _unit(pts[1] - pts[0])
            t1 = _unit(pts[-1] - pts[-2])
            for k in range(sides):
                m = (k + 1) % sides
                self.add_tri(pts[0], rings[0][m], rings[0][k], -t0, -t0, -t0, (uc, vc), (u0, v0), (u1, v0), mat)
                self.add_tri(pts[-1], rings[-1][k], rings[-1][m], t1, t1, t1, (uc, vc), (u0, v1), (u1, v1), mat)

    def ellipsoid(self, center, rx, ry, rz, swatch="olive", segs=12, rings_n=8, mat="plain"):
        c = np.asarray(center, float)
        u0, v0, u1, v1 = swatch_uv(swatch)
        grid = []
        for j in range(rings_n + 1):
            phi = -math.pi * 0.5 + math.pi * (j / rings_n)
            cp, sp = math.cos(phi), math.sin(phi)
            row = []
            for i in range(segs):
                th = i * math.tau / segs
                ct, st = math.cos(th), math.sin(th)
                p = c + np.array([rx * cp * ct, ry * sp, rz * cp * st])
                n = _unit([cp * ct / rx, sp / ry, cp * st / rz])
                uv = (u0 + (u1 - u0) * (i / segs), v0 + (v1 - v0) * (j / rings_n))
                row.append((p, n, uv))
            grid.append(row)
        for j in range(rings_n):
            for i in range(segs):
                k = (i + 1) % segs
                a, b, c1, d1 = grid[j][i], grid[j][k], grid[j + 1][k], grid[j + 1][i]
                self.add_tri(a[0], b[0], c1[0], a[1], b[1], c1[1], a[2], b[2], c1[2], mat)
                self.add_tri(a[0], c1[0], d1[0], a[1], c1[1], d1[1], a[2], c1[2], d1[2], mat)

    def screw(self, pos, normal, radius=0.0036, depth=0.0015):
        """Compact countersunk screw head (low-poly 6-sided cap)."""
        p = np.asarray(pos, float)
        n = _unit(normal)
        self.tube(p, p + n * depth, radius, "worn_metal", sides=6, r1=radius * 0.80, caps=True)

    def beam(self, a, b, inward, width=0.032, depth=0.034, swatch="olive", screws=True, screw_step=0.14):
        a, b = np.asarray(a, float), np.asarray(b, float)
        axis = b - a
        L = np.linalg.norm(axis)
        if L < 1e-5:
            return
        t = axis / L
        inw = _unit(inward - t * np.dot(inward, t))
        side = _unit(np.cross(t, inw))
        hw = width * 0.5
        hd = depth * 0.5
        prof = [
            (-hw * 1.12, -hd * 0.4),
            (-hw * 1.12,  hd * 0.25),
            (-hw * 0.88,  hd * 0.82),
            (-hw * 0.55,  hd),
            ( hw * 0.55,  hd),
            ( hw * 0.88,  hd * 0.82),
            ( hw * 1.12,  hd * 0.25),
            ( hw * 1.12, -hd * 0.4),
            ( hw * 0.85, -hd),
            (-hw * 0.85, -hd),
        ]
        swatches = [
            "rubber", "rubber", "worn_metal", swatch, "worn_metal",
            "rubber", "rubber", swatch, swatch, swatch,
        ]
        ring_a = [a + side * s + inw * d for s, d in prof]
        ring_b = [b + side * s + inw * d for s, d in prof]
        n_p = len(prof)
        for i in range(n_p):
            j = (i + 1) % n_p
            mid_out = _unit(side * (prof[i][0] + prof[j][0]) + inw * (prof[i][1] + prof[j][1]))
            self.quad([ring_a[i], ring_a[j], ring_b[j], ring_b[i]], mid_out, swatch=swatches[i])
        self.quad(ring_a, -t, swatch=swatch)
        self.quad(ring_b, t, swatch=swatch)
        if screws and L > screw_step * 1.2:
            count = max(2, int(L / screw_step))
            for k in range(1, count):
                f = k / count
                sp = a + axis * f + inw * (hd + 0.0004)
                self.screw(sp, inw, radius=0.0034, depth=0.0013)


def place_lettered_plate(part, label, center, R, phys_w, phys_h, region_name,
                         thick=0.003, backing_swatch="enamel", screws=False, normal_axis="front"):
    """Place a 3D lettered plate and register it for strict proportion & texel-density verification.

    normal_axis:
      "front" -> plate faces -Z in local frame R (panel faces, KU, eyebrows, kneeboard)
      "top"   -> plate faces +Y in local frame R (horizontal/tilted console decks; +X right, +Z forward/top)
    """
    c = np.asarray(center, float)
    uv_rect = region_uv(region_name)
    hw, hh = phys_w * 0.5, phys_h * 0.5
    if normal_axis == "front":
        n = R @ np.array([0.0, 0.0, -1.0])
        if thick > 0:
            part.box(c + R @ np.array([0.0, 0.0, thick * 0.5]),
                     (hw + 0.002, hh + 0.002, thick * 0.5), backing_swatch, rot=R)
        pts = [
            c + R @ np.array([-hw,  hh, -0.0006]),
            c + R @ np.array([ hw,  hh, -0.0006]),
            c + R @ np.array([ hw, -hh, -0.0006]),
            c + R @ np.array([-hw, -hh, -0.0006]),
        ]
        part.quad(pts, n, uv_rect=uv_rect)
        if screws:
            for sx in (-1, 1):
                for sy in (-1, 1):
                    part.screw(c + R @ np.array([sx * (hw - 0.006), sy * (hh - 0.006), -0.0006]),
                               n, radius=0.0025, depth=0.0011)
    else:
        n = R @ np.array([0.0, 1.0, 0.0])
        if thick > 0:
            part.box(c + R @ np.array([0.0, -thick * 0.5, 0.0]),
                     (hw + 0.002, thick * 0.5, hh + 0.002), backing_swatch, rot=R)
        # +Z is forward (top of texture v0), -Z is aft (bottom v1), -X left (u0), +X right (u1)
        pts = [
            c + R @ np.array([-hw, 0.0006,  hh]),
            c + R @ np.array([ hw, 0.0006,  hh]),
            c + R @ np.array([ hw, 0.0006, -hh]),
            c + R @ np.array([-hw, 0.0006, -hh]),
        ]
        part.quad(pts, n, uv_rect=uv_rect)
        if screws:
            for sx in (-1, 1):
                for sz in (-1, 1):
                    part.screw(c + R @ np.array([sx * (hw - 0.007), 0.0006, sz * (hh - 0.007)]),
                               n, radius=0.0026, depth=0.0011)

    PLACED_PLATES.append((label, region_name, c, phys_w, phys_h, uv_rect))


def add_fitted_plate(part, center, R, w, h, swatch="panel_slate", thick=0.005, screws=True, textured=False):
    """Fitted bevelled metal panel plate with dark gap behind it and corner screws."""
    c = np.asarray(center, float)
    n = R @ np.array([0.0, 0.0, -1.0])
    f_uv = region_uv("panel_plates") if textured else None
    part.box(c + R @ np.array([0.0, 0.0, thick * 0.5]), (w * 0.5, h * 0.5, thick * 0.5),
             swatch, rot=R, front_uv=f_uv)
    if screws:
        mx = max(0.005, min(0.010, w * 0.14))
        my = max(0.005, min(0.010, h * 0.14))
        for sx in (-1, 1):
            for sy in (-1, 1):
                part.screw(c + R @ np.array([sx * (w * 0.5 - mx), sy * (h * 0.5 - my), -0.0002]),
                           n, radius=0.0026, depth=0.0011)


def add_console_panel(part, label, deck_c, Rc, phys_w, phys_h, region_name):
    """Place a true-proportion bolted console panel AND align physical 3D knobs/toggles to its exact dial centers!"""
    place_lettered_plate(part, label, deck_c, Rc, phys_w, phys_h, region_name,
                         thick=0.004, backing_swatch="enamel", screws=True, normal_axis="top")
    kn_n = Rc @ np.array([0.0, 1.0, 0.0])
    _, items = CONSOLE_SPECS[region_name]
    for (uf, vf), (_, kind) in zip(CONSOLE_KNOB_GRID, items):
        lx = (uf - 0.5) * phys_w
        lz = (0.5 - vf) * phys_h
        kp = deck_c + Rc @ np.array([lx, 0.001, lz])
        if kind == "knob":
            part.tube(kp, kp + kn_n * 0.012, 0.0072, "gunmetal", sides=8, r1=0.0060)
            part.tube(kp + kn_n * 0.012, kp + kn_n * 0.0145, 0.0038, "worn_metal", sides=6)
        else:
            # Physical toggle switch collar + angled bat handle
            part.tube(kp, kp + kn_n * 0.004, 0.0048, "worn_metal", sides=6)
            tip = kp + Rc @ np.array([0.0, 0.014, 0.004])
            part.tube(kp + kn_n * 0.003, tip, 0.0022, "worn_metal", sides=6, r1=0.0030)


def add_breaker_panel(part, label, center, R, phys_w=0.156, phys_h=0.092):
    """Fitted circuit breaker plate with 12 physical white-collared push-pull breaker studs."""
    place_lettered_plate(part, label, center, R, phys_w, phys_h, "breakers",
                         thick=0.004, backing_swatch="enamel", screws=True, normal_axis="front")
    n = R @ np.array([0.0, 0.0, -1.0])
    for uf, vf in BREAKER_GRID:
        lx = (uf - 0.5) * phys_w
        ly = (0.5 - vf) * phys_h
        bp = center + R @ np.array([lx, ly, -0.0008])
        # White/worn-metal collar + dark black push-pull cap (compact so label above stays 100% crisp)
        part.tube(bp, bp + n * 0.0032, 0.0036, "worn_metal", sides=6)
        part.tube(bp + n * 0.0032, bp + n * 0.0085, 0.0029, "rubber", sides=6)


def add_glare_shield(part, half_w, y_edge, crown_h, z_aft, z_fwd, cutout_w, cutout_depth,
                     compass_x, is_front=False):
    """Real aircraft glare shield: thin crowned padded cover, rolled front lip, stitched seam,
    center sight cut-out, mounting screws, two louvered air vents, standby compass/sensor box, and hand scuffs."""
    u0, v0, u1, v1 = region_uv("glare_shield")
    n_seg = 18
    xs = np.linspace(-half_w, half_w, n_seg + 1)

    def y_top(x, frac_fwd):
        # Gentle arch crown across width + gentle downward slope aft-to-forward while staying clearly visible from eye
        u = x / half_w
        arch = crown_h * (1.0 - u * u)
        tip_drop = 0.012 * max(0.0, abs(u) - 0.78) / 0.22
        return y_edge + arch - tip_drop - frac_fwd * 0.008

    def z_lip(x):
        # Smooth sculpted trapezoidal cut-out in center where the sight / EUFD / TEDAC sits!
        ax = abs(x)
        if ax < cutout_w * 0.72:
            notch = cutout_depth
        elif ax < cutout_w * 1.15:
            t = (ax - cutout_w * 0.72) / (cutout_w * 0.43)
            notch = cutout_depth * (0.5 + 0.5 * math.cos(math.pi * t))
        else:
            notch = 0.0
        # Slight forward curve toward outer corners so it feels organic, never a straight ruler edge
        u = x / half_w
        corner_sweep = 0.022 * (u * u)
        return z_aft + notch + corner_sweep

    # Build curved 3-row top padded cover + thin 12 mm underside + sealed front/side edges
    # Rows from forward (0.0) -> mid (0.55) -> seam (0.85) -> aft lip (1.0)
    row_fracs = [0.0, 0.55, 0.86, 1.0]
    row_vs = [v0 + (v1 - v0) * 0.05, v0 + (v1 - v0) * 0.52, v0 + (v1 - v0) * 0.80, v0 + (v1 - v0) * 0.96]
    top_grid = []
    bot_grid = []
    thick = 0.011
    for r_i, frac in enumerate(row_fracs):
        t_row, b_row = [], []
        for x in xs:
            zl = z_lip(x)
            z = z_fwd + (zl - z_fwd) * frac
            yt = y_top(x, 1.0 - frac)
            t_row.append(np.array([x, yt, z]))
            b_row.append(np.array([x, yt - thick, z]))
        top_grid.append(t_row)
        bot_grid.append(b_row)

    # Top padded surface with glare_shield texture (grain, stitched seam, hand scuffs)
    for r_i in range(len(row_fracs) - 1):
        va, vb = row_vs[r_i], row_vs[r_i + 1]
        for i in range(n_seg):
            ua = u0 + (u1 - u0) * (i / n_seg)
            ub = u0 + (u1 - u0) * ((i + 1) / n_seg)
            p00, p10 = top_grid[r_i][i], top_grid[r_i][i + 1]
            p01, p11 = top_grid[r_i + 1][i], top_grid[r_i + 1][i + 1]
            part.quad([p00, p10, p11, p01], (0, 1, 0), uv_pts=[(ua, va), (ub, va), (ub, vb), (ua, vb)])

    # Underside shadow brow + vertical rear closure apron meeting panel top cleanly (0 ray leaks!)
    for i in range(n_seg):
        p00, p10 = bot_grid[0][i], bot_grid[0][i + 1]
        p01, p11 = bot_grid[-1][i], bot_grid[-1][i + 1]
        part.quad([p00, p01, p11, p10], (0, -1, 0), swatch="enamel")
        # Subtle recessed vertical closure wall set back behind the lip
        c00 = bot_grid[1][i]
        c10 = bot_grid[1][i + 1]
        part.quad([c00, c10, c10 + np.array([0, -0.045, 0]), c00 + np.array([0, -0.045, 0])],
                  (0, 0, -1), swatch="enamel")

    # Forward closed vertical face (meeting windscreen deck)
    for i in range(n_seg):
        part.quad([top_grid[0][i], top_grid[0][i + 1], bot_grid[0][i + 1], bot_grid[0][i]],
                  (0, 0, 1), swatch="charcoal")
    # Outer left & right closed cheeks
    for s_idx, sx in ((0, -1), (n_seg, 1)):
        for r_i in range(len(row_fracs) - 1):
            part.quad([top_grid[r_i][s_idx], top_grid[r_i + 1][s_idx],
                       bot_grid[r_i + 1][s_idx], bot_grid[r_i][s_idx]],
                      (sx, 0, 0), swatch="charcoal")

    # Smooth Rolled Padded Front Lip following the exact crowned & cut-out contour!
    lip_pts = [p + np.array([0.0, -thick * 0.45, -0.004]) for p in top_grid[-1]]
    lip_rad = [0.0105 if abs(p[0]) > cutout_w * 0.9 else 0.0085 for p in lip_pts]
    part.sweep(lip_pts, lip_rad, "rubber", sides=8, oval=(0.95, 1.05))
    # Raised micro-piping welt along the stitched seam line (subtle 3D trim bead!)
    seam_pts = [p + np.array([0.0, 0.0012, 0.0]) for p in top_grid[2]]
    part.sweep(seam_pts, [0.0022] * len(seam_pts), "panel_warm", sides=6)

    # Retaining strip screws along forward edge & side cheeks
    for sx in np.linspace(-half_w * 0.86, half_w * 0.86, 6):
        yt = y_top(sx, 0.92)
        part.screw((sx, yt + 0.0005, z_fwd + 0.014), (0, 1, 0), radius=0.0032, depth=0.0013)
    for sx_s in (-1, 1):
        for zf in (0.28, 0.72):
            x_e = sx_s * (half_w - 0.016)
            zl = z_lip(x_e)
            part.screw((x_e, y_top(x_e, 1.0 - zf) + 0.0005, z_fwd + (zl - z_fwd) * zf),
                       (0, 1, 0), radius=0.0030, depth=0.0012)

    # Two Recessed Demister / Defogger Air Vent Housings (left & right on top deck)
    vent_x = half_w * 0.52
    for s in (-1, 1):
        vx = s * vent_x
        vz = z_fwd + (z_lip(vx) - z_fwd) * 0.42
        vy = y_top(vx, 0.58)
        Rv = rot_x(-3) @ rot_z(-s * 4)
        # Outer metallic bezel ring + dark recessed plenum
        part.box((vx, vy + 0.003, vz), (0.072, 0.0035, 0.028), "gunmetal", rot=Rv)
        part.box((vx, vy + 0.005, vz), (0.062, 0.0022, 0.020), "enamel", rot=Rv)
        # 6 angled louver slats inside vent
        for sl in np.linspace(-0.050, 0.050, 6):
            part.box(np.array([vx, vy + 0.0068, vz]) + Rv @ np.array([sl, 0.0, 0.0]),
                     (0.0042, 0.0025, 0.019), "worn_metal", rot=Rv @ rot_y(18 * s))
        # 2 vent mounting screws
        for ms in (-0.066, 0.066):
            part.screw(np.array([vx, vy + 0.0065, vz]) + Rv @ np.array([ms, 0.0, 0.0]),
                       Rv @ np.array([0, 1, 0]), radius=0.0026, depth=0.0012)

    # Small Low-Profile Standby Wet Compass (rear) or Ambient/Flux Sensor Box (front)
    cz = z_fwd + (z_lip(compass_x) - z_fwd) * 0.52
    cy = y_top(compass_x, 0.48)
    if not is_front:
        Rc = rot_y(-12) @ rot_x(-8)
        base_p = np.array([compass_x, cy, cz])
        part.box(base_p + np.array([0, 0.0035, 0]), (0.027, 0.0035, 0.023), "gunmetal")
        for sx in (-0.021, 0.021):
            part.screw(base_p + np.array([sx, 0.007, 0.0]), (0, 1, 0), radius=0.0024, depth=0.0011)
        body_c = base_p + np.array([0.0, 0.020, 0.0])
        part.box(body_c, (0.022, 0.014, 0.020), "charcoal", rot=Rc)
        part.tube(body_c + Rc @ np.array([0, 0.014, 0]), body_c + Rc @ np.array([0, 0.0175, 0]),
                  0.006, "worn_metal", sides=8)
        place_lettered_plate(part, "rear_compass", body_c + Rc @ np.array([0, 0.0, -0.0205]), Rc,
                             0.036, 0.022, "compass_face", thick=0.001, backing_swatch="enamel", screws=False)
    else:
        Rs = rot_y(-10)
        base_p = np.array([compass_x, cy, cz])
        part.box(base_p + np.array([0, 0.0035, 0]), (0.030, 0.0035, 0.024), "gunmetal")
        for sx in (-0.024, 0.024):
            part.screw(base_p + np.array([sx, 0.007, 0.0]), (0, 1, 0), radius=0.0024, depth=0.0011)
        part.box(base_p + np.array([0, 0.015, 0.0]), (0.022, 0.011, 0.019), "panel_slate", rot=Rs)
        part.tube(base_p + np.array([0, 0.026, 0.0]), base_p + np.array([0, 0.030, 0.0]),
                  0.0085, "rubber", sides=8, r1=0.0065)
        part.tube(base_p + np.array([0, 0.030, 0.0]), base_p + np.array([0, 0.032, 0.0]),
                  0.0055, "amber_cap", sides=8)


# ---------------------------------------------------------------------------
# 3. Tandem Cockpit Construction
# ---------------------------------------------------------------------------

def rot_x(deg_a):
    r = math.radians(deg_a)
    c, s = math.cos(r), math.sin(r)
    return np.array([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]])


def rot_y(deg_a):
    r = math.radians(deg_a)
    c, s = math.cos(r), math.sin(r)
    return np.array([[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]])


def rot_z(deg_a):
    r = math.radians(deg_a)
    c, s = math.cos(r), math.sin(r)
    return np.array([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]])


def add_mpd_bezel(p, center, R, scr_w, scr_h, screen_part_name):
    """Sculpted square military MPD housing with 24 soft keys, corner knobs, and screen quad."""
    bz_w, bz_h = scr_w + 0.044, scr_h + 0.044
    p.box(center + R @ np.array([0.0, 0.0, 0.026]), (bz_w * 0.5, bz_h * 0.5, 0.024), "enamel", rot=R)
    strip_t = (bz_w - scr_w) * 0.5
    for s in (-1, 1):
        p.box(center + R @ np.array([0.0, s * (scr_h * 0.5 + strip_t * 0.5), -0.006]),
              (bz_w * 0.5, strip_t * 0.5, 0.009), "charcoal", rot=R)
        p.box(center + R @ np.array([s * (scr_w * 0.5 + strip_t * 0.5), 0.0, -0.006]),
              (strip_t * 0.5, scr_h * 0.5, 0.009), "charcoal", rot=R)
        p.box(center + R @ np.array([0.0, s * (scr_h * 0.5 + 0.0015), -0.007]),
              (scr_w * 0.5 + 0.002, 0.0015, 0.005), "worn_metal", rot=R)
        p.box(center + R @ np.array([s * (scr_w * 0.5 + 0.0015), 0.0, -0.007]),
              (0.0015, scr_h * 0.5 + 0.002, 0.005), "worn_metal", rot=R)

    for k in range(6):
        u = ((k + 0.5) / 6.0 - 0.5) * (scr_w * 0.88)
        v = ((k + 0.5) / 6.0 - 0.5) * (scr_h * 0.88)
        for s in (-1, 1):
            p.box(center + R @ np.array([u, s * (scr_h * 0.5 + strip_t * 0.52), -0.017]),
                  (0.0065, 0.0052, 0.0045), "rubber", rot=R)
            p.box(center + R @ np.array([s * (scr_w * 0.5 + strip_t * 0.52), v, -0.017]),
                  (0.0052, 0.0065, 0.0045), "rubber", rot=R)

    n_front = R @ np.array([0.0, 0.0, -1.0])
    for s in (-1, 1):
        kn = center + R @ np.array([s * (scr_w * 0.5 + strip_t * 0.52), -(scr_h * 0.5 + strip_t * 0.52), -0.014])
        p.tube(kn, kn + n_front * 0.015, 0.0085, "gunmetal", sides=8, r1=0.0072)
        p.tube(kn + n_front * 0.014, kn + n_front * 0.017, 0.0052, "worn_metal", sides=6)
        sc = center + R @ np.array([s * (scr_w * 0.5 + strip_t * 0.55), (scr_h * 0.5 + strip_t * 0.55), -0.014])
        p.screw(sc, n_front, radius=0.0036, depth=0.0014)

    sp = PartBuilder(screen_part_name)
    hw, hh = scr_w * 0.5, scr_h * 0.5
    pts = [
        center + R @ np.array([-hw,  hh, -0.002]),
        center + R @ np.array([ hw,  hh, -0.002]),
        center + R @ np.array([ hw, -hh, -0.002]),
        center + R @ np.array([-hw, -hh, -0.002]),
    ]
    sp.quad(pts, n_front, mat="screen", uv_pts=[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
    return sp


def add_standby_dial(p, center, R, radius, region_name):
    """Recessed circular standby instrument with beveled cylindrical bezel and 4 corner screws."""
    n_front = R @ np.array([0.0, 0.0, -1.0])
    plate_h = radius + 0.005
    p.box(center + R @ np.array([0.0, 0.0, 0.004]), (plate_h, plate_h, 0.005), "enamel", rot=R)
    segs = 20
    r_in, r_mid, r_out = radius * 0.94, radius * 1.04, radius * 1.12
    for i in range(segs):
        a0, a1 = i * math.tau / segs, (i + 1) * math.tau / segs
        ca0, sa0 = math.cos(a0), math.sin(a0)
        ca1, sa1 = math.cos(a1), math.sin(a1)
        p00 = center + R @ np.array([r_in * ca0, r_in * sa0, -0.002])
        p01 = center + R @ np.array([r_in * ca1, r_in * sa1, -0.002])
        p10 = center + R @ np.array([r_mid * ca0, r_mid * sa0, -0.009])
        p11 = center + R @ np.array([r_mid * ca1, r_mid * sa1, -0.009])
        p20 = center + R @ np.array([r_out * ca0, r_out * sa0, -0.004])
        p21 = center + R @ np.array([r_out * ca1, r_out * sa1, -0.004])
        p.quad([p00, p01, p11, p10], n_front, swatch="rubber")
        p.quad([p10, p11, p21, p20], n_front, swatch="charcoal")
    uv_rect = region_uv(region_name)
    u0, v0, u1, v1 = uv_rect
    uc, vc = (u0 + u1) * 0.5, (v0 + v1) * 0.5
    ur, vr = (u1 - u0) * 0.49, (v1 - v0) * 0.49
    c_pt = center + R @ np.array([0.0, 0.0, -0.0025])
    for i in range(segs):
        a0, a1 = i * math.tau / segs, (i + 1) * math.tau / segs
        q0 = center + R @ np.array([r_in * math.cos(a0), r_in * math.sin(a0), -0.0025])
        q1 = center + R @ np.array([r_in * math.cos(a1), r_in * math.sin(a1), -0.0025])
        uv0 = (uc + ur * math.cos(a0), vc - vr * math.sin(a0))
        uv1 = (uc + ur * math.cos(a1), vc - vr * math.sin(a1))
        p.add_tri(c_pt, q0, q1, n_front, n_front, n_front, (uc, vc), uv0, uv1, "plain")
    for sx in (-1, 1):
        for sy in (-1, 1):
            p.screw(center + R @ np.array([sx * (plate_h - 0.0045), sy * (plate_h - 0.0045), -0.001]),
                    n_front, radius=0.0025, depth=0.0011)
    PLACED_PLATES.append((region_name, region_name, np.asarray(center, float), 2 * r_in, 2 * r_in, uv_rect))


def add_gloved_hand_and_arm(part, grip_pt, elbow_pt, side_sign, grip_radius=0.022):
    g = np.asarray(grip_pt, float)
    e = np.asarray(elbow_pt, float)
    palm_c = g + np.array([side_sign * 0.018, -0.008, -0.024])
    part.ellipsoid(palm_c, 0.036, 0.044, 0.042, "glove", segs=10, rings_n=6)
    for i in range(4):
        f_path = [
            palm_c + np.array([side_sign * 0.012, 0.028 - i * 0.018, 0.012]),
            g + np.array([side_sign * (grip_radius + 0.008), 0.026 - i * 0.0185, 0.014]),
            g + np.array([-side_sign * (grip_radius + 0.004), 0.024 - i * 0.0185, 0.022]),
            g + np.array([-side_sign * (grip_radius + 0.008), 0.022 - i * 0.0185, 0.002]),
        ]
        part.sweep(f_path, [0.0095, 0.0092, 0.0084, 0.0074], "glove", sides=6)
    th_path = [
        palm_c + np.array([-side_sign * 0.010, 0.020, 0.008]),
        g + np.array([-side_sign * 0.012, 0.042, -0.014]),
        g + np.array([0.0, 0.050, 0.006]),
    ]
    part.sweep(th_path, [0.0115, 0.0105, 0.0088], "glove", sides=6)
    wrist = palm_c + np.array([side_sign * 0.008, -0.018, -0.036])
    mid_arm = wrist * 0.55 + e * 0.45 + np.array([side_sign * 0.014, -0.010, 0.0])
    part.sweep([palm_c + np.array([0, -0.012, -0.015]), wrist, wrist * 0.82 + e * 0.18],
               [0.035, 0.037, 0.042], "glove", sides=8, oval=(0.95, 1.05))
    part.sweep([wrist * 0.88 + e * 0.12, wrist * 0.78 + e * 0.22],
               [0.043, 0.045], "rubber", sides=8)
    upper_end = e + np.array([side_sign * 0.02, 0.05, -0.18])
    part.sweep([wrist * 0.80 + e * 0.20, mid_arm, e, upper_end],
               [0.044, 0.054, 0.062, 0.068], "suit", sides=10, oval=(0.95, 1.08))


def add_clamped_cable(part, path, radius=0.0085, clamp_indices=(), clamp_normal=(0, 1, 0)):
    """Braided dark rubber cable run with realistic P-clips & end connector collars so cables always go somewhere!"""
    pts = [np.asarray(p, float) for p in path]
    part.sweep(pts, [radius] * len(pts), "rubber", sides=6, caps=True)
    # Metallic connector sleeves at both ends where cable enters bulkhead/junction box
    for a, b in ((pts[0], pts[1]), (pts[-1], pts[-2])):
        d = _unit(b - a)
        part.tube(a, a + d * 0.018, radius * 1.45, "gunmetal", sides=6)
    cn = _unit(clamp_normal)
    for idx in clamp_indices:
        if 0 < idx < len(pts) - 1:
            p = pts[idx]
            d = _unit(pts[idx + 1] - pts[idx - 1])
            part.tube(p - d * 0.005, p + d * 0.005, radius * 1.32, "worn_metal", sides=6)
            part.screw(p + cn * (radius * 1.25), cn, radius=0.0022, depth=0.0010)


def build_cockpit():
    PLACED_PLATES.clear()
    parts = []

    # =========================================================================
    # A. CANOPY FRAME & GLAZING (`frame`)
    # =========================================================================
    frame = PartBuilder("frame")

    R_AFT = (-0.82, 0.43,  0.18, 0.51, -0.32)
    R_TOP = (-0.58, 0.45,  0.39, 0.52, -0.32)
    R_FWD = ( 0.48, 0.46,  0.41, 0.52, -0.35)
    STEP  = ( 1.12, 0.46, -0.05, 0.51, -0.37)
    F_SILL_BACK = (1.12, 0.46, -0.05, 0.50, -0.76)
    F_FWD = ( 2.02, 0.44, -0.04, 0.48, -0.78)
    NOSE  = ( 2.86, 0.34, -0.96, 0.35, -0.96)

    def add_glass_quad(p0, p1, p2, p3, eye_target):
        center = (np.asarray(p0) + np.asarray(p1) + np.asarray(p2) + np.asarray(p3)) * 0.25
        frame.quad([p0, p1, p2, p3], eye_target - center, mat="canopy_glass")

    # Rear upper windscreen & roof
    add_glass_quad(
        (-R_FWD[1], R_FWD[2], R_FWD[0]), (R_FWD[1], R_FWD[2], R_FWD[0]),
        (STEP[1], STEP[2], STEP[0]), (-STEP[1], STEP[2], STEP[0]),
        REAR_EYE,
    )
    spine_w = 0.16
    frame.quad(
        [(-spine_w, R_TOP[2] - 0.01, R_TOP[0]), (spine_w, R_TOP[2] - 0.01, R_TOP[0]),
         (spine_w, R_FWD[2] - 0.01, R_FWD[0]), (-spine_w, R_FWD[2] - 0.01, R_FWD[0])],
        (0, -1, 0), swatch="olive",
    )
    frame.quad(
        [(-spine_w, R_TOP[2] + 0.025, R_TOP[0]), (spine_w, R_TOP[2] + 0.025, R_TOP[0]),
         (spine_w, R_FWD[2] + 0.025, R_FWD[0]), (-spine_w, R_FWD[2] + 0.025, R_FWD[0])],
        (0, 1, 0), swatch="olive",
    )
    for s in (-1, 1):
        add_glass_quad(
            (s * spine_w, R_TOP[2], R_TOP[0]), (s * R_TOP[1], R_TOP[2], R_TOP[0]),
            (s * R_FWD[1], R_FWD[2], R_FWD[0]), (s * spine_w, R_FWD[2], R_FWD[0]),
            REAR_EYE,
        )
        frame.quad(
            [(-R_TOP[1], R_TOP[2], R_TOP[0]), (R_TOP[1], R_TOP[2], R_TOP[0]),
             (R_AFT[1], R_AFT[2], R_AFT[0]), (-R_AFT[1], R_AFT[2], R_AFT[0])],
            (0, -1, 1), swatch="olive",
        )
        frame.quad(
            [(s * R_TOP[1], R_TOP[2], R_TOP[0]), (s * R_AFT[1], R_AFT[2], R_AFT[0]),
             (s * R_AFT[3], R_AFT[4], R_AFT[0]), (s * R_TOP[3], R_TOP[4], R_TOP[0])],
            (-s, 0, 0.3), swatch="olive",
        )
        add_glass_quad(
            (s * R_TOP[1], R_TOP[2], R_TOP[0]), (s * R_FWD[1], R_FWD[2], R_FWD[0]),
            (s * R_FWD[3], R_FWD[4], R_FWD[0]), (s * R_TOP[3], R_TOP[4], R_TOP[0]),
            REAR_EYE,
        )
        add_glass_quad(
            (s * R_FWD[1], R_FWD[2], R_FWD[0]), (s * STEP[1], STEP[2], STEP[0]),
            (s * STEP[3], STEP[4], STEP[0]), (s * R_FWD[3], R_FWD[4], R_FWD[0]),
            REAR_EYE,
        )

    # Front glasshouse
    add_glass_quad(
        (-STEP[1], STEP[2], STEP[0]), (STEP[1], STEP[2], STEP[0]),
        (F_FWD[1], F_FWD[2], F_FWD[0]), (-F_FWD[1], F_FWD[2], F_FWD[0]),
        FRONT_EYE,
    )
    add_glass_quad(
        (-F_FWD[1], F_FWD[2], F_FWD[0]), (F_FWD[1], F_FWD[2], F_FWD[0]),
        (NOSE[1], NOSE[2], NOSE[0]), (-NOSE[1], NOSE[2], NOSE[0]),
        FRONT_EYE,
    )
    for s in (-1, 1):
        add_glass_quad(
            (s * STEP[1], STEP[2], STEP[0]), (s * F_FWD[1], F_FWD[2], F_FWD[0]),
            (s * F_FWD[3], F_FWD[4], F_FWD[0]), (s * F_SILL_BACK[3], F_SILL_BACK[4], F_SILL_BACK[0]),
            FRONT_EYE,
        )
        add_glass_quad(
            (s * F_FWD[1], F_FWD[2], F_FWD[0]), (s * NOSE[1], NOSE[2], NOSE[0]),
            (s * NOSE[3], NOSE[4], NOSE[0]), (s * F_FWD[3], F_FWD[4], F_FWD[0]),
            FRONT_EYE,
        )

    # Canopy frame beams
    frame.beam((-R_TOP[1], R_TOP[2], R_TOP[0]), (R_TOP[1], R_TOP[2], R_TOP[0]), (0, -1, 0.5), 0.036, 0.034, "olive")
    frame.beam((-R_FWD[1], R_FWD[2], R_FWD[0]), (R_FWD[1], R_FWD[2], R_FWD[0]), (0, -0.7, -0.7), 0.034, 0.034, "olive")
    frame.beam((-STEP[1], STEP[2], STEP[0]), (STEP[1], STEP[2], STEP[0]), (0, -0.3, -1.0), 0.024, 0.028, "charcoal", screws=True, screw_step=0.16)
    frame.beam((-F_FWD[1], F_FWD[2], F_FWD[0]), (F_FWD[1], F_FWD[2], F_FWD[0]), (0, -0.7, -0.7), 0.030, 0.030, "olive")
    frame.beam((-NOSE[1], NOSE[2], NOSE[0]), (NOSE[1], NOSE[2], NOSE[0]), (0, 0.5, -1.0), 0.034, 0.034, "charcoal", screws=False)

    for s in (-1, 1):
        frame.beam((s * R_TOP[1], R_TOP[2], R_TOP[0]), (s * R_FWD[1], R_FWD[2], R_FWD[0]), (-s, -0.7, 0), 0.034, 0.034, "olive")
        frame.beam((s * R_FWD[1], R_FWD[2], R_FWD[0]), (s * STEP[1], STEP[2], STEP[0]), (-s, -0.3, -0.7), 0.034, 0.034, "olive")
        frame.beam((s * STEP[1], STEP[2], STEP[0]), (s * F_FWD[1], F_FWD[2], F_FWD[0]), (-s, -0.7, 0), 0.030, 0.030, "olive")
        frame.beam((s * F_FWD[1], F_FWD[2], F_FWD[0]), (s * NOSE[1], NOSE[2], NOSE[0]), (-s, -0.2, -0.7), 0.030, 0.032, "olive")
        frame.beam((s * R_TOP[1], R_TOP[2], R_TOP[0]), (s * R_TOP[3], R_TOP[4], R_TOP[0]), (-s, 0, 0.5), 0.032, 0.032, "olive")
        frame.beam((s * R_FWD[1], R_FWD[2], R_FWD[0]), (s * R_FWD[3], R_FWD[4], R_FWD[0]), (-s, 0, -0.5), 0.032, 0.032, "olive")
        frame.beam((s * STEP[1], STEP[2], STEP[0]), (s * F_SILL_BACK[3], F_SILL_BACK[4], F_SILL_BACK[0]), (-s, 0, -0.4), 0.032, 0.030, "charcoal")
        frame.beam((s * F_FWD[1], F_FWD[2], F_FWD[0]), (s * F_FWD[3], F_FWD[4], F_FWD[0]), (-s, 0, -0.5), 0.030, 0.030, "olive")
        frame.beam((s * spine_w, R_TOP[2], R_TOP[0]), (s * spine_w, R_FWD[2], R_FWD[0]), (-s * 0.2, -1, 0), 0.022, 0.022, "charcoal", screws=False)

    # Grab handles, mirrors, helmet-sight sensor bracket, overhead dome light
    for s in (-1, 1):
        def rear_mullion_pt(y_val):
            f = (0.41 - y_val) / (0.41 - (-0.35))
            return np.array([s * (0.46 + 0.06 * f), y_val, 0.48])
        g_top, g_bot = rear_mullion_pt(0.06), rear_mullion_pt(-0.18)
        g_off = np.array([-s * 0.028, 0.0, -0.018])
        frame.box(g_top, (0.012, 0.014, 0.014), "gunmetal")
        frame.box(g_bot, (0.012, 0.014, 0.014), "gunmetal")
        frame.tube(g_top, g_top + g_off, 0.0085, "gunmetal", sides=6)
        frame.tube(g_bot, g_bot + g_off, 0.0085, "gunmetal", sides=6)
        frame.tube(g_top + g_off, g_bot + g_off, 0.0105, "rubber", sides=8)

        def front_mullion_pt(y_val):
            f = (-0.04 - y_val) / (-0.04 - (-0.78))
            return np.array([s * (0.44 + 0.04 * f), y_val, 2.02])
        fg_top, fg_bot = front_mullion_pt(-0.34), front_mullion_pt(-0.56)
        fg_off = np.array([-s * 0.026, 0.0, -0.016])
        frame.box(fg_top, (0.011, 0.012, 0.012), "gunmetal")
        frame.box(fg_bot, (0.011, 0.012, 0.012), "gunmetal")
        frame.tube(fg_top, fg_top + fg_off, 0.008, "gunmetal", sides=6)
        frame.tube(fg_bot, fg_bot + fg_off, 0.008, "gunmetal", sides=6)
        frame.tube(fg_top + fg_off, fg_bot + fg_off, 0.010, "rubber", sides=8)

    # Rear & front rear-view mirrors
    Rm = rot_y(-22) @ rot_x(-16)
    frame.tube((0.36, 0.39, 0.48), (0.34, 0.31, 0.54), 0.006, "gunmetal", sides=6)
    frame.tube((0.34, 0.31, 0.54), (0.30, 0.25, 0.58), 0.0055, "gunmetal", sides=6)
    m_head = np.array([0.30, 0.25, 0.58])
    frame.box(m_head + Rm @ np.array([0, 0, 0.007]), (0.056, 0.026, 0.007), "charcoal", rot=Rm)
    frame.quad(
        [m_head + Rm @ np.array([sx * 0.050, sy * 0.020, -0.001]) for sx, sy in ((-1, 1), (1, 1), (1, -1), (-1, -1))],
        Rm @ np.array([0, 0, -1]), swatch="mirror",
    )
    fm_head = np.array([0.27, -0.14, 2.07])
    frame.tube((0.30, -0.05, 2.02), fm_head, 0.0055, "gunmetal", sides=6)
    frame.box(fm_head + Rm @ np.array([0, 0, 0.006]), (0.048, 0.022, 0.006), "charcoal", rot=Rm)
    frame.quad(
        [fm_head + Rm @ np.array([sx * 0.042, sy * 0.017, -0.001]) for sx, sy in ((-1, 1), (1, 1), (1, -1), (-1, -1))],
        Rm @ np.array([0, 0, -1]), swatch="mirror",
    )

    # Helmet-sight sensor bracket on rear upper-right rail, cable routed cleanly into aft bow
    bru_p = np.array([0.415, 0.24, -0.18])
    Rb = rot_y(-32)
    frame.tube((0.455, 0.34, -0.18), bru_p, 0.0085, "gunmetal", sides=6)
    frame.box(bru_p, (0.024, 0.020, 0.044), "charcoal", rot=Rb)
    frame.box(bru_p + Rb @ np.array([-0.025, 0.0, 0.014]), (0.004, 0.012, 0.014), "rubber", rot=Rb)
    add_clamped_cable(frame, [bru_p + np.array([0.015, 0.015, -0.03]),
                              np.array([0.450, 0.32, -0.36]),
                              np.array([0.448, 0.37, -0.57])],
                      radius=0.0055, clamp_indices=(1,), clamp_normal=(-1, -0.5, 0))

    # Overhead utility dome light
    frame.box((0.0, 0.378, 0.08), (0.045, 0.016, 0.055), "charcoal")
    frame.box((0.0, 0.361, 0.08), (0.028, 0.003, 0.032), "amber_cap")

    # Inter-cockpit acrylic blast shield
    bs_z0, bs_z1 = 1.035, 1.043
    bs_y0, bs_y1 = -0.35, -0.06
    bs_w = 0.45
    frame.quad([(-bs_w, bs_y1, bs_z0), (bs_w, bs_y1, bs_z0), (bs_w, bs_y0, bs_z0), (-bs_w, bs_y0, bs_z0)],
               (0, 0, -1), mat="canopy_glass")
    frame.quad([(bs_w, bs_y1, bs_z1), (-bs_w, bs_y1, bs_z1), (-bs_w, bs_y0, bs_z1), (bs_w, bs_y0, bs_z1)],
               (0, 0, 1), mat="canopy_glass")
    frame.beam((-bs_w, bs_y1, 1.039), (bs_w, bs_y1, 1.039), (0, -1, 0), 0.018, 0.018, "rubber", screws=False)

    parts.append(frame)

    # =========================================================================
    # B. ENCLOSED TUB (`tub`) — Floors, walls, sills, cables, fitted consoles, seats, pedals
    # =========================================================================
    tub = PartBuilder("tub")

    # --- 1. Rear Cockpit Hull ---
    tub.quad([(-0.52, -0.88, -0.82), (0.52, -0.88, -0.82), (0.52, -0.88, 1.06), (-0.52, -0.88, 1.06)],
             (0, 1, 0), uv_rect=region_uv("floor_tread"))
    tub.quad([(-0.51, -0.88, -0.82), (0.51, -0.88, -0.82), (0.44, 0.19, -0.82), (-0.44, 0.19, -0.82)],
             (0, 0, 1), uv_rect=region_uv("bulkhead"))
    for rx in (-0.34, -0.14, 0.14, 0.34):
        tub.box((rx, -0.36, -0.80), (0.016, 0.48, 0.022), "charcoal")
    tub.box((-0.34, -0.16, -0.75), (0.11, 0.14, 0.06), "panel_slate")
    tub.box((0.34, -0.14, -0.75), (0.10, 0.12, 0.06), "panel_warm")
    tub.tube((0.34, -0.58, -0.73), (0.34, -0.36, -0.73), 0.042, "red_cap", sides=10)

    # Rear Forward Footwell Bulkhead & inter-cockpit divider
    tub.quad([(-0.51, -0.88, 1.05), (0.51, -0.88, 1.05), (0.51, -0.34, 1.05), (-0.51, -0.34, 1.05)],
             (0, 0, -1), uv_rect=region_uv("bulkhead"))
    tub.quad([(0.51, -1.28, 1.08), (-0.51, -1.28, 1.08), (-0.51, -0.34, 1.08), (0.51, -0.34, 1.08)],
             (0, 0, 1), uv_rect=region_uv("bulkhead"))
    tub.box((0.0, -0.362, 0.97), (0.51, 0.012, 0.17), "panel_warm")

    # Rear Side Walls + Ribs + Clamped Cables that terminate into bulkhead junction boxes!
    for s in (-1, 1):
        tub.quad([
            (s * 0.52, -0.88, -0.82), (s * 0.52, -0.88, 1.06),
            (s * 0.52, -0.35, 1.06),  (s * 0.51, -0.32, -0.82),
        ], (-s, 0, 0), uv_rect=region_uv("sidewall"))
        tub.sweep([
            (s * 0.505, -0.325, -0.80), (s * 0.510, -0.338, -0.10),
            (s * 0.512, -0.352,  0.48), (s * 0.506, -0.368,  1.12),
        ], [0.024, 0.024, 0.024, 0.024], "rubber", sides=8, oval=(1.0, 0.85))
        tub.beam((s * 0.522, -0.335, -0.80), (s * 0.522, -0.378, 1.12), (-s, 0.4, 0), 0.024, 0.026, "olive", screws=True, screw_step=0.18)
        for rz in (-0.48, -0.16, 0.16, 0.48, 0.82):
            tub.box((s * 0.502, -0.61, rz), (0.016, 0.25, 0.014), "panel_warm")
        # Junction box at aft bulkhead & forward panel cheek where cable conduits terminate cleanly!
        tub.box((s * 0.485, -0.425, -0.78), (0.024, 0.042, 0.036), "gunmetal")
        tub.box((s * 0.485, -0.440,  0.86), (0.022, 0.038, 0.032), "gunmetal")
        add_clamped_cable(tub, [
            (s * 0.488, -0.415, -0.76), (s * 0.488, -0.420, -0.30),
            (s * 0.488, -0.426,  0.14), (s * 0.488, -0.432,  0.52),
            (s * 0.488, -0.436,  0.84),
        ], radius=0.0095, clamp_indices=(1, 2, 3), clamp_normal=(-s, 0, 0))
        add_clamped_cable(tub, [
            (s * 0.494, -0.440, -0.76), (s * 0.494, -0.446, -0.12),
            (s * 0.494, -0.452,  0.38), (s * 0.494, -0.456,  0.84),
        ], radius=0.0065, clamp_indices=(1, 2), clamp_normal=(-s, 0, 0))

    # Right sidewall slim stitched map pocket tucked cleanly against wall
    tub.box((0.499, -0.460, 0.18), (0.009, 0.042, 0.108), "charcoal")
    tub.quad([
        (0.489, -0.418, 0.288), (0.489, -0.418, 0.072),
        (0.489, -0.502, 0.072), (0.489, -0.502, 0.288),
    ], (-1, 0, 0), uv_rect=region_uv("map_case"))
    tub.box((0.495, -0.413, 0.18), (0.005, 0.012, 0.086), "webbing")
    tub.box((0.488, -0.440, 0.18), (0.003, 0.009, 0.012), "worn_metal")
    # Emergency canopy jettison handle on right sill & latch lever on left sill
    tub.box((0.474, -0.372, 0.50), (0.014, 0.014, 0.048), "hazard")
    tub.tube((0.460, -0.372, 0.465), (0.460, -0.372, 0.535), 0.0065, "worn_metal", sides=6)
    tub.box((-0.474, -0.372, 0.48), (0.014, 0.015, 0.046), "gunmetal")
    tub.tube((-0.460, -0.372, 0.47), (-0.436, -0.360, 0.42), 0.0075, "red_cap", sides=6)

    # --- 2. Rear Left & Right Consoles (broken up with bolted inboard access skirts, cables & true-proportion plates!) ---
    for s in (-1, 1):
        cx = s * 0.415
        # Solid console core recessed slightly behind bolted inboard skirt plates
        tub.box((cx, -0.705, 0.165), (0.102, 0.172, 0.615), "enamel")
        # Inboard console vertical face textured with 3 bolted access hatches + scuffs (NEVER flat single-tone!)
        in_x = cx - s * 0.103
        tub.quad([
            (in_x, -0.535,  0.76), (in_x, -0.535, -0.42),
            (in_x, -0.875, -0.42), (in_x, -0.875,  0.76),
        ], (-s, 0, 0), uv_rect=region_uv("console_skirt"))
        # Lower inboard cable run along kick-strip going cleanly from aft bulkhead into forward panel skirt!
        add_clamped_cable(tub, [
            (in_x - s * 0.008, -0.835, -0.44),
            (in_x - s * 0.008, -0.835,  0.00),
            (in_x - s * 0.008, -0.835,  0.42),
            (in_x - s * 0.008, -0.825,  0.80),
        ], radius=0.0085, clamp_indices=(1, 2), clamp_normal=(-s, 0.3, 0))
        # Padded inboard console edge rail
        tub.tube((s * 0.312, -0.525, -0.44), (s * 0.312, -0.525, 0.77), 0.011, "rubber", sides=8)

    # Rear RIGHT console: 4 distinct true-proportion bolted plates (0.156 x 0.168 m, 14 mm gap between each!)
    Rc_r = rot_z(-10)
    for p_idx, reg in enumerate(("con_r0", "con_r1", "con_r2", "con_r3")):
        pz_c = 0.56 - p_idx * 0.184
        deck_c = np.array([0.410, -0.522, pz_c])
        add_console_panel(tub, f"rear_{reg}", deck_c, Rc_r, 0.156, 0.168, reg)

    # Rear LEFT console:
    #   z = 0.58..0.72 -> angled Keyboard Unit bracket (zero overlap with console plates!)
    #   z = 0.30..0.48 -> dual engine power levers quadrant on fitted plate
    #   z = 0.12, -0.07, -0.26 -> 3 distinct true-proportion bolted plates (con_l1, con_l2, con_l3)
    Rc_l = rot_z(10)
    for p_idx, reg in enumerate(("con_l1", "con_l2", "con_l3")):
        pz_c = 0.12 - p_idx * 0.184
        deck_c = np.array([-0.410, -0.522, pz_c])
        add_console_panel(tub, f"rear_{reg}", deck_c, Rc_l, 0.156, 0.168, reg)
    # Small fitted filler plate under power levers (z = 0.34, panel_slate) + quadrant
    tub.box((-0.410, -0.524, 0.35), (0.080, 0.004, 0.112), "panel_slate", rot=Rc_l)
    quad_c = np.array([-0.414, -0.514, 0.35])
    tub.box(quad_c, (0.046, 0.014, 0.092), "hazard")
    tub.box(quad_c + np.array([0.0, 0.004, 0.0]), (0.032, 0.013, 0.082), "enamel")
    for lx in (-0.429, -0.399):
        base = np.array([lx, -0.504, 0.33])
        top = np.array([lx, -0.442, 0.40])
        tub.tube(base, top, 0.0055, "worn_metal", sides=6)
        tub.tube(top + np.array([-0.012, 0, 0]), top + np.array([0.012, 0, 0]), 0.0095, "rubber", sides=8)
        tub.tube(top + np.array([-0.013, 0, 0]), top + np.array([-0.008, 0, 0]), 0.0105, "hazard", sides=8)

    # Rear Keyboard Unit (KU) mounted on clean angled pedestal strictly BEHIND the keypad face (ZERO clipping!)
    Rku = rot_y(16) @ rot_x(40)
    ku_c = np.array([-0.402, -0.456, 0.615])
    tub.box(ku_c + Rku @ np.array([0.0, -0.008, 0.042]), (0.056, 0.054, 0.024), "panel_warm", rot=Rku)
    place_lettered_plate(tub, "rear_keypad", ku_c, Rku, 0.128, 0.148, "keypad",
                         thick=0.016, backing_swatch="charcoal", screws=True, normal_axis="front")

    # Anti-torque Rudder Pedals (rear footwell)
    for s in (-1, 1):
        px = s * 0.16
        tub.tube((px, -0.88, 0.84), (px, -0.76, 0.80), 0.011, "gunmetal", sides=6)
        tub.box((px, -0.74, 0.79), (0.052, 0.068, 0.012), "worn_metal", rot=rot_x(16))
        tub.box((px, -0.74, 0.777), (0.042, 0.052, 0.004), "rubber", rot=rot_x(16))
        tub.tube((px - 0.05, -0.81, 0.78), (px + 0.05, -0.81, 0.78), 0.008, "gunmetal", sides=6)

    # --- 3. Armoured Rear Seat + Harness + Pilot Legs & Kneeboard ---
    tub.box((0.0, -0.76, -0.05), (0.25, 0.10, 0.28), "charcoal")
    tub.box((0.0, -0.64, -0.03), (0.23, 0.042, 0.25), "seat_cloth")
    Rs = rot_x(-10)
    tub.box((0.0, -0.32, -0.34), (0.25, 0.32, 0.042), "charcoal", rot=Rs)
    tub.box((0.0, -0.31, -0.295), (0.21, 0.28, 0.024), "seat_cloth", rot=Rs)
    for s in (-1, 1):
        tub.box((s * 0.248, -0.32, -0.245), (0.018, 0.24, 0.095), "charcoal", rot=rot_y(-s * 14) @ Rs)
        tub.box((s * 0.232, -0.32, -0.240), (0.012, 0.22, 0.075), "seat_cloth", rot=rot_y(-s * 14) @ Rs)
        tub.sweep([
            np.array([s * 0.245, -0.54, -0.17]),
            np.array([s * 0.245, -0.30, -0.16]),
            np.array([s * 0.240, -0.09, -0.22]),
            np.array([s * 0.220, -0.05, -0.32]),
        ], [0.016, 0.016, 0.015, 0.014], "rubber", sides=6)
        strap = [
            np.array([s * 0.108, -0.05, -0.32]),
            np.array([s * 0.118, -0.03, -0.255]),
            np.array([s * 0.125, -0.18, -0.225]),
            np.array([s * 0.108, -0.44, -0.195]),
        ]
        tub.sweep(strap, [0.020, 0.020, 0.020, 0.020], "webbing", sides=6, oval=(1.15, 0.22))
        bk = np.array([s * 0.122, -0.15, -0.225])
        for dy in (-0.014, 0.014):
            tub.box(bk + np.array([0.0, dy, 0.005]), (0.026, 0.0035, 0.0035), "worn_metal")
        for dx in (-0.024, 0.024):
            tub.box(bk + np.array([dx, 0.0, 0.005]), (0.0035, 0.016, 0.0035), "worn_metal")
    tub.box((0.0, 0.045, -0.35), (0.145, 0.095, 0.032), "charcoal", rot=Rs)
    tub.box((0.0, 0.045, -0.312), (0.128, 0.080, 0.018), "seat_cloth", rot=Rs)
    for dy in (-0.074, 0.074):
        tub.tube((-0.124, 0.045 + dy, -0.300), (0.124, 0.045 + dy, -0.300), 0.009, "rubber", sides=6)
    for sx in (-1, 1):
        tub.tube((sx * 0.124, -0.029, -0.300), (sx * 0.124, 0.119, -0.300), 0.009, "rubber", sides=6)

    for s in (-1, 1):
        thigh = [
            np.array([s * 0.135, -0.585, -0.12]),
            np.array([s * 0.145, -0.575,  0.14]),
            np.array([s * 0.150, -0.595,  0.38]),
            np.array([s * 0.152, -0.740,  0.56]),
            np.array([s * 0.155, -0.820,  0.72]),
        ]
        tub.sweep(thigh, [0.095, 0.088, 0.076, 0.062, 0.056], "suit", sides=8, oval=(1.05, 0.92))
        tub.box((s * 0.158, -0.81, 0.74), (0.052, 0.048, 0.095), "rubber", rot=rot_x(18))

    # Kneeboard strapped cleanly ON TOP of left thigh (lifted +14 mm so thigh never pokes through!)
    Rkb = rot_y(4) @ rot_x(72)
    kb_c = np.array([-0.128, -0.474, 0.278])
    place_lettered_plate(tub, "rear_kneeboard", kb_c, Rkb, 0.132, 0.174, "kneeboard",
                         thick=0.008, backing_swatch="charcoal", screws=False, normal_axis="front")

    # --- 4. Front Cockpit Enclosed Hull (z = +1.08..+2.86, y = -1.28..-0.76) ---
    tub.quad([(-0.50, -1.28, 1.08), (0.50, -1.28, 1.08), (0.36, -1.28, 2.86), (-0.36, -1.28, 2.86)],
             (0, 1, 0), uv_rect=region_uv("floor_tread"))
    tub.quad([(-0.36, -1.28, 2.86), (0.36, -1.28, 2.86), (0.35, -0.95, 2.86), (-0.35, -0.95, 2.86)],
             (0, 0, -1), swatch="charcoal")
    # Sloped upper nose deck broken into fitted plates with seam strips & screws
    tub.quad([(-0.46, -0.73, 2.26), (0.46, -0.73, 2.26), (0.35, -0.96, 2.86), (-0.35, -0.96, 2.86)],
             (0, 1, -0.3), uv_rect=region_uv("panel_plates"))
    for s in (-1, 1):
        tub.quad([
            (s * 0.50, -1.28, 1.08), (s * 0.48, -1.28, 2.02),
            (s * 0.48, -0.78, 2.02), (s * 0.50, -0.76, 1.08),
        ], (-s, 0, 0), uv_rect=region_uv("sidewall"))
        tub.quad([
            (s * 0.48, -1.28, 2.02), (s * 0.35, -1.28, 2.86),
            (s * 0.35, -0.96, 2.86), (s * 0.48, -0.78, 2.02),
        ], (-s, 0, -0.15), swatch="panel_warm")
        tub.sweep([
            (s * 0.492, -0.760, 1.12), (s * 0.474, -0.780, 2.02), (s * 0.350, -0.958, 2.85),
        ], [0.022, 0.022, 0.020], "rubber", sides=8)
        tub.beam((s * 0.505, -0.768, 1.12), (s * 0.488, -0.788, 2.02), (-s, 0.4, 0), 0.022, 0.024, "olive", screws=True, screw_step=0.18)
        for rz in (1.35, 1.65, 1.95):
            tub.box((s * 0.478, -1.03, rz), (0.015, 0.24, 0.014), "panel_warm")
        # Front sidewall cable conduit terminating cleanly into aft divider & front panel cheek!
        tub.box((s * 0.468, -0.84, 1.11), (0.020, 0.032, 0.028), "gunmetal")
        tub.box((s * 0.456, -0.86, 2.16), (0.020, 0.032, 0.028), "gunmetal")
        add_clamped_cable(tub, [
            (s * 0.466, -0.84, 1.13), (s * 0.462, -0.848, 1.50),
            (s * 0.458, -0.855, 1.84), (s * 0.456, -0.860, 2.15),
        ], radius=0.0085, clamp_indices=(1, 2), clamp_normal=(-s, 0, 0))

        # Front consoles with bolted inboard skirt + kick-strip cable!
        cx = s * 0.39
        tub.box((cx, -1.11, 1.64), (0.092, 0.168, 0.52), "enamel")
        in_x = cx - s * 0.093
        tub.quad([
            (in_x, -0.945, 2.14), (in_x, -0.945, 1.14),
            (in_x, -1.275, 1.14), (in_x, -1.275, 2.14),
        ], (-s, 0, 0), uv_rect=region_uv("console_skirt"))
        add_clamped_cable(tub, [
            (in_x - s * 0.007, -1.23, 1.14), (in_x - s * 0.007, -1.23, 1.62), (in_x - s * 0.007, -1.22, 2.16),
        ], radius=0.0075, clamp_indices=(1,), clamp_normal=(-s, 0.3, 0))
        tub.tube((s * 0.296, -0.935, 1.14), (s * 0.296, -0.935, 2.15), 0.010, "rubber", sides=6)
        # Front rudder pedals
        tub.box((s * 0.15, -1.14, 2.38), (0.048, 0.062, 0.012), "worn_metal", rot=rot_x(16))

    # Front RIGHT console: 3 clean true-proportion panels (0.148 x 0.160 m, 0.4% match to atlas!)
    for p_idx, reg in enumerate(("con_r0", "con_r1", "con_r2")):
        pz_c = 1.98 - p_idx * 0.176
        add_console_panel(tub, f"front_{reg}", np.array([0.386, -0.934, pz_c]), rot_z(-10), 0.148, 0.160, reg)
    # Front LEFT console: forward end reserved for front KU pedestal (z=1.98), fitted switch filler at z=1.83, 2 panels behind!
    for p_idx, reg in enumerate(("con_l1", "con_l2")):
        pz_c = 1.65 - p_idx * 0.176
        add_console_panel(tub, f"front_{reg}", np.array([-0.386, -0.934, pz_c]), rot_z(10), 0.148, 0.160, reg)
    # Bolted access plate between front KU and LIGHTING (no bare dark gap!)
    fl_mid = np.array([-0.386, -0.933, 1.825])
    tub.box(fl_mid, (0.072, 0.004, 0.068), "panel_warm", rot=rot_z(10), top_uv=region_uv("panel_plates"))
    for sx in (-0.060, 0.060):
        for sz in (-0.055, 0.055):
            tub.screw(fl_mid + rot_z(10) @ np.array([sx, 0.004, sz]), rot_z(10) @ np.array([0, 1, 0]), radius=0.0024, depth=0.0010)
    # Front filler plates aft of consoles
    tub.box((-0.386, -0.936, 1.30), (0.074, 0.004, 0.105), "panel_slate", rot=rot_z(10))
    tub.box((0.386, -0.936, 1.32), (0.074, 0.004, 0.11), "panel_warm", rot=rot_z(-10))

    # Front Armoured Seat & CPG thighs
    tub.box((0.0, -1.16, 1.48), (0.24, 0.10, 0.26), "charcoal")
    tub.box((0.0, -1.04, 1.49), (0.22, 0.04, 0.24), "seat_cloth")
    tub.box((0.0, -0.74, 1.19), (0.25, 0.32, 0.044), "charcoal", rot=Rs)
    tub.box((0.0, -0.73, 1.24), (0.21, 0.28, 0.026), "seat_cloth", rot=Rs)
    tub.box((0.0, -0.40, 1.18), (0.13, 0.09, 0.044), "charcoal", rot=Rs)
    tub.box((0.0, -0.40, 1.23), (0.11, 0.075, 0.028), "seat_cloth", rot=Rs)
    for s in (-1, 1):
        tub.box((s * 0.245, -0.72, 1.29), (0.022, 0.26, 0.11), "olive", rot=rot_y(-s * 12) @ Rs)
        f_thigh = [
            np.array([s * 0.13, -0.99, 1.38]),
            np.array([s * 0.14, -0.98, 1.66]),
            np.array([s * 0.145, -1.02, 1.92]),
            np.array([s * 0.15, -1.16, 2.18]),
        ]
        tub.sweep(f_thigh, [0.092, 0.084, 0.072, 0.058], "suit", sides=8)

    parts.append(tub)

    # =========================================================================
    # C. REAR INSTRUMENT PANEL (`panel`) — Fitted Plates, Breakers, Data Plate, Real Glare Shield
    # =========================================================================
    panel = PartBuilder("panel")
    Rp = rot_x(-12)
    p_orig = np.array([0.0, -0.43, 0.72])
    n_p = Rp @ np.array([0.0, 0.0, -1.0])

    # Recessed dark structural shadow-gap backing strictly BELOW the glare shield underside!
    panel.box(p_orig + Rp @ np.array([0.0, -0.022, 0.088]), (0.492, 0.155, 0.068), "enamel", rot=Rp)
    panel.box((0.0, -0.68, 0.84), (0.482, 0.140, 0.115), "enamel")
    # Side cheeks joining glare shield cleanly down to side sills (top strictly below glare shield edge!)
    for s in (-1, 1):
        panel.box((s * 0.486, -0.342, 0.775), (0.024, 0.068, 0.115), "panel_warm")

    # Fitted modular faceplates across the main panel (with real 3-4 mm dark shadow gaps & varied greys!)
    # Upper eyebrow carrier plate (tucked cleanly under rolled glare shield overhang)
    add_fitted_plate(panel, p_orig + Rp @ np.array([0.0, 0.122, 0.003]), Rp, 0.940, 0.072, "panel_slate", thick=0.006, screws=True)
    # Left & right MPD mounting sub-plates (charcoal) + outboard cheek plates (panel_warm)
    add_fitted_plate(panel, p_orig + Rp @ np.array([-0.228, -0.024, 0.003]), Rp, 0.236, 0.220, "charcoal", thick=0.006, screws=True)
    add_fitted_plate(panel, p_orig + Rp @ np.array([ 0.228, -0.024, 0.003]), Rp, 0.236, 0.220, "charcoal", thick=0.006, screws=True)
    add_fitted_plate(panel, p_orig + Rp @ np.array([-0.412, -0.024, 0.003]), Rp, 0.122, 0.220, "panel_warm", thick=0.006, screws=True, textured=True)
    add_fitted_plate(panel, p_orig + Rp @ np.array([ 0.412, -0.024, 0.003]), Rp, 0.122, 0.220, "panel_warm", thick=0.006, screws=True, textured=True)
    # Center standby-instrument sub-plate (panel_slate with subtle wear!)
    add_fitted_plate(panel, p_orig + Rp @ np.array([0.0, -0.024, 0.002]), Rp, 0.208, 0.220, "panel_slate", thick=0.006, screws=True, textured=True)

    # Lower knee-skirt split into 3 distinct fitted plates:
    #   Left: Fuel/Hyd/Test aux panel + toggle switches
    #   Center: Recessed bay with riveted brushed-aluminum Airframe Data Plate + under-panel cable loom!
    #   Right: Circuit Breaker Panel with 12 physical white-collared push-pull breakers!
    Rsk = rot_x(-8)
    sk_y, sk_z = -0.595, 0.722
    add_fitted_plate(panel, np.array([-0.388, sk_y, sk_z]), Rsk, 0.165, 0.118, "panel_slate", thick=0.006, screws=True)
    place_lettered_plate(panel, "rear_lower_aux_l", np.array([-0.215, sk_y, sk_z - 0.003]), Rsk,
                         0.156, 0.089, "lower_aux_l", thick=0.005, backing_swatch="enamel", screws=True)
    for k in range(4):
        tx = -0.215 + (-0.055 + k * 0.037)
        tp = np.array([tx, sk_y + 0.004, sk_z - 0.004])
        panel.tube(tp, tp + Rsk @ np.array([0, 0, -0.011]), 0.0024, "worn_metal", sides=6)

    # Center lower recessed panel + Riveted Airframe Data Plate!
    add_fitted_plate(panel, np.array([0.0, sk_y, sk_z + 0.004]), Rsk, 0.240, 0.118, "panel_warm", thick=0.006, screws=True, textured=True)
    place_lettered_plate(panel, "rear_data_plate", np.array([0.0, sk_y + 0.008, sk_z - 0.002]), Rsk,
                         0.120, 0.064, "data_plate", thick=0.003, backing_swatch="gunmetal", screws=False)

    # Right lower Circuit Breaker Row (12 physical breakers!) + outer cheek plate
    add_breaker_panel(panel, "rear_breakers", np.array([0.215, sk_y, sk_z - 0.003]), Rsk, 0.156, 0.092)
    add_fitted_plate(panel, np.array([0.388, sk_y, sk_z]), Rsk, 0.165, 0.118, "panel_slate", thick=0.006, screws=True)

    # Under-panel braided avionics cable looms curving cleanly from center bulkhead plug into both console walls!
    panel.box((0.0, -0.665, 0.755), (0.045, 0.016, 0.022), "gunmetal")
    for s in (-1, 1):
        add_clamped_cable(panel, [
            (s * 0.035, -0.665, 0.755),
            (s * 0.160, -0.668, 0.742),
            (s * 0.295, -0.672, 0.752),
            (s * 0.320, -0.675, 0.775),
        ], radius=0.009, clamp_indices=(1, 2), clamp_normal=(0, -1, -0.4))

    # --- REAL REAR GLARE SHIELD ---
    # Crowned thin padded cover, rolled front lip, stitched seam, EUFD sight cut-out, screws, 2 louvered vents, standby compass & scuffs!
    add_glare_shield(panel, half_w=0.495, y_edge=-0.256, crown_h=0.018,
                     z_aft=0.654, z_fwd=0.905, cutout_w=0.106, cutout_depth=0.028,
                     compass_x=0.132, is_front=False)

    # Eyebrow Warning / Fire Handles (left) & Jettison Plate (right) — exact true-proportion plates!
    Reb = rot_x(-14)
    eb_l = np.array([-0.268, -0.300, 0.692])
    place_lettered_plate(panel, "rear_eyebrow_l", eb_l, Reb, 0.260, 0.056, "eyebrow_l",
                         thick=0.014, backing_swatch="enamel", screws=False)
    # 3D red fire pull-handles aligned EXACTLY with the 3 fire bays inside eyebrow_l!
    # Bay centers in 520px are x=235, 340, 445 -> u_frac = 0.452, 0.654, 0.856 -> lx = (u - 0.5) * 0.260
    for u_bay in (235 / 520.0, 340 / 520.0, 445 / 520.0):
        lx = (u_bay - 0.5) * 0.260
        hp = eb_l + Reb @ np.array([lx, 0.004, -0.009])
        panel.box(hp, (0.017, 0.012, 0.009), "red_cap", rot=Reb)
        panel.box(hp + Reb @ np.array([0, 0, 0.006]), (0.020, 0.015, 0.003), "hazard", rot=Reb)

    eb_r = np.array([0.272, -0.300, 0.692])
    place_lettered_plate(panel, "rear_eyebrow_r", eb_r, Reb, 0.250, 0.056, "eyebrow_r",
                         thick=0.014, backing_swatch="hazard", screws=False)

    # EUFD (`screen_upfront_l`) centered neatly in the glare shield cut-out!
    eufd_c = np.array([0.0, -0.300, 0.690])
    panel.box(eufd_c + Reb @ np.array([0, 0, 0.018]), (0.096, 0.036, 0.016), "enamel", rot=Reb)
    for s in (-1, 1):
        panel.box(eufd_c + Reb @ np.array([0.0, s * 0.031, -0.004]), (0.094, 0.005, 0.006), "charcoal", rot=Reb)
        panel.box(eufd_c + Reb @ np.array([s * 0.090, 0.0, -0.004]), (0.006, 0.031, 0.006), "charcoal", rot=Reb)
    for ky in (-0.016, 0.0, 0.016):
        panel.box(eufd_c + Reb @ np.array([0.082, ky, -0.008]), (0.006, 0.006, 0.005), "rubber", rot=Reb)
    scr_eufd = PartBuilder("screen_upfront_l")
    scr_eufd.quad(
        [eufd_c + Reb @ np.array([sx * 0.076 - 0.006, sy * 0.025, -0.002]) for sx, sy in ((-1, 1), (1, 1), (1, -1), (-1, -1))],
        Reb @ np.array([0, 0, -1]), mat="screen", uv_pts=[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
    )

    # Two square MPDs (bezels kept exact same size!)
    mpd_l_c = p_orig + Rp @ np.array([-0.228, -0.024, 0.0])
    mpd_r_c = p_orig + Rp @ np.array([ 0.228, -0.024, 0.0])
    scr_left = add_mpd_bezel(panel, mpd_l_c, Rp, 0.172, 0.172, "screen_left")
    scr_main = add_mpd_bezel(panel, mpd_r_c, Rp, 0.172, 0.172, "screen_main")

    # Center Standby Instruments + single crisp true-proportion Operating Limits placard!
    add_standby_dial(panel, p_orig + Rp @ np.array([ 0.000,  0.044, -0.004]), Rp, 0.035, "dial_att")
    add_standby_dial(panel, p_orig + Rp @ np.array([-0.040, -0.034, -0.004]), Rp, 0.029, "dial_ias")
    add_standby_dial(panel, p_orig + Rp @ np.array([ 0.040, -0.034, -0.004]), Rp, 0.029, "dial_alt")
    place_lettered_plate(panel, "rear_center_limits", p_orig + Rp @ np.array([0.0, -0.104, -0.004]), Rp,
                         0.140, 0.048, "center_limits", thick=0.002, backing_swatch="enamel", screws=False)

    parts.extend([panel, scr_left, scr_main, scr_eufd])

    # =========================================================================
    # D. MOVING REAR CONTROLS WITH GLOVED HANDS & SLEEVED FOREARMS
    # =========================================================================
    stick_pivot = np.array([0.0, -0.84, 0.44])
    stick = PartBuilder("stick", pivot=stick_pivot)
    stick.sweep([
        stick_pivot + np.array([0, -0.04, 0]),
        stick_pivot + np.array([0,  0.01, -0.01]),
        stick_pivot + np.array([0,  0.05, -0.015]),
        stick_pivot + np.array([0,  0.09, -0.02]),
    ], [0.056, 0.046, 0.036, 0.024], "rubber", sides=10)
    shaft = [
        stick_pivot + np.array([0.0,   0.06, -0.015]),
        stick_pivot + np.array([0.005, 0.18, -0.045]),
        stick_pivot + np.array([0.015, 0.29, -0.068]),
        stick_pivot + np.array([0.018, 0.35, -0.072]),
    ]
    stick.sweep(shaft, [0.015, 0.014, 0.014, 0.016], "charcoal", sides=8)
    grip_c = np.array([0.020, -0.455, 0.365])
    stick.sweep([
        grip_c + np.array([0.0, -0.055,  0.006]),
        grip_c + np.array([0.0, -0.010,  0.000]),
        grip_c + np.array([0.0,  0.038, -0.006]),
        grip_c + np.array([0.0,  0.058, -0.016]),
    ], [0.020, 0.023, 0.026, 0.020], "rubber", sides=10, oval=(0.88, 1.12))
    stick.box(grip_c + np.array([-0.006, 0.052, -0.010]), (0.016, 0.014, 0.018), "charcoal")
    stick.tube(grip_c + np.array([-0.008, 0.058, -0.026]), grip_c + np.array([-0.008, 0.060, -0.036]), 0.009, "gunmetal", sides=6, r1=0.011)
    stick.tube(grip_c + np.array([0.012, 0.048, -0.024]), grip_c + np.array([0.012, 0.048, -0.033]), 0.0065, "red_cap", sides=6)
    stick.box(grip_c + np.array([0.0, 0.014, 0.024]), (0.006, 0.018, 0.008), "worn_metal")
    add_gloved_hand_and_arm(stick, grip_c, np.array([0.23, -0.53, 0.02]), side_sign=1, grip_radius=0.022)
    parts.append(stick)

    # Collective lever on left — elbow routed slightly outboard so forearm clears kneeboard cleanly!
    lever_pivot = np.array([-0.31, -0.58, 0.00])
    lever = PartBuilder("lever", pivot=lever_pivot)
    lever.sweep([
        lever_pivot + np.array([0, -0.03, -0.04]),
        lever_pivot + np.array([0,  0.02,  0.04]),
        lever_pivot + np.array([0.01, 0.05, 0.14]),
    ], [0.036, 0.028, 0.020], "rubber", sides=8)
    l_grip = np.array([-0.268, -0.455, 0.425])
    lever.tube(lever_pivot + np.array([0.01, 0.045, 0.12]), l_grip + np.array([0.0, -0.02, -0.04]), 0.015, "charcoal", sides=8)
    lever.tube(l_grip + np.array([-0.012, -0.018, -0.048]), l_grip + np.array([0.015, 0.006, 0.044]), 0.020, "rubber", sides=8)
    Rmh = rot_y(18) @ rot_x(-22)
    mh_c = l_grip + np.array([0.024, 0.032, 0.048])
    lever.box(mh_c, (0.032, 0.020, 0.028), "charcoal", rot=Rmh)
    for sx in (-0.016, 0.0, 0.016):
        lever.tube(mh_c + Rmh @ np.array([sx, 0.009, -0.026]),
                   mh_c + Rmh @ np.array([sx, 0.011, -0.034]), 0.005, "gunmetal", sides=6)
    lever.tube(mh_c + Rmh @ np.array([0.018, 0.020, -0.010]),
               mh_c + Rmh @ np.array([0.018, 0.028, -0.010]), 0.006, "red_cap", sides=6)
    add_gloved_hand_and_arm(lever, l_grip, np.array([-0.348, -0.525, 0.00]), side_sign=-1, grip_radius=0.021)
    parts.append(lever)

    # =========================================================================
    # E. FRONT CPG STATION (`grips`) — Fitted Plates, Breakers, Data Plate, Real Front Glare Shield
    # =========================================================================
    grips = PartBuilder("grips")
    Rf = rot_x(-14)
    fp_orig = np.array([0.0, -0.87, 2.16])

    # Recessed dark structural backing strictly BELOW front glare shield underside!
    grips.box(fp_orig + Rf @ np.array([0.0, -0.026, 0.088]), (0.462, 0.145, 0.064), "enamel", rot=Rf)
    grips.box((0.0, -1.11, 2.27), (0.442, 0.150, 0.100), "enamel")
    for s in (-1, 1):
        grips.box((s * 0.456, -0.802, 2.195), (0.022, 0.060, 0.105), "panel_warm")

    # Fitted front panel sub-plates with real shadow gaps, screws & varied greys!
    add_fitted_plate(grips, fp_orig + Rf @ np.array([0.0, 0.112, 0.003]), Rf, 0.880, 0.066, "panel_slate", thick=0.006, screws=True)
    add_fitted_plate(grips, fp_orig + Rf @ np.array([-0.268, -0.022, 0.003]), Rf, 0.210, 0.192, "charcoal", thick=0.006, screws=True)
    add_fitted_plate(grips, fp_orig + Rf @ np.array([ 0.268, -0.022, 0.003]), Rf, 0.210, 0.192, "charcoal", thick=0.006, screws=True)
    add_fitted_plate(grips, fp_orig + Rf @ np.array([ 0.000, -0.022, 0.003]), Rf, 0.304, 0.192, "panel_warm", thick=0.006, screws=True, textured=True)
    add_fitted_plate(grips, fp_orig + Rf @ np.array([-0.412, -0.022, 0.003]), Rf, 0.068, 0.192, "panel_slate", thick=0.006, screws=True)
    add_fitted_plate(grips, fp_orig + Rf @ np.array([ 0.412, -0.022, 0.003]), Rf, 0.068, 0.192, "panel_slate", thick=0.006, screws=True)

    # Front lower knee skirt split into 3 distinct fitted plates (Aux optics, Data plate, Breakers!) + under-panel cables!
    fsk_y, fsk_z = -1.035, 2.180
    place_lettered_plate(grips, "front_aux_plate", np.array([-0.245, fsk_y, fsk_z]), Rsk,
                         0.140, 0.064, "front_aux", thick=0.005, backing_swatch="enamel", screws=True)
    add_fitted_plate(grips, np.array([0.0, fsk_y, fsk_z + 0.004]), Rsk, 0.240, 0.100, "panel_slate", thick=0.006, screws=True, textured=True)
    place_lettered_plate(grips, "front_data_plate", np.array([0.0, fsk_y + 0.004, fsk_z - 0.002]), Rsk,
                         0.120, 0.064, "data_plate", thick=0.003, backing_swatch="gunmetal", screws=False)
    add_breaker_panel(grips, "front_breakers", np.array([0.245, fsk_y, fsk_z]), Rsk, 0.156, 0.092)
    # Under-panel front cable loom
    grips.box((0.0, -1.095, 2.210), (0.042, 0.014, 0.020), "gunmetal")
    for s in (-1, 1):
        add_clamped_cable(grips, [
            (s * 0.032, -1.095, 2.210), (s * 0.165, -1.100, 2.195), (s * 0.305, -1.102, 2.210),
        ], radius=0.008, clamp_indices=(1,), clamp_normal=(0, -1, -0.4))

    # --- REAL FRONT GLARE SHIELD ---
    # Crowned padded cover, rolled lip, stitched seam, TEDAC sight cut-out, screws, 2 air vents, sensor box & scuffs!
    add_glare_shield(grips, half_w=0.465, y_edge=-0.722, crown_h=0.016,
                     z_aft=2.088, z_fwd=2.295, cutout_w=0.102, cutout_depth=0.024,
                     compass_x=0.138, is_front=True)

    # Front eyebrow fire handles (with physical 3D pull-handles!) & jettison strip — lowered 5 mm clear of lip shadow!
    feb_l = np.array([-0.240, -0.758, 2.115])
    place_lettered_plate(grips, "front_eyebrow_l", feb_l, Reb, 0.232, 0.050, "eyebrow_l",
                         thick=0.012, backing_swatch="enamel", screws=False)
    for u_bay in (235 / 520.0, 340 / 520.0, 445 / 520.0):
        lx = (u_bay - 0.5) * 0.232
        hp = feb_l + Reb @ np.array([lx, 0.003, -0.008])
        grips.box(hp, (0.015, 0.011, 0.008), "red_cap", rot=Reb)
        grips.box(hp + Reb @ np.array([0, 0, 0.005]), (0.018, 0.013, 0.003), "hazard", rot=Reb)

    feb_r = np.array([0.244, -0.758, 2.115])
    place_lettered_plate(grips, "front_eyebrow_r", feb_r, Reb, 0.223, 0.050, "eyebrow_r",
                         thick=0.012, backing_swatch="hazard", screws=False)

    # Central TEDAC Display (`screen_right`) with sleek beveled sunshade visor (no bulky block!)
    tedac_c = np.array([0.0, -0.850, 2.055])
    scr_tedac = add_mpd_bezel(grips, tedac_c, Rf, 0.138, 0.138, "screen_right")
    # Slim hooded visor lip wrapping top & upper sides of TEDAC bezel
    grips.box(tedac_c + Rf @ np.array([0.0, 0.095, -0.018]), (0.092, 0.004, 0.022), "rubber", rot=Rf)
    for s in (-1, 1):
        grips.box(tedac_c + Rf @ np.array([s * 0.092, 0.068, -0.018]), (0.004, 0.028, 0.020), "rubber", rot=Rf)

    # Front Left Engine MPD (`screen_lower`) & Front Right Flight MPD (`screen_upfront_r`)
    f_mpd_l = fp_orig + Rf @ np.array([-0.268, -0.022, 0.0])
    f_mpd_r = fp_orig + Rf @ np.array([ 0.268, -0.022, 0.0])
    scr_f_eng = add_mpd_bezel(grips, f_mpd_l, Rf, 0.132, 0.132, "screen_lower")
    scr_f_flt = add_mpd_bezel(grips, f_mpd_r, Rf, 0.132, 0.132, "screen_upfront_r")

    # TEDAC Left & Right Handgrips + CPG Gloved Hands & Forearms
    grips.tube((-0.19, -0.94, 2.06), (0.19, -0.94, 2.06), 0.018, "gunmetal", sides=8)
    for s in (-1, 1):
        gx = s * 0.165
        grips.tube((gx, -0.94, 2.04), (gx, -0.815, 2.01), 0.016, "charcoal", sides=8)
        grips.sweep([
            np.array([gx, -0.92, 2.035]), np.array([gx, -0.865, 2.015]), np.array([gx, -0.815, 2.005]),
        ], [0.022, 0.024, 0.026], "rubber", sides=8)
        grips.box((gx, -0.795, 2.002), (0.022, 0.016, 0.020), "charcoal")
        grips.tube((gx - s * 0.008, -0.792, 1.982), (gx - s * 0.008, -0.792, 1.972), 0.007, "red_cap", sides=6)
        add_gloved_hand_and_arm(grips, np.array([gx, -0.865, 2.01]), np.array([s * 0.25, -0.97, 1.62]), side_sign=s, grip_radius=0.023)

    # Front KU mounted on clean angled pedestal strictly BEHIND the keypad face (ZERO clipping!)
    f_ku = np.array([-0.372, -0.875, 1.980])
    grips.box(f_ku + Rku @ np.array([0.0, -0.008, 0.040]), (0.052, 0.050, 0.022), "panel_warm", rot=Rku)
    place_lettered_plate(grips, "front_keypad", f_ku, Rku, 0.120, 0.138, "keypad",
                         thick=0.016, backing_swatch="charcoal", screws=True, normal_axis="front")

    parts.extend([grips, scr_tedac, scr_f_eng, scr_f_flt])

    # =========================================================================
    # F. CREW HEADS (`helmet`, `rear_head`)
    # =========================================================================
    front_crew = PartBuilder("helmet")
    fc = FRONT_EYE + np.array([0.0, 0.01, -0.02])
    front_crew.ellipsoid((0.0, -0.74, 1.38), 0.21, 0.20, 0.14, "suit", segs=12, rings_n=6)
    for s in (-1, 1):
        front_crew.ellipsoid((s * 0.19, -0.64, 1.39), 0.085, 0.085, 0.095, "suit", segs=8, rings_n=5)
        front_crew.sweep([
            np.array([s * 0.10, -0.58, 1.33]), np.array([s * 0.11, -0.56, 1.44]), np.array([s * 0.11, -0.78, 1.50]),
        ], [0.022, 0.022, 0.022], "webbing", sides=6, oval=(1.2, 0.35))
    front_crew.tube((0.0, -0.58, 1.42), (0.0, -0.49, 1.46), 0.064, "charcoal", sides=8)
    front_crew.ellipsoid(fc, 0.132, 0.148, 0.155, "olive", segs=14, rings_n=9)
    front_crew.ellipsoid(fc + np.array([0.0, 0.032, 0.075]), 0.134, 0.072, 0.095, "charcoal", segs=12, rings_n=6)
    front_crew.ellipsoid(fc + np.array([0.0, -0.008, 0.095]), 0.128, 0.056, 0.075, "rubber", segs=12, rings_n=5, mat="visor")
    for s in (-1, 1):
        front_crew.ellipsoid(fc + np.array([s * 0.128, -0.022, -0.005]), 0.028, 0.058, 0.055, "charcoal", segs=8, rings_n=5)
    front_crew.box(fc + np.array([0.145, -0.015, 0.035]), (0.016, 0.018, 0.048), "gunmetal")
    front_crew.tube(fc + np.array([0.145, -0.018, 0.075]), fc + np.array([0.075, -0.012, 0.165]), 0.007, "worn_metal", sides=6)
    for s in (-1, 1):
        front_crew.box(fc + np.array([s * 0.052, 0.065, -0.142]), (0.018, 0.048, 0.006), "worn_metal", rot=rot_x(24))
    parts.append(front_crew)

    rear_crew = PartBuilder("rear_head")
    rc = np.array([0.0, 0.01, -0.03])
    rear_crew.ellipsoid((0.0, -0.34, -0.12), 0.21, 0.20, 0.14, "suit", segs=10, rings_n=6)
    for s in (-1, 1):
        rear_crew.ellipsoid((s * 0.19, -0.24, -0.10), 0.085, 0.085, 0.095, "suit", segs=8, rings_n=5)
    rear_crew.tube((0.0, -0.18, -0.07), (0.0, -0.08, -0.04), 0.064, "charcoal", sides=8)
    rear_crew.ellipsoid(rc, 0.132, 0.148, 0.155, "olive", segs=14, rings_n=8)
    rear_crew.ellipsoid(rc + np.array([0.0, 0.032, 0.075]), 0.134, 0.072, 0.095, "charcoal", segs=10, rings_n=5)
    rear_crew.ellipsoid(rc + np.array([0.0, -0.008, 0.095]), 0.128, 0.056, 0.075, "rubber", segs=10, rings_n=5, mat="visor")
    parts.append(rear_crew)

    return parts


# ---------------------------------------------------------------------------
# 4. Strict Verification Checks: Plates, Shell, Window Share, Triangles
# ---------------------------------------------------------------------------

def verify_plates():
    """Stop the build if ANY lettered plate's U/V texel scales differ by > 5% or
    if any plate within 0.8 m of either eye has < 1,500 px/m."""
    print(f"plate check ({len(PLACED_PLATES)} lettered plates):")
    for label, reg, center, phys_w, phys_h, (u0, v0, u1, v1) in PLACED_PLATES:
        u_px = abs(u1 - u0) * TEX
        v_px = abs(v1 - v0) * TEX
        ppm_u = u_px / phys_w
        ppm_v = v_px / phys_h
        diff = abs(ppm_u - ppm_v) / max(ppm_u, ppm_v)
        d_eye = min(float(np.linalg.norm(center - REAR_EYE)), float(np.linalg.norm(center - FRONT_EYE)))
        print(f"  {label:20s} {phys_w*1000:5.1f}x{phys_h*1000:5.1f} mm  "
              f"ppm=({ppm_u:6.0f},{ppm_v:6.0f})  diff={diff*100:4.2f}%  d_eye={d_eye:.2f} m")
        if diff > 0.05:
            raise AssertionError(f"Plate '{label}' ({reg}) scale mismatch {diff*100:.2f}% > 5%: "
                                 f"ppm_u={ppm_u:.1f}, ppm_v={ppm_v:.1f}")
        if d_eye < 0.80 and min(ppm_u, ppm_v) < 1500.0:
            raise AssertionError(f"Plate '{label}' ({reg}) at {d_eye:.2f} m has {min(ppm_u, ppm_v):.0f} px/m < 1500")


def verify_shell(parts, eye, hidden_names, label, n_rays=2000):
    tris = []
    mats = []
    for p in parts:
        if p.name in hidden_names:
            continue
        for mat, (pos_l, _, _, idx_l) in p.prims.items():
            if not idx_l:
                continue
            pos = np.asarray(pos_l, dtype=np.float64)
            idx = np.asarray(idx_l, dtype=np.int32).reshape(-1, 3)
            tris.append(pos[idx])
            mats.extend([mat] * len(idx))
    T = np.concatenate(tris, axis=0)
    v0 = T[:, 0, :]
    e1 = T[:, 1, :] - v0
    e2 = T[:, 2, :] - v0
    gn = np.cross(e1, e2)

    k = np.arange(n_rays, dtype=np.float64)
    y = 1.0 - 2.0 * (k + 0.5) / n_rays
    r = np.sqrt(np.maximum(0.0, 1.0 - y * y))
    phi = math.pi * (3.0 - math.sqrt(5.0)) * k
    dirs = np.column_stack((r * np.cos(phi), y, r * np.sin(phi)))

    s_vec = eye[None, :] - v0
    misses = 0
    backfaces = 0
    glass_hits = 0
    solid_hits = 0
    worst_back = []

    eps = 1e-9
    for d in dirs:
        h = np.cross(d, e2)
        a = np.einsum("ij,ij->i", e1, h)
        valid = np.abs(a) > eps
        if not np.any(valid):
            misses += 1
            continue
        f = np.zeros_like(a)
        f[valid] = 1.0 / a[valid]
        u = f * np.einsum("ij,ij->i", s_vec, h)
        valid &= (u >= -1e-6) & (u <= 1.0 + 1e-6)
        if not np.any(valid):
            misses += 1
            continue
        q = np.cross(s_vec[valid], e1[valid])
        v = f[valid] * np.dot(q, d)
        ok = (v >= -1e-6) & (u[valid] + v <= 1.0 + 1e-6)
        if not np.any(ok):
            misses += 1
            continue
        t_val = f[valid][ok] * np.einsum("ij,ij->i", e2[valid][ok], q[ok])
        pos_t = t_val > 0.02
        if not np.any(pos_t):
            misses += 1
            continue
        idx_map = np.flatnonzero(valid)[ok][pos_t]
        t_pos = t_val[pos_t]
        best_k = np.argmin(t_pos)
        tri_i = idx_map[best_k]
        facing = np.dot(d, gn[tri_i])
        if facing > 0.0:
            backfaces += 1
            if len(worst_back) < 5:
                worst_back.append((d.round(3).tolist(), mats[tri_i], float(t_pos[best_k])))
        if mats[tri_i] == "canopy_glass":
            glass_hits += 1
        else:
            solid_hits += 1

    print(f"ray check [{label}] ({n_rays} rays): solid={solid_hits}, glass={glass_hits}, misses={misses}, backfaces={backfaces}")
    if worst_back:
        print("  sample backfaces:", worst_back)
    assert misses == 0, f"{label}: {misses} rays leaked out of cockpit!"
    assert backfaces == 0, f"{label}: {backfaces} rays hit backfaces!"


def verify_window_share(parts):
    """Verify window pixel share does not drop by more than 1.0 percentage point from baseline."""
    def measure(eye, hidden, aspect, W, H):
        tris = []
        for p in parts:
            if p.name in hidden:
                continue
            for mat, (pos_l, _, _, idx_l) in p.prims.items():
                if not idx_l or mat == "canopy_glass":
                    continue
                pos = np.asarray(pos_l, float)
                idx = np.asarray(idx_l, np.int32).reshape(-1, 3)
                tris.append(pos[idx])
        T = np.concatenate(tris, axis=0)
        pr = math.radians(-9.0)
        fwd = np.array([0.0, math.sin(pr), math.cos(pr)])
        up = np.array([0.0, math.cos(pr), -math.sin(pr)])
        right = np.array([1.0, 0.0, 0.0])
        ty = math.tan(math.radians(79.0) * 0.5)
        tx = ty * aspect
        rel = T - eye[None, None, :]
        cx, cy, cz = rel @ right, rel @ up, rel @ fwd
        keep = np.any(cz > 0.02, axis=1)
        solid_mask = np.zeros((H, W), dtype=bool)

        def clip_tri(p0, p1, p2, znear=0.02):
            poly = [p0, p1, p2]
            out = []
            for i in range(3):
                a, b = poly[i], poly[(i + 1) % 3]
                ina, inb = a[2] >= znear, b[2] >= znear
                if ina:
                    out.append(a)
                if ina != inb:
                    t = (znear - a[2]) / (b[2] - a[2])
                    out.append(a + t * (b - a))
            return [(out[0], out[i], out[i + 1]) for i in range(1, len(out) - 1)]

        cam_pts = np.stack([cx, cy, cz], axis=-1)
        for ti in np.flatnonzero(keep):
            p0, p1, p2 = cam_pts[ti]
            sub = [(p0, p1, p2)] if (p0[2] >= 0.02 and p1[2] >= 0.02 and p2[2] >= 0.02) else clip_tri(p0, p1, p2)
            for a, b, c in sub:
                sx = np.array([a[0] / a[2] / tx, b[0] / b[2] / tx, c[0] / c[2] / tx])
                sy = np.array([a[1] / a[2] / ty, b[1] / b[2] / ty, c[1] / c[2] / ty])
                px = (sx * 0.5 + 0.5) * W
                py = (0.5 - sy * 0.5) * H
                x0 = max(0, int(math.floor(px.min())))
                x1 = min(W - 1, int(math.ceil(px.max())))
                y0 = max(0, int(math.floor(py.min())))
                y1 = min(H - 1, int(math.ceil(py.max())))
                if x0 > x1 or y0 > y1:
                    continue
                area = (px[1] - px[0]) * (py[2] - py[0]) - (py[1] - py[0]) * (px[2] - px[0])
                if abs(area) < 1e-6:
                    continue
                inv_a = 1.0 / area
                xs = np.arange(x0, x1 + 1, dtype=np.float32) + 0.5
                ys = np.arange(y0, y1 + 1, dtype=np.float32) + 0.5
                gx, gy = np.meshgrid(xs, ys)
                w0 = ((px[1] - gx) * (py[2] - gy) - (py[1] - gy) * (px[2] - gx)) * inv_a
                w1 = ((px[2] - gx) * (py[0] - gy) - (py[2] - gy) * (px[0] - gx)) * inv_a
                w2 = 1.0 - w0 - w1
                inside = (w0 >= -1e-5) & (w1 >= -1e-5) & (w2 >= -1e-5)
                if np.any(inside):
                    solid_mask[y0:y1 + 1, x0:x1 + 1] |= inside
        return 100.0 * (1.0 - np.mean(solid_mask))

    for label, eye, hidden, aspect, W, H in [
        ("rear_pilot_16x9",  REAR_EYE,  {"rear_head"}, 16.0 / 9.0, 640, 360),
        ("rear_pilot_split", REAR_EYE,  {"rear_head"},  8.0 / 9.0, 320, 360),
        ("front_cpg_16x9",   FRONT_EYE, {"helmet"},    16.0 / 9.0, 640, 360),
        ("front_cpg_split",  FRONT_EYE, {"helmet"},     8.0 / 9.0, 320, 360),
    ]:
        val = measure(eye, hidden, aspect, W, H)
        base = BASELINE_WINDOW[label]
        delta = val - base
        print(f"window share [{label:16s}]: {val:5.2f}% (baseline {base:5.2f}%, delta {delta:+5.2f}%)")
        assert delta >= -1.0, f"{label}: window share fell by {-delta:.2f}% (> 1.0% limit)!"


# ---------------------------------------------------------------------------
# 5. Quantized GLB Writer (matches guns-models/src/glb.rs)
# ---------------------------------------------------------------------------

def write_glb(path, parts):
    materials = ["plain", "canopy_glass", "visor", "screen"]
    blob = bytearray()
    views = []
    accessors = []
    nodes = []
    meshes = []

    def store(data, **meta):
        blob.extend(bytes(-len(blob) % 4))
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob.extend(data)
        accessors.append({"bufferView": len(views) - 1, **meta})
        return len(accessors) - 1

    total_tris = 0
    total_verts = 0

    for p in parts:
        t = p.pivot
        node = {
            "name": p.name,
            "translation": [round(-float(t[0]), 5), round(float(t[1]), 5), round(float(t[2]), 5)],
            "extras": {"size": REACH, **p.extras},
        }
        prims = []
        for mat, (pos_l, nrm_l, uv_l, idx_l) in p.prims.items():
            if not idx_l:
                continue
            pos = np.asarray(pos_l, dtype=np.float64) - t[None, :]
            nrm = np.asarray(nrm_l, dtype=np.float64)
            uvs = np.asarray(uv_l, dtype=np.float64)
            idx = np.asarray(idx_l, dtype=np.uint32).reshape(-1, 3)

            pos_m = np.column_stack((-pos[:, 0], pos[:, 1], pos[:, 2]))
            nrm_m = np.column_stack((-nrm[:, 0], nrm[:, 1], nrm[:, 2]))
            idx_m = idx[:, [0, 2, 1]].reshape(-1)

            max_coord = np.abs(pos_m).max()
            if max_coord > REACH:
                raise ValueError(f"part {p.name} exceeds REACH={REACH}: max={max_coord:.3f}")

            q_pos = np.clip(np.round(pos_m / REACH * 32767.0), -32767, 32767).astype("<i2")
            q_nrm = np.clip(np.round(nrm_m * 127.0), -127, 127).astype("i1")
            q_uv = np.clip(np.round(uvs * 65535.0), 0, 65535).astype("<u2")

            packed = np.empty(len(pos), dtype=[
                ("px", "<i2"), ("py", "<i2"), ("pz", "<i2"),
                ("nx", "i1"), ("ny", "i1"), ("nz", "i1"),
                ("u", "<u2"), ("v", "<u2"),
            ])
            packed["px"], packed["py"], packed["pz"] = q_pos[:, 0], q_pos[:, 1], q_pos[:, 2]
            packed["nx"], packed["ny"], packed["nz"] = q_nrm[:, 0], q_nrm[:, 1], q_nrm[:, 2]
            packed["u"], packed["v"] = q_uv[:, 0], q_uv[:, 1]
            _, uniq_idx, inv_idx = np.unique(packed, return_index=True, return_inverse=True)
            q_pos = q_pos[uniq_idx]
            q_nrm = q_nrm[uniq_idx]
            q_uv = q_uv[uniq_idx]
            idx_m = inv_idx[idx_m]

            if len(q_pos) < 65535:
                i_bytes = idx_m.astype("<u2").tobytes()
                i_type = 5123
            else:
                i_bytes = idx_m.astype("<u4").tobytes()
                i_type = 5125

            attrs = {
                "POSITION": store(q_pos.tobytes(), componentType=5122, normalized=True, count=len(q_pos), type="VEC3"),
                "NORMAL": store(q_nrm.tobytes(), componentType=5120, normalized=True, count=len(q_nrm), type="VEC3"),
                "TEXCOORD_0": store(q_uv.tobytes(), componentType=5123, normalized=True, count=len(q_uv), type="VEC2"),
            }
            prims.append({
                "attributes": attrs,
                "indices": store(i_bytes, componentType=i_type, count=len(idx_m), type="SCALAR"),
                "material": materials.index(mat),
            })
            total_tris += len(idx)
            total_verts += len(q_pos)

        if prims:
            node["mesh"] = len(meshes)
            meshes.append({"primitives": prims})
        nodes.append(node)

    blob.extend(bytes(-len(blob) % 4))
    doc = {
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes)))}],
        "nodes": nodes,
        "meshes": meshes,
        "materials": [{"name": m} for m in materials],
        "buffers": [{"byteLength": len(blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    head = json.dumps(doc, separators=(",", ":")).encode()
    head += b" " * (-len(head) % 4)
    out = (
        struct.pack("<3I", 0x46546C67, 2, 28 + len(head) + len(blob))
        + struct.pack("<2I", len(head), 0x4E4F534A)
        + head
        + struct.pack("<2I", len(blob), 0x004E4942)
        + bytes(blob)
    )
    path.write_bytes(out)
    print(f"wrote {path.name}: {total_tris} tris, {total_verts} verts, {len(out)/1e3:.1f} kB")
    assert total_tris <= 30_000, f"Triangle count {total_tris} exceeds 30,000 budget!"
    return total_tris


def main():
    paint_atlas()
    parts = build_cockpit()
    verify_plates()
    verify_shell(parts, REAR_EYE, {"rear_head"}, "rear_pilot", n_rays=2000)
    verify_shell(parts, FRONT_EYE, {"helmet"}, "front_cpg", n_rays=2000)
    verify_window_share(parts)
    write_glb(OUT / "gunship_cockpit.glb", parts)


if __name__ == "__main__":
    main()
