#!/usr/bin/env python3
"""Procedural Alaskan spruce branch modeller and orthographic baker for Blender 5.2+.

Run headless:
    nice blender -b -t 12 --python tools/workshop/trees/bake_boughs.py -- OUT_DIR [TILE_PX]

Builds six true 3D spruce boughs by rule (woody stem, asymmetric spreading side shoots with
natural gaps, hanging second-order twigs, thousands of spiral needles, and seamless metaball
3D snow cushions bridging the twigs with organic holes, lumps, and poking needles) and bakes
them into three atlas sheets:
  - tree_color.webp  (2048x2048 RGBA): unlit albedo (sqrt) + bare branch coverage
  - tree_detail.webp (1024x1024 RGBA): tangent normal XY + raytraced AO + translucency
  - tree_snow.webp   (1024x1024 RGBA): snow cushion coverage + snow normal XY + retention/depth

Atlas layout (4x4 grid of 512x512 cells on exact power-of-two boundaries):
  Row 0 (top):    [0] long_lower, [1] mid_bough, [2] short_top, [3] dead_lower
  Row 1:          [4] tip_leader, [5] end_on,    [6] reserved,  [7] reserved
  Rows 2-3:       reserved for 8-view distant tree impostors (bake_impostors.py)
"""
import math
import os
import random
import sys
import time

import bpy
import numpy as np


class MeshBuilder:
    def __init__(self):
        self.verts = []
        self.faces = []
        self.colors = []   # per-vertex linear RGB + translucency in A

    def add_tube(self, pts, radii, sides, color_fn, trans=0.0):
        n_pts = len(pts)
        if n_pts < 2:
            return
        base_v = len(self.verts)
        prev_u = np.array([1.0, 0.0, 0.0])
        for i, (p, r) in enumerate(zip(pts, radii)):
            t = i / max(1, n_pts - 1)
            if i == 0:
                tang = pts[1] - pts[0]
            elif i == n_pts - 1:
                tang = pts[-1] - pts[-2]
            else:
                tang = pts[i + 1] - pts[i - 1]
            norm = np.linalg.norm(tang)
            tang = tang / norm if norm > 1e-8 else np.array([0.0, 1.0, 0.0])
            up = np.array([0.0, 0.0, 1.0]) if abs(tang[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
            u = np.cross(tang, up)
            u_norm = np.linalg.norm(u)
            u = u / u_norm if u_norm > 1e-8 else prev_u
            v = np.cross(tang, u)
            prev_u = u
            col = color_fn(t)
            for s in range(sides):
                ang = 2.0 * math.pi * s / sides
                off = (math.cos(ang) * u + math.sin(ang) * v) * r
                self.verts.append((p[0] + off[0], p[1] + off[1], p[2] + off[2]))
                self.colors.append((col[0], col[1], col[2], trans))
        for i in range(n_pts - 1):
            r0 = base_v + i * sides
            r1 = base_v + (i + 1) * sides
            for s in range(sides):
                sn = (s + 1) % sides
                self.faces.append((r0 + s, r0 + sn, r1 + sn, r1 + s))
        tip_c = len(self.verts)
        last = pts[-1]
        col = color_fn(1.0)
        self.verts.append((last[0], last[1], last[2]))
        self.colors.append((col[0], col[1], col[2], trans))
        r_last = base_v + (n_pts - 1) * sides
        for s in range(sides):
            sn = (s + 1) % sides
            self.faces.append((r_last + s, r_last + sn, tip_c))

    def add_needles_along(self, pts, radii, rng, density, length, width,
                          base_col, tip_col, trans_base=0.65,
                          flatten_z=0.58, spread_angle=0.72, skip_base=0.0):
        n_pts = len(pts)
        if n_pts < 2:
            return
        segs = [pts[i + 1] - pts[i] for i in range(n_pts - 1)]
        lens = [float(np.linalg.norm(s)) for s in segs]
        total = sum(lens)
        if total < 1e-5:
            return
        count = max(4, int(total * density))
        golden = 2.399963229728653
        phase = rng.uniform(0.0, math.tau)

        verts = self.verts
        faces = self.faces
        colors = self.colors

        cum = 0.0
        seg_i = 0
        for k in range(count):
            u_along = (k + rng.uniform(0.12, 0.88)) / count
            if u_along < skip_base:
                continue
            target_d = u_along * total
            while seg_i < len(lens) - 1 and cum + lens[seg_i] < target_d:
                cum += lens[seg_i]
                seg_i += 1
            seg_len = max(lens[seg_i], 1e-7)
            frac = max(0.0, min(1.0, (target_d - cum) / seg_len))
            origin = pts[seg_i] + segs[seg_i] * frac
            r_stem = radii[seg_i] * (1.0 - frac) + radii[seg_i + 1] * frac

            tang = segs[seg_i] / seg_len
            ref = np.array([0.0, 0.0, 1.0]) if abs(tang[2]) < 0.92 else np.array([1.0, 0.0, 0.0])
            side_x = np.cross(tang, ref)
            side_x /= max(np.linalg.norm(side_x), 1e-8)
            side_y = np.cross(tang, side_x)

            az = phase + k * golden + rng.uniform(-0.22, 0.22)
            ca, sa = math.cos(az), math.sin(az)
            radial = side_x * ca + side_y * (sa * flatten_z)
            # Needles rise slightly above the shoot so upper tips poke naturally through snow edges
            radial = radial + np.array([0.0, 0.0, 0.22])
            rn = np.linalg.norm(radial)
            if rn > 1e-8:
                radial /= rn

            fwd = math.cos(spread_angle * (1.0 - 0.42 * u_along)) + rng.uniform(-0.08, 0.08)
            out = math.sin(spread_angle * (1.0 - 0.42 * u_along))
            ndir = tang * fwd + radial * out
            ndir /= max(np.linalg.norm(ndir), 1e-8)

            taper = (1.0 - 0.34 * (u_along ** 2.0)) * rng.uniform(0.76, 1.24)
            nlen = length * taper
            nwid = width * (0.85 + 0.30 * rng.random())

            perp = np.cross(ndir, np.array([0.0, 0.0, 1.0]))
            pn = np.linalg.norm(perp)
            if pn < 1e-5:
                perp = np.cross(ndir, np.array([1.0, 0.0, 0.0]))
                pn = np.linalg.norm(perp)
            perp = (perp / max(pn, 1e-8)) * nwid
            ridge = np.cross(perp, ndir)
            ridge = (ridge / max(np.linalg.norm(ridge), 1e-8)) * (nwid * 0.45)

            p0 = origin + radial * (r_stem * 0.7)
            p_mid = p0 + ndir * (nlen * 0.42) + ridge
            p_l = p0 + ndir * (nlen * 0.36) - perp
            p_r = p0 + ndir * (nlen * 0.36) + perp
            p_tip = p0 + ndir * nlen + np.array([0.0, 0.0, 0.004])

            tint = rng.uniform(0.82, 1.20)
            mix_t = max(0.0, min(1.0, u_along * 0.85 + rng.uniform(-0.18, 0.22)))
            c_base = (
                base_col[0] * (1.0 - mix_t * 0.5) + tip_col[0] * (mix_t * 0.5),
                base_col[1] * (1.0 - mix_t * 0.5) + tip_col[1] * (mix_t * 0.5),
                base_col[2] * (1.0 - mix_t * 0.5) + tip_col[2] * (mix_t * 0.5),
            )
            c_tip = (
                (base_col[0] * (1.0 - mix_t) + tip_col[0] * mix_t) * tint * 1.14,
                (base_col[1] * (1.0 - mix_t) + tip_col[1] * mix_t) * tint * 1.16,
                (base_col[2] * (1.0 - mix_t) + tip_col[2] * mix_t) * tint * 1.08,
            )
            c0 = (c_base[0] * tint * 0.70, c_base[1] * tint * 0.70, c_base[2] * tint * 0.70, trans_base * 0.55)
            cm = (c_base[0] * tint, c_base[1] * tint, c_base[2] * tint, trans_base * 0.88)
            ct = (c_tip[0], c_tip[1], c_tip[2], min(1.0, trans_base * 1.18))

            b = len(verts)
            verts.append((float(p0[0]), float(p0[1]), float(p0[2])))
            verts.append((float(p_l[0]), float(p_l[1]), float(p_l[2])))
            verts.append((float(p_mid[0]), float(p_mid[1]), float(p_mid[2])))
            verts.append((float(p_r[0]), float(p_r[1]), float(p_r[2])))
            verts.append((float(p_tip[0]), float(p_tip[1]), float(p_tip[2])))
            colors.extend([c0, cm, cm, cm, ct])
            faces.append((b, b + 1, b + 2))
            faces.append((b, b + 2, b + 3))
            faces.append((b + 1, b + 4, b + 2))
            faces.append((b + 2, b + 4, b + 3))

    def to_object(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.verts, [], self.faces)
        mesh.update()
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        col_attr = mesh.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="POINT")
        flat = np.asarray(self.colors, dtype=np.float32).ravel()
        col_attr.data.foreach_set("color", flat)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


# ---------------------------------------------------------------------------
# Seamless metaball + fractal-displaced 3D snow cushion builder
# ---------------------------------------------------------------------------

def fractal_noise3(x, y, z, seed):
    """Multi-octave smooth 3D trigonometric noise for snow drift lumps and powdery edges."""
    v = 0.0
    amp = 0.52
    freq = 1.0
    for oct_i in range(4):
        s = seed * 1.37 + oct_i * 7.13
        fx, fy, fz = x * freq, y * freq, z * freq
        v += amp * (
            math.sin(fx * 6.3 + fy * 4.7 + s) * math.cos(fy * 5.9 - fz * 3.8 + s * 1.3)
            + 0.5 * math.cos(fx * 8.1 - fy * 7.3 + s * 2.1)
        ) / 1.5
        amp *= 0.48
        freq *= 2.13
    return v


def build_metaball_snow(name, pos_blobs, neg_blobs, seed, z_floor=-0.02):
    """Fuse metaballs into ONE continuous pillowy snow cushion, sculpt with fractal lumps,
    and compute per-vertex thickness/retention so edges feather naturally and holes form cleanly."""
    if not pos_blobs:
        mesh = bpy.data.meshes.new(name)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj

    mb = bpy.data.metaballs.new(name + "_mb")
    mb.resolution = 0.0085
    mb.render_resolution = 0.0085
    mb.threshold = 0.58

    for (cx, cy, cz, rx, ry, rz, yaw) in pos_blobs:
        el = mb.elements.new(type="ELLIPSOID")
        el.co = (float(cx), float(cy), float(cz))
        el.radius = 1.0
        el.size_x = float(rx)
        el.size_y = float(ry)
        el.size_z = float(rz)
        el.stiffness = 2.0
        el.use_negative = False
        # Quaternion rotation around Z
        el.rotation = (math.cos(yaw * 0.5), 0.0, 0.0, math.sin(yaw * 0.5))

    for (cx, cy, cz, rx, ry, rz) in neg_blobs:
        el = mb.elements.new(type="ELLIPSOID")
        el.co = (float(cx), float(cy), float(cz))
        el.radius = 1.0
        el.size_x = float(rx)
        el.size_y = float(ry)
        el.size_z = float(rz)
        el.stiffness = 2.5
        el.use_negative = True

    mb_obj = bpy.data.objects.new(name + "_mb_obj", mb)
    bpy.context.collection.objects.link(mb_obj)

    deps = bpy.context.evaluated_depsgraph_get()
    eval_obj = mb_obj.evaluated_get(deps)
    mesh = bpy.data.meshes.new_from_object(eval_obj)
    mesh.name = name
    bpy.data.objects.remove(mb_obj, do_unlink=True)
    bpy.data.metaballs.remove(mb)

    # Displace vertices organically with multi-octave snow-drift noise and compute smooth retention
    n_verts = len(mesh.vertices)
    if n_verts > 0:
        coords = np.empty(n_verts * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", coords)
        pts = coords.reshape(n_verts, 3)

        # Compute smooth height range for thickness/retention
        z_min = float(np.percentile(pts[:, 2], 12))
        z_max = float(np.percentile(pts[:, 2], 96))
        z_span = max(z_max - z_min, 0.015)

        colors = np.ones((n_verts, 4), dtype=np.float32)
        for i in range(n_verts):
            x, y, z = float(pts[i, 0]), float(pts[i, 1]), float(pts[i, 2])
            n_coarse = fractal_noise3(x * 1.4, y * 1.4, z * 1.4, seed)
            n_fine = fractal_noise3(x * 3.8, y * 3.8, z * 3.8, seed + 29)
            # Soft lumpy snow drift + rough powdery rim
            pts[i, 0] = max(-0.465, min(0.465, x + 0.014 * n_coarse + 0.005 * n_fine))
            pts[i, 1] = max(-0.465, min(0.465, y + 0.014 * n_fine))
            new_z = z + 0.016 * n_coarse + 0.006 * n_fine
            # Flatten bottom slightly so cushion sits flush on twigs instead of hanging below
            if new_z < z_floor:
                new_z = z_floor + (new_z - z_floor) * 0.25
            pts[i, 2] = new_z
            # Retention: highest in thick central domes, low along thin shoulders and edges
            height_t = max(0.0, min(1.0, (new_z - z_min) / z_span))
            # Prefer retaining near center of bough (|x| small), slipping first near outer tips
            edge_penalty = min(0.35, abs(x) * 0.55 + max(0.0, y) * 0.28)
            ret = max(0.05, min(1.0, 0.18 + 0.88 * (height_t ** 0.72) - edge_penalty + 0.12 * n_coarse))
            colors[i, 3] = ret

        mesh.vertices.foreach_set("co", pts.ravel())
        mesh.update()
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        col_attr = mesh.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="POINT")
        col_attr.data.foreach_set("color", colors.ravel())

    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


# ---------------------------------------------------------------------------
# Six distinct Alaskan spruce bough recipes
# ---------------------------------------------------------------------------

def build_bough(kind, seed):
    rng = random.Random(seed)
    branch = MeshBuilder()

    bark_dark = (0.105, 0.070, 0.046)
    bark_light = (0.175, 0.122, 0.082)
    # Physical linear reflectance for Alaskan white/black spruce needles (warm olive sunlit tips, deep forest interior)
    needle_deep = (0.048, 0.088, 0.044)
    needle_mid = (0.088, 0.148, 0.062)
    needle_tip = (0.155, 0.215, 0.078)
    lichen_col = (0.20, 0.22, 0.15)
    dead_needle = (0.15, 0.10, 0.052)

    def bark_col(t):
        return (
            bark_dark[0] + (bark_light[0] - bark_dark[0]) * t,
            bark_dark[1] + (bark_light[1] - bark_dark[1]) * t,
            bark_dark[2] + (bark_light[2] - bark_dark[2]) * t,
        )

    pos_blobs = []  # (cx, cy, cz, rx, ry, rz, yaw)
    neg_blobs = []  # (cx, cy, cz, rx, ry, rz)

    if kind == "end_on":
        n_rays = 11
        for i in range(n_rays):
            ang = math.tau * i / n_rays + rng.uniform(-0.18, 0.18)
            reach = rng.uniform(0.32, 0.45)
            z_lift = rng.uniform(-0.07, 0.11)
            pts, rads = [], []
            for k in range(6):
                t = k / 5.0
                r = t * reach
                wob = 0.024 * math.sin(t * 4.5 + i)
                x = math.cos(ang) * r - math.sin(ang) * wob
                y = math.sin(ang) * r + math.cos(ang) * wob
                z = z_lift * t - 0.05 * t * t + 0.028 * math.sin(t * 3.0)
                pts.append(np.array([x, y, z]))
                rads.append(0.011 * (1.0 - 0.72 * t))
            branch.add_tube(pts, rads, 5, bark_col, trans=0.05)
            branch.add_needles_along(
                pts, rads, rng, density=420, length=0.058, width=0.010,
                base_col=needle_deep, tip_col=needle_tip, trans_base=0.72,
                flatten_z=0.75, spread_angle=0.82, skip_base=0.06,
            )
            for sub in range(4):
                st = 0.28 + 0.56 * (sub / 3.0) + rng.uniform(-0.05, 0.05)
                idx = min(4, int(st * 5))
                p0 = pts[idx]
                side = -1.0 if sub % 2 == 0 else 1.0
                sang = ang + side * rng.uniform(0.45, 0.85)
                sreach = reach * rng.uniform(0.28, 0.44) * (1.1 - 0.5 * st)
                spts = [p0 + np.array([
                    math.cos(sang) * sreach * u,
                    math.sin(sang) * sreach * u,
                    -0.04 * u + rng.uniform(-0.01, 0.02) * u,
                ]) for u in (0.0, 0.35, 0.7, 1.0)]
                srads = [0.005 * (1.0 - 0.65 * u) for u in (0.0, 0.35, 0.7, 1.0)]
                branch.add_tube(spts, srads, 4, bark_col, trans=0.1)
                branch.add_needles_along(
                    spts, srads, rng, density=440, length=0.046, width=0.0085,
                    base_col=needle_mid, tip_col=needle_tip, trans_base=0.82,
                    flatten_z=0.65, spread_angle=0.76,
                )
            # Cohesive draped snow cap across upper/central shoots of the end-on rosette (no detached polka-dot beads!)
            if math.sin(ang) > -0.10:
                sp1 = pts[1]
                pos_blobs.append((sp1[0], sp1[1], sp1[2] + 0.014, 0.088, 0.078, 0.042, ang))
                if math.sin(ang) > 0.25:
                    sp2 = pts[2]
                    pos_blobs.append((sp2[0], sp2[1], sp2[2] + 0.010, 0.074, 0.064, 0.036, ang))
        pos_blobs.append((0.0, 0.05, 0.026, 0.145, 0.120, 0.052, 0.12))
        neg_blobs.append((-0.06, 0.12, 0.02, 0.050, 0.042, 0.08))
        neg_blobs.append((0.10, 0.04, 0.02, 0.045, 0.045, 0.08))
        snow_obj = build_metaball_snow(f"snow_{kind}", pos_blobs, neg_blobs, seed, z_floor=-0.01)
        return branch.to_object(f"bough_{kind}"), snow_obj

    # Wide, true Alaskan spruce bough proportions (filling 75-92% of tile width at base/mid!)
    cfg = {
        "long_lower": dict(
            stem_len=0.88, stem_r0=0.017, pairs=9, max_span=0.52,
            sweep_base=1.18, sweep_tip=0.52, droop=0.07, sub_count=5,
            ndens=420, nlen=0.052, nwid=0.0092,
            dead=False, snow_scale=1.0, skip_stem_base=0.14, curve_x=0.025,
        ),
        "mid_bough": dict(
            stem_len=0.86, stem_r0=0.014, pairs=8, max_span=0.46,
            sweep_base=1.06, sweep_tip=0.46, droop=0.055, sub_count=4,
            ndens=440, nlen=0.050, nwid=0.0090,
            dead=False, snow_scale=0.92, skip_stem_base=0.10, curve_x=-0.022,
        ),
        "short_top": dict(
            stem_len=0.84, stem_r0=0.012, pairs=7, max_span=0.40,
            sweep_base=0.92, sweep_tip=0.38, droop=0.025, sub_count=3,
            ndens=480, nlen=0.048, nwid=0.0088,
            dead=False, snow_scale=0.80, skip_stem_base=0.05, curve_x=0.016,
        ),
        "dead_lower": dict(
            stem_len=0.86, stem_r0=0.016, pairs=7, max_span=0.48,
            sweep_base=1.22, sweep_tip=0.58, droop=0.06, sub_count=4,
            ndens=140, nlen=0.036, nwid=0.0062,
            dead=True, snow_scale=0.22, skip_stem_base=0.0, curve_x=0.048,
        ),
        "tip_leader": dict(
            stem_len=0.84, stem_r0=0.011, pairs=11, max_span=0.40,
            sweep_base=0.95, sweep_tip=0.28, droop=0.012, sub_count=2,
            ndens=500, nlen=0.046, nwid=0.0088,
            dead=False, snow_scale=0.52, skip_stem_base=0.0, curve_x=-0.012,
        ),
    }[kind]

    # 1. Primary woody stem (rachis)
    n_stem = 12
    stem_pts, stem_rads = [], []
    y0 = -0.44
    for i in range(n_stem):
        t = i / (n_stem - 1)
        x = cfg["curve_x"] * math.sin(t * math.pi * 1.25) + rng.uniform(-0.006, 0.006) * t
        y = y0 + t * cfg["stem_len"]
        z = 0.016 * math.sin(t * math.pi) - 0.012 * t
        stem_pts.append(np.array([x, y, z]))
        stem_rads.append(cfg["stem_r0"] * (1.0 - 0.80 * (t ** 0.85)))
    branch.add_tube(stem_pts, stem_rads, 6, bark_col, trans=0.02)

    if not cfg["dead"]:
        branch.add_needles_along(
            stem_pts, stem_rads, rng, density=cfg["ndens"] * 0.85,
            length=cfg["nlen"] * 0.95, width=cfg["nwid"],
            base_col=needle_deep, tip_col=needle_mid, trans_base=0.58,
            flatten_z=0.60, spread_angle=0.74, skip_base=cfg["skip_stem_base"],
        )

    def sample_stem(t):
        f = max(0.0, min(1.0, t)) * (n_stem - 1)
        i0 = min(n_stem - 2, int(f))
        u = f - i0
        p = stem_pts[i0] * (1.0 - u) + stem_pts[i0 + 1] * u
        r = stem_rads[i0] * (1.0 - u) + stem_rads[i0 + 1] * u
        tang = stem_pts[i0 + 1] - stem_pts[i0]
        tang /= max(np.linalg.norm(tang), 1e-8)
        return p, r, tang

    # 2. Primary side shoots (wide spreading feathery fingers with organic gaps!)
    shoot_tracks = []  # store polylines for bridging snow cushions
    pairs = cfg["pairs"]
    for pi in range(pairs):
        for side in (-1.0, 1.0):
            if pi > 1 and pi < pairs - 2 and rng.random() < 0.11:
                continue
            t_attach = 0.06 + 0.86 * (pi + (0.30 if side > 0 else 0.0) + rng.uniform(-0.16, 0.16)) / pairs
            t_attach = max(0.05, min(0.93, t_attach))
            p0, r0, _ = sample_stem(t_attach)

            # Natural spruce bough outline: tip_leader is widest at its base tapering smoothly to a crisp point!
            if kind == "tip_leader":
                env = (1.0 - t_attach * 0.90) ** 0.85
            else:
                env = (0.72 + 0.35 * math.sin(min(1.0, t_attach * 1.45) * math.pi)) * (1.0 - 0.74 * (t_attach ** 1.15))
            slen = cfg["max_span"] * env * rng.uniform(0.75, 1.22)
            if slen < 0.055:
                continue

            # Angle spreads wide at base, sweeps forward toward tip
            base_ang = cfg["sweep_base"] * (1.0 - t_attach) + cfg["sweep_tip"] * t_attach
            ang = side * (base_ang + rng.uniform(-0.18, 0.18))
            dx, dy = math.sin(ang), math.cos(ang)

            spts, srads = [], []
            n_sub = 6
            # Natural forward sweep / crookedness
            bend_fwd = rng.uniform(0.10, 0.24) if not cfg["dead"] else rng.uniform(-0.20, 0.26)
            z_droop = -cfg["droop"] * (0.35 + 0.65 * rng.random()) * (1.0 - 0.45 * t_attach)
            for k in range(n_sub):
                u = k / (n_sub - 1)
                ux = dx * u - side * bend_fwd * 0.35 * u * u
                uy = dy * u + bend_fwd * u * u
                uz = z_droop * (u ** 1.5) + 0.016 * math.sin(u * math.pi)
                if cfg["dead"] and k > 0:
                    ux += rng.uniform(-0.04, 0.04)
                    uy += rng.uniform(-0.03, 0.03)
                pt = p0 + np.array([ux * slen, uy * slen, uz])
                pt[0] = max(-0.46, min(0.46, pt[0]))
                pt[1] = max(-0.46, min(0.46, pt[1]))
                spts.append(pt)
                srads.append(max(0.0022, r0 * 0.56 * (1.0 - 0.72 * u)))

            branch.add_tube(spts, srads, 4, bark_col, trans=0.04)
            shoot_tracks.append((t_attach, side, spts, slen, math.atan2(dy, dx)))

            if cfg["dead"]:
                if rng.random() < 0.50:
                    branch.add_needles_along(
                        spts, srads, rng, density=cfg["ndens"], length=cfg["nlen"], width=cfg["nwid"],
                        base_col=dead_needle, tip_col=lichen_col, trans_base=0.50,
                        flatten_z=0.50, spread_angle=0.85,
                    )
            else:
                branch.add_needles_along(
                    spts, srads, rng, density=cfg["ndens"],
                    length=cfg["nlen"] * (0.96 - 0.14 * t_attach),
                    width=cfg["nwid"], base_col=needle_deep, tip_col=needle_tip,
                    trans_base=0.72 + 0.18 * t_attach, flatten_z=0.60, spread_angle=0.74,
                )

            # 3. Hanging second-order twigs along each side shoot
            n_twigs = max(1, int(cfg["sub_count"] * (0.45 + 0.75 * env)))
            for ti in range(n_twigs):
                tu = 0.20 + 0.66 * (ti + rng.uniform(0.0, 0.65)) / max(1, n_twigs)
                if tu > 0.92:
                    continue
                idx = min(n_sub - 2, int(tu * (n_sub - 1)))
                frac = tu * (n_sub - 1) - idx
                tp0 = spts[idx] * (1.0 - frac) + spts[idx + 1] * frac
                st_dir = spts[idx + 1] - spts[idx]
                st_dir /= max(np.linalg.norm(st_dir), 1e-8)

                tside = -1.0 if (ti % 2 == 0) else 1.0
                tang2 = math.atan2(st_dir[0], st_dir[1]) + tside * rng.uniform(0.45, 0.85)
                tlen = slen * rng.uniform(0.24, 0.44) * (1.12 - 0.48 * tu)
                if tlen < 0.036:
                    continue
                t_hang = -rng.uniform(0.025, 0.075)
                tpts, trads = [], []
                for m in range(4):
                    v = m / 3.0
                    pt = tp0 + np.array([
                        math.sin(tang2) * tlen * v,
                        math.cos(tang2) * tlen * v,
                        t_hang * (v ** 1.3),
                    ])
                    pt[0] = max(-0.46, min(0.46, pt[0]))
                    pt[1] = max(-0.46, min(0.46, pt[1]))
                    tpts.append(pt)
                    trads.append(0.0028 * (1.0 - 0.6 * v))
                branch.add_tube(tpts, trads, 3, bark_col, trans=0.06)
                if cfg["dead"]:
                    if rng.random() < 0.42:
                        branch.add_needles_along(
                            tpts, trads, rng, density=150, length=0.032, width=0.0056,
                            base_col=lichen_col, tip_col=dead_needle, trans_base=0.58,
                            flatten_z=0.50, spread_angle=0.80,
                        )
                else:
                    branch.add_needles_along(
                        tpts, trads, rng, density=cfg["ndens"] * 1.06,
                        length=cfg["nlen"] * 0.84, width=cfg["nwid"] * 0.90,
                        base_col=needle_mid, tip_col=needle_tip,
                        trans_base=0.84, flatten_z=0.65, spread_angle=0.72,
                    )

    # 4. Seamless Metaball Snow Blanket (bridging across twigs, thick in middle, holes & poking needles!)
    sc = cfg["snow_scale"]
    if cfg["dead"]:
        # Thin discontinuous frost/snow patches clinging along the upper woody stem only
        for t in (0.24, 0.48, 0.68):
            p, r, _ = sample_stem(t)
            pos_blobs.append((p[0], p[1], p[2] + 0.008, 0.024, 0.055, 0.018, rng.uniform(-0.2, 0.2)))
    else:
        # Continuous spine of fusing metaballs along the main stem
        for i in range(14):
            t = 0.12 + 0.78 * (i / 13.0)
            p, _, _ = sample_stem(t)
            env = (0.75 + 0.25 * math.sin(t * math.pi)) * (1.0 - 0.62 * (t ** 1.15))
            # Slightly offset & varied so it forms undulating pillows, NEVER a uniform stripe
            rx = (0.085 + 0.070 * env) * sc * rng.uniform(0.75, 1.25)
            ry = 0.075 * rng.uniform(0.85, 1.20)
            rz = (0.032 + 0.024 * env) * sc * rng.uniform(0.8, 1.2)
            # Keep snow Z near twig level so outer needles poke naturally through!
            pos_blobs.append((p[0] + rng.uniform(-0.025, 0.025), p[1], p[2] + 0.008, rx, ry, rz, rng.uniform(-0.3, 0.3)))

        # Bridging lobes spreading along the inner 55% of side shoots (no isolated outer beads!)
        for (t_att, side, spts, slen, yaw) in shoot_tracks:
            if rng.random() < 0.16:
                continue  # leave an entire shoot snow-free / slipped off!
            for idx_k, rad_mul in ((1, 0.30), (2, 0.25)):
                if idx_k == 2 and (kind == "tip_leader" or rng.random() < 0.28):
                    continue
                pt = spts[idx_k]
                rx = max(0.045, slen * rad_mul * sc * rng.uniform(0.80, 1.22))
                ry = max(0.040, slen * rad_mul * 0.90 * sc * rng.uniform(0.80, 1.22))
                rz = max(0.020, 0.036 * (1.0 - 0.45 * t_att) * sc * rng.uniform(0.80, 1.20))
                # Sit right in the needle bed so tips poke out around the cushion!
                pos_blobs.append((pt[0], pt[1], pt[2] + 0.004, rx, ry, rz, yaw))

        # Carve 3-4 organic holes / melt-gaps through the cushion with negative metaballs!
        for _ in range(4):
            ht = rng.uniform(0.20, 0.78)
            hp, _, _ = sample_stem(ht)
            side = rng.choice((-1.0, 1.0))
            hx = hp[0] + side * rng.uniform(0.04, 0.16) * (1.0 - 0.5 * ht)
            hy = hp[1] + rng.uniform(-0.04, 0.04)
            neg_blobs.append((hx, hy, hp[2] + 0.01, rng.uniform(0.045, 0.085), rng.uniform(0.045, 0.080), 0.10))

    snow_obj = build_metaball_snow(f"snow_{kind}", pos_blobs, neg_blobs, seed, z_floor=-0.015)
    return branch.to_object(f"bough_{kind}"), snow_obj


# ---------------------------------------------------------------------------
# Cycles orthographic baking
# ---------------------------------------------------------------------------

def make_material(name, mode):
    mat = bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()
    N = nt.nodes.new
    L = nt.links.new
    out = N("ShaderNodeOutputMaterial")

    if mode == "albedo":
        attr = N("ShaderNodeAttribute")
        attr.attribute_name = "Col"
        em = N("ShaderNodeEmission")
        L(attr.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], out.inputs["Surface"])
    elif mode == "normal_trans":
        geom = N("ShaderNodeNewGeometry")
        sep_n = N("ShaderNodeSeparateXYZ")
        L(geom.outputs["Normal"], sep_n.inputs["Vector"])
        map_x = N("ShaderNodeMapRange")
        map_x.inputs["From Min"].default_value = -1.0
        map_x.inputs["From Max"].default_value = 1.0
        L(sep_n.outputs["X"], map_x.inputs["Value"])
        map_y = N("ShaderNodeMapRange")
        map_y.inputs["From Min"].default_value = -1.0
        map_y.inputs["From Max"].default_value = 1.0
        L(sep_n.outputs["Y"], map_y.inputs["Value"])
        attr = N("ShaderNodeAttribute")
        attr.attribute_name = "Col"
        comb = N("ShaderNodeCombineColor")
        L(map_x.outputs["Result"], comb.inputs["Red"])
        L(map_y.outputs["Result"], comb.inputs["Green"])
        L(attr.outputs["Alpha"], comb.inputs["Blue"])
        em = N("ShaderNodeEmission")
        L(comb.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], out.inputs["Surface"])
    elif mode == "ao":
        ao = N("ShaderNodeAmbientOcclusion")
        ao.samples = 16
        ao.inputs["Distance"].default_value = 0.22
        ao.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        em = N("ShaderNodeEmission")
        L(ao.outputs["AO"], em.inputs["Color"])
        L(em.outputs["Emission"], out.inputs["Surface"])
    elif mode == "snow":
        geom = N("ShaderNodeNewGeometry")
        sep_n = N("ShaderNodeSeparateXYZ")
        L(geom.outputs["Normal"], sep_n.inputs["Vector"])
        map_x = N("ShaderNodeMapRange")
        map_x.inputs["From Min"].default_value = -1.0
        map_x.inputs["From Max"].default_value = 1.0
        L(sep_n.outputs["X"], map_x.inputs["Value"])
        map_y = N("ShaderNodeMapRange")
        map_y.inputs["From Min"].default_value = -1.0
        map_y.inputs["From Max"].default_value = 1.0
        L(sep_n.outputs["Y"], map_y.inputs["Value"])
        attr = N("ShaderNodeAttribute")
        attr.attribute_name = "Col"
        comb = N("ShaderNodeCombineColor")
        L(map_x.outputs["Result"], comb.inputs["Red"])
        L(map_y.outputs["Result"], comb.inputs["Green"])
        L(attr.outputs["Alpha"], comb.inputs["Blue"])
        em = N("ShaderNodeEmission")
        L(comb.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], out.inputs["Surface"])
    elif mode == "holdout":
        h = N("ShaderNodeHoldout")
        L(h.outputs["Holdout"], out.inputs["Surface"])
    return mat


def setup_scene(res_px):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.max_bounces = 2
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 0
    scene.cycles.transmission_bounces = 0
    scene.cycles.transparent_max_bounces = 2
    scene.render.resolution_x = res_px
    scene.render.resolution_y = res_px
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Raw"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.0
    scene.view_settings.gamma = 1.0
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "32"

    cam_data = bpy.data.cameras.new("OrthoCam")
    cam_data.type = "ORTHO"
    cam_data.ortho_scale = 1.0
    cam_data.clip_start = 0.05
    cam_data.clip_end = 10.0
    cam_obj = bpy.data.objects.new("OrthoCam", cam_data)
    bpy.context.collection.objects.link(cam_obj)
    cam_obj.location = (0.0, 0.0, 2.0)
    cam_obj.rotation_euler = (0.0, 0.0, 0.0)
    scene.camera = cam_obj
    scene.world = bpy.data.worlds.new("W")
    return scene


def render_to_array(scene, samples, tmp_exr):
    scene.cycles.samples = samples
    scene.render.filepath = tmp_exr
    bpy.ops.render.render(write_still=True)
    img = bpy.data.images.load(tmp_exr, check_existing=False)
    w, h = img.size
    buf = np.empty(w * h * 4, dtype=np.float32)
    img.pixels.foreach_get(buf)
    bpy.data.images.remove(img)
    return buf.reshape(h, w, 4)[::-1].copy()


def dilate_rgb(rgb, alpha, passes=14, threshold=0.05):
    out = rgb.copy()
    mask = alpha > threshold
    for _ in range(passes):
        if mask.all():
            break
        acc = np.zeros_like(out)
        cnt = np.zeros(mask.shape, dtype=np.float32)
        for dy, dx in ((-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1)):
            w = 1.0 if (dy == 0 or dx == 0) else 0.7
            src_m = np.roll(np.roll(mask, dy, axis=0), dx, axis=1)
            src_c = np.roll(np.roll(out, dy, axis=0), dx, axis=1)
            acc += src_c * (src_m[..., None] * w)
            cnt += src_m * w
        fill = (~mask) & (cnt > 0)
        out[fill] = acc[fill] / cnt[fill, None]
        mask = mask | fill
    return out


def save_rgba_image(arr_u8, path, fmt="WEBP", quality=85):
    h, w, _ = arr_u8.shape
    img = bpy.data.images.new("_export", width=w, height=h, alpha=True, float_buffer=False)
    f32 = (arr_u8[::-1].astype(np.float32) / 255.0).ravel()
    img.pixels.foreach_set(f32)
    scene = bpy.context.scene
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = fmt
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "8"
    if fmt == "WEBP":
        scene.render.image_settings.quality = quality
    img.save_render(path, scene=scene)
    bpy.data.images.remove(img)


def downsample_half(arr):
    h, w, c = arr.shape
    return arr.reshape(h // 2, 2, w // 2, 2, c).mean(axis=(1, 3))


def bake_all(out_dir, tile_px=512):
    os.makedirs(out_dir, exist_ok=True)
    t0 = time.time()
    scene = setup_scene(tile_px)

    mat_albedo = make_material("M_Albedo", "albedo")
    mat_norm = make_material("M_NormTrans", "normal_trans")
    mat_ao = make_material("M_AO", "ao")
    mat_snow = make_material("M_Snow", "snow")
    mat_hold = make_material("M_Holdout", "holdout")

    atlas_px = tile_px * 4
    color_atlas = np.zeros((atlas_px, atlas_px, 4), dtype=np.float32)
    detail_atlas = np.zeros((atlas_px, atlas_px, 4), dtype=np.float32)
    detail_atlas[..., :4] = 0.5
    snow_atlas = np.zeros((atlas_px, atlas_px, 4), dtype=np.float32)
    snow_atlas[..., 1] = 0.5
    snow_atlas[..., 2] = 0.5

    boughs = [
        ("long_lower", 107, 0, 0),
        ("mid_bough", 211, 1, 0),
        ("short_top", 313, 2, 0),
        ("dead_lower", 419, 3, 0),
        ("tip_leader", 521, 0, 1),
        ("end_on", 631, 1, 1),
    ]

    tmp_exr = os.path.join(out_dir, "_tmp_pass.exr")

    for kind, seed, col_i, row_i in boughs:
        ts = time.time()
        branch_obj, snow_obj = build_bough(kind, seed)
        print(f"Built {kind}: branch {len(branch_obj.data.polygons)} faces, snow {len(snow_obj.data.polygons)} faces", flush=True)

        # Pass 1: Bare branch albedo + coverage
        snow_obj.hide_render = True
        branch_obj.hide_render = False
        branch_obj.data.materials.clear()
        branch_obj.data.materials.append(mat_albedo)
        alb_raw = render_to_array(scene, 16, tmp_exr)
        cov = np.clip(alb_raw[..., 3], 0.0, 1.0)
        safe_a = np.where(cov > 0.01, cov, 1.0)[..., None]
        alb_rgb = np.where(cov[..., None] > 0.01, np.clip(alb_raw[..., :3] / safe_a, 0.0, 1.0), 0.0)
        alb_rgb = dilate_rgb(alb_rgb, cov, passes=16, threshold=0.04)

        # Pass 2: Bare branch normal XY + translucency
        branch_obj.data.materials[0] = mat_norm
        nt_raw = render_to_array(scene, 8, tmp_exr)
        nt_a = np.clip(nt_raw[..., 3], 0.0, 1.0)
        safe_nt = np.where(nt_a > 0.01, nt_a, 1.0)[..., None]
        nt_rgb = np.where(nt_a[..., None] > 0.01, np.clip(nt_raw[..., :3] / safe_nt, 0.0, 1.0), np.array([0.5, 0.5, 0.5]))
        nt_rgb = dilate_rgb(nt_rgb, nt_a, passes=16, threshold=0.04)

        # Pass 3: Bare branch raytraced AO
        branch_obj.data.materials[0] = mat_ao
        ao_raw = render_to_array(scene, 12, tmp_exr)
        ao_a = np.clip(ao_raw[..., 3], 0.0, 1.0)
        safe_ao = np.where(ao_a > 0.01, ao_a, 1.0)
        ao_val = np.where(ao_a > 0.01, np.clip(ao_raw[..., 0] / safe_ao, 0.0, 1.0), 0.5)
        ao_val = dilate_rgb(ao_val[..., None], ao_a, passes=16, threshold=0.04)[..., 0]
        ao_val = np.clip((ao_val - 0.12) / 0.88, 0.08, 1.0)

        # Pass 4: Seamless snow cushion over branch (needles above snow cut through as holdout!)
        snow_obj.hide_render = False
        branch_obj.data.materials[0] = mat_hold
        snow_obj.data.materials.clear()
        snow_obj.data.materials.append(mat_snow)
        sn_raw = render_to_array(scene, 12, tmp_exr)
        sn_cov = np.clip(sn_raw[..., 3], 0.0, 1.0)
        safe_sn = np.where(sn_cov > 0.01, sn_cov, 1.0)[..., None]
        sn_rgb = np.where(sn_cov[..., None] > 0.01, np.clip(sn_raw[..., :3] / safe_sn, 0.0, 1.0), np.array([0.5, 0.5, 0.0]))
        sn_nxy = dilate_rgb(sn_rgb[..., :2], sn_cov, passes=10, threshold=0.04)
        sn_ret = sn_rgb[..., 2] * sn_cov

        y0, y1 = row_i * tile_px, (row_i + 1) * tile_px
        x0, x1 = col_i * tile_px, (col_i + 1) * tile_px

        # Keep clean 6-pixel transparent padding around every bough tile so hardware filtering never bleeds across borders.
        pad = max(6, tile_px // 64)
        cov = np.where(cov < 0.04, 0.0, cov)
        sn_cov = np.where(sn_cov < 0.04, 0.0, sn_cov)
        sn_ret = np.where(sn_cov < 0.04, 0.0, sn_ret)
        for arr_m in (cov, sn_cov, sn_ret):
            arr_m[:pad, :] = 0.0
            arr_m[-pad:, :] = 0.0
            arr_m[:, :pad] = 0.0
            arr_m[:, -pad:] = 0.0

        color_atlas[y0:y1, x0:x1, :3] = np.sqrt(np.clip(alb_rgb, 0.0, 1.0))
        color_atlas[y0:y1, x0:x1, 3] = cov

        detail_atlas[y0:y1, x0:x1, 0] = nt_rgb[..., 0]
        detail_atlas[y0:y1, x0:x1, 1] = nt_rgb[..., 1]
        detail_atlas[y0:y1, x0:x1, 2] = ao_val
        detail_atlas[y0:y1, x0:x1, 3] = nt_rgb[..., 2]

        snow_atlas[y0:y1, x0:x1, 0] = sn_cov
        snow_atlas[y0:y1, x0:x1, 1] = sn_nxy[..., 0]
        snow_atlas[y0:y1, x0:x1, 2] = sn_nxy[..., 1]
        snow_atlas[y0:y1, x0:x1, 3] = sn_ret

        bpy.data.objects.remove(branch_obj, do_unlink=True)
        bpy.data.objects.remove(snow_obj, do_unlink=True)
        for m in list(bpy.data.meshes):
            if m.users == 0:
                bpy.data.meshes.remove(m)
        print(f"Baked {kind} in {time.time() - ts:.1f}s (cov={cov.mean():.3f}, snow={sn_cov.mean():.3f})", flush=True)

    if os.path.exists(tmp_exr):
        os.remove(tmp_exr)

    to_u8 = lambda a: np.clip(np.round(a * 255.0), 0, 255).astype(np.uint8)
    detail_half = downsample_half(detail_atlas)
    snow_half = downsample_half(snow_atlas)

    np.save(os.path.join(out_dir, "boughs_color.npy"), color_atlas)
    np.save(os.path.join(out_dir, "boughs_detail.npy"), detail_atlas)
    np.save(os.path.join(out_dir, "boughs_snow.npy"), snow_atlas)

    save_rgba_image(to_u8(color_atlas), os.path.join(out_dir, "tree_color.webp"), "WEBP", quality=84)
    save_rgba_image(to_u8(detail_half), os.path.join(out_dir, "tree_detail.webp"), "WEBP", quality=84)
    save_rgba_image(to_u8(snow_half), os.path.join(out_dir, "tree_snow.webp"), "WEBP", quality=82)

    h_b = tile_px * 2
    bg = np.array([0.28, 0.42, 0.62], dtype=np.float32)
    c_top, s_top, d_top = color_atlas[:h_b], snow_atlas[:h_b], detail_atlas[:h_b]
    bare_rgb = (c_top[..., :3] ** 2) * (0.35 + 0.65 * d_top[..., 2:3])
    bare_srgb = np.power(np.clip(bare_rgb * 2.2, 0.0, 1.0), 1.0 / 2.2)
    bare_comp = bare_srgb * c_top[..., 3:4] + bg * (1.0 - c_top[..., 3:4])

    sn_nx = s_top[..., 1] * 2.0 - 1.0
    sn_ny = s_top[..., 2] * 2.0 - 1.0
    sn_nz = np.sqrt(np.clip(1.0 - sn_nx * sn_nx - sn_ny * sn_ny, 0.0, 1.0))
    sn_lit = np.clip(0.45 + 0.55 * (sn_nx * 0.55 + sn_ny * 0.30 + sn_nz * 0.78), 0.22, 1.0)
    sn_col = np.stack([sn_lit * 0.90, sn_lit * 0.94, sn_lit * 0.99], axis=-1)
    comb_a = np.maximum(c_top[..., 3], s_top[..., 0])
    wint_fg = bare_srgb * (1.0 - s_top[..., 0:1]) + sn_col * s_top[..., 0:1]
    wint_comp = wint_fg * comb_a[..., None] + bg * (1.0 - comb_a[..., None])

    preview = np.concatenate([bare_comp, wint_comp], axis=0)
    preview_rgba = np.concatenate([preview, np.ones((*preview.shape[:2], 1), dtype=np.float32)], axis=-1)
    save_rgba_image(to_u8(downsample_half(preview_rgba)), os.path.join(out_dir, "preview_boughs.png"), "PNG")

    for fn in ("tree_color.webp", "tree_detail.webp", "tree_snow.webp"):
        p = os.path.join(out_dir, fn)
        print(f"  {fn}: {os.path.getsize(p) / 1024:.1f} KB")
    print(f"Done baking all 6 boughs in {time.time() - t0:.1f}s", flush=True)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out_dir = argv[0] if len(argv) > 0 else "core/target/trees/sheets"
    tile_px = int(argv[1]) if len(argv) > 1 else 512
    bake_all(out_dir, tile_px)
