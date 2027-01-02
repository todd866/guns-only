#!/usr/bin/env python3
"""Procedural broadleaf twig & bark modeller and orthographic baker for Blender 5.2+.

Run headless:
    nice -n 10 blender -b -t 12 --python tools/workshop/trees/bake_broadleaf.py -- OUT_DIR [TILE_PX]

Builds six true 3D deciduous twigs by rule (4 seen from the side, 2 seen from above) with fine
quarter-area leaves arranged in loose open sprays (>= 35-55% sky holes) on branching dark twiglets,
all strictly confined within each trimmed hexagonal card hull so no polygon border ever clips a leaf,
plus three matched winter/late-autumn states built from the exact same woody skeleton:
  - bare woody twig filigree
  - sparse twig with a few marcescent leaves left
  - rime and snow clinging along the twigs for winter

Also bakes two seamless tileable bark strips (with 16 px periodic wrap borders for seam-free mipping)
into two reserved 256x256 cells in Row 1 right of the same Layer 1 atlas:
  - (col=5, row=3): deeply furrowed grey-brown bark (cottonwood, oak, willow, bush)
  - (col=7, row=3): white paper birch bark with horizontal dark lenticels and rough bands

Colour stays out of the baked sheets (all seasonal and bark tinting happens in scenery.wgsl):
  - leaf_color.webp  (2048x2048 RGBA): R=lightness (sqrt), G=wood/furrow mask, B=turn/patch var, A=cov (1.0 on bark)
  - leaf_detail.webp (1024x1024 RGBA): R=normal X, G=normal Y, B=AO, A=translucency (or roughness on bark)
  - leaf_winter.webp (1024x1024 RGBA): R=bare twig cov, G=few-leaves cov, B=rime/snow cov, A=snow retention

Atlas layout (2048x2048, 8x8 grid of 256x256 cells):
  Row 0-1 (y=0..512):          [0..3] 4 side twigs (512x512 each): cottonwood, oak, birch, bush
  Row 2-3 left (x=0..1024):    [4..5] 2 top twigs (512x512 each): broad, airy
  Row 2-3 right (x=1024..2048): 6 overhead impostors + 2 tileable bark strips (256x256 each):
      (4,2) cottonwood top 0, (5,2) cottonwood top 1, (6,2) oak top 0, (7,2) oak top 1
      (4,3) birch top 0,      (5,3) BARK_FURROWED,    (6,3) bush top 0, (7,3) BARK_BIRCH
  Row 4-7 (y=1024..2048):      4 species x 8 side impostor views (256x256 each)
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
        # Per-vertex attributes: (lightness_lin, wood_mask, turn_bias, translucency)
        self.attrs = []

    def add_tube(self, pts, radii, sides, light_fn, wood_mask=1.0, turn_val=0.35, trans=0.0):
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
            ref = np.array([0.0, 0.0, 1.0]) if abs(tang[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
            u = np.cross(tang, ref)
            un = np.linalg.norm(u)
            u = u / un if un > 1e-8 else prev_u
            v = np.cross(tang, u)
            prev_u = u
            lval = light_fn(t)
            for s in range(sides):
                ang = math.tau * s / sides
                off = (math.cos(ang) * u + math.sin(ang) * v) * r
                self.verts.append((float(p[0] + off[0]), float(p[1] + off[1]), float(p[2] + off[2])))
                self.attrs.append((lval, wood_mask, turn_val, trans))
        for i in range(n_pts - 1):
            r0 = base_v + i * sides
            r1 = base_v + (i + 1) * sides
            for s in range(sides):
                sn = (s + 1) % sides
                self.faces.append((r0 + s, r0 + sn, r1 + sn, r1 + s))
        tip_c = len(self.verts)
        last = pts[-1]
        self.verts.append((float(last[0]), float(last[1]), float(last[2])))
        self.attrs.append((light_fn(1.0), wood_mask, turn_val, trans))
        r_last = base_v + (n_pts - 1) * sides
        for s in range(sides):
            sn = (s + 1) % sides
            self.faces.append((r_last + s, r_last + sn, tip_c))

    def add_leaf(self, origin, forward, right, up, length, width, shape, lightness, turn_bias, trans, curl=0.14):
        """Add one true 3D curved leaf blade with petiole, midrib crease, and species outline."""
        b = len(self.verts)
        l_base = lightness * 0.72
        l_mid = lightness
        l_tip = min(0.98, lightness * 1.18)
        t_mid = min(1.0, trans)
        t_edge = min(1.0, trans * 1.18)

        def pt(along, across, lift):
            p = origin + forward * (along * length) + right * (across * width) + up * (lift * length)
            return (float(p[0]), float(p[1]), float(p[2]))

        if shape == "oak":
            # Deeply lobed 5-lobe oak leaf
            fold = 0.08 * width / max(length, 1e-4)
            coords = [
                (0.00, 0.00, 0.00, l_base, t_mid * 0.72),
                (0.24, -0.44, fold, l_mid, t_edge),
                (0.28, 0.00, -0.02, l_mid, t_mid),
                (0.24, 0.44, fold, l_mid, t_edge),
                (0.42, -0.14, 0.01, l_mid, t_mid),
                (0.42, 0.14, 0.01, l_mid, t_mid),
                (0.62, -0.62, fold * 1.1 - curl * 0.30, l_tip, t_edge),
                (0.62, 0.00, -curl * 0.28, l_mid, t_mid),
                (0.62, 0.62, fold * 1.1 - curl * 0.30, l_tip, t_edge),
                (0.76, -0.18, -curl * 0.50, l_mid, t_mid),
                (0.76, 0.18, -curl * 0.50, l_mid, t_mid),
                (0.90, -0.34, -curl * 0.78, l_tip, t_edge),
                (0.90, 0.34, -curl * 0.78, l_tip, t_edge),
                (1.00, 0.00, -curl, l_tip, t_edge),
            ]
            for a, s, u, lv, tr in coords:
                self.verts.append(pt(a, s, u))
                self.attrs.append((lv, 0.0, turn_bias, tr))
            self.faces.extend([
                (b + 0, b + 1, b + 2), (b + 0, b + 2, b + 3),
                (b + 1, b + 4, b + 2), (b + 2, b + 5, b + 3),
                (b + 4, b + 6, b + 7), (b + 4, b + 7, b + 2),
                (b + 2, b + 7, b + 5), (b + 5, b + 7, b + 8),
                (b + 6, b + 9, b + 7), (b + 7, b + 10, b + 8),
                (b + 9, b + 11, b + 7), (b + 7, b + 12, b + 10),
                (b + 11, b + 13, b + 7), (b + 7, b + 13, b + 12),
            ])
        elif shape == "cottonwood":
            # Deltoid/heart-shaped cottonwood leaf
            fold = 0.07
            coords = [
                (0.00, 0.00, 0.00, l_base, t_mid * 0.72),
                (0.14, -0.44, fold * 0.8, l_mid, t_edge),
                (0.14, 0.44, fold * 0.8, l_mid, t_edge),
                (0.36, -0.58, fold, l_mid, t_edge),
                (0.36, 0.00, -0.02, l_mid, t_mid),
                (0.36, 0.58, fold, l_mid, t_edge),
                (0.68, -0.36, fold * 0.7 - curl * 0.42, l_tip, t_edge),
                (0.68, 0.00, -curl * 0.38, l_mid, t_mid),
                (0.68, 0.36, fold * 0.7 - curl * 0.42, l_tip, t_edge),
                (1.00, 0.00, -curl, l_tip, t_edge),
            ]
            for a, s, u, lv, tr in coords:
                self.verts.append(pt(a, s, u))
                self.attrs.append((lv, 0.0, turn_bias, tr))
            self.faces.extend([
                (b + 0, b + 1, b + 4), (b + 0, b + 4, b + 2),
                (b + 1, b + 3, b + 4), (b + 2, b + 4, b + 5),
                (b + 3, b + 6, b + 7), (b + 3, b + 7, b + 4),
                (b + 4, b + 7, b + 8), (b + 4, b + 8, b + 5),
                (b + 6, b + 9, b + 7), (b + 7, b + 9, b + 8),
            ])
        elif shape == "birch":
            # Pointed diamond / ovate birch leaf
            fold = 0.07
            coords = [
                (0.00, 0.00, 0.00, l_base, t_mid * 0.80),
                (0.36, -0.45, fold - curl * 0.15, l_mid, t_edge),
                (0.42, 0.00, -0.02 - curl * 0.15, l_mid, t_mid),
                (0.36, 0.45, fold - curl * 0.15, l_mid, t_edge),
                (0.72, -0.22, -curl * 0.55, l_tip, t_edge),
                (0.72, 0.22, -curl * 0.55, l_tip, t_edge),
                (1.00, 0.00, -curl, l_tip, t_edge),
            ]
            for a, s, u, lv, tr in coords:
                self.verts.append(pt(a, s, u))
                self.attrs.append((lv, 0.0, turn_bias, tr))
            self.faces.extend([
                (b + 0, b + 1, b + 2), (b + 0, b + 2, b + 3),
                (b + 1, b + 4, b + 2), (b + 2, b + 5, b + 3),
                (b + 4, b + 6, b + 2), (b + 2, b + 6, b + 5),
            ])
        else:
            # Oval/elliptic shrub/beech leaf
            fold = 0.075
            coords = [
                (0.00, 0.00, 0.00, l_base, t_mid * 0.76),
                (0.35, -0.46, fold - curl * 0.15, l_mid, t_edge),
                (0.48, 0.00, -0.02 - curl * 0.20, l_mid, t_mid),
                (0.35, 0.46, fold - curl * 0.15, l_mid, t_edge),
                (0.74, -0.32, fold * 0.5 - curl * 0.55, l_tip, t_edge),
                (0.74, 0.32, fold * 0.5 - curl * 0.55, l_tip, t_edge),
                (1.00, 0.00, -curl, l_tip, t_edge),
            ]
            for a, s, u, lv, tr in coords:
                self.verts.append(pt(a, s, u))
                self.attrs.append((lv, 0.0, turn_bias, tr))
            self.faces.extend([
                (b + 0, b + 1, b + 2), (b + 0, b + 2, b + 3),
                (b + 1, b + 4, b + 2), (b + 2, b + 5, b + 3),
                (b + 4, b + 6, b + 2), (b + 2, b + 6, b + 5),
            ])

    def to_object(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.verts, [], self.faces)
        mesh.update()
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        col_attr = mesh.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="POINT")
        if self.attrs:
            col_attr.data.foreach_set("color", np.asarray(self.attrs, dtype=np.float32).ravel())
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj


def fractal_noise3(x, y, z, seed):
    v = 0.0
    amp = 0.55
    freq = 1.0
    for i in range(3):
        s = seed * 1.31 + i * 6.73
        fx, fy, fz = x * freq, y * freq, z * freq
        v += amp * (math.sin(fx * 7.1 + fy * 5.3 + s) * math.cos(fy * 6.4 - fz * 4.2 + s * 1.2))
        amp *= 0.5
        freq *= 2.1
    return v


def inside_card_hull(x, y, top_view, margin=0.045):
    """Exact convex hull check matching broadleaf.rs side_twig_hex / top_twig_hex so ZERO leaves clip on polygon edges."""
    if top_view:
        # Matches top_twig_hex: (0, -0.44), (-0.42, -0.22), (-0.42, 0.22), (0, 0.44), (0.42, 0.22), (0.42, -0.22)
        lim = 0.42 - margin
        if abs(x) > lim * 0.96:
            return False
        if abs(y) + 0.54 * abs(x) > lim:
            return False
        return True
    else:
        # Matches side_twig_hex: (0,-0.47), (-0.47,-0.22), (-0.47,0.28), (0,0.47), (0.47,0.28), (0.47,-0.22)
        # Keep a clean margin inside all 6 edges so every outer leaf tip terminates organically in alpha!
        ax = abs(x)
        if ax > 0.45 - margin:
            return False
        if y > 0.46 - margin or y < -0.46 + margin:
            return False
        # Upper shoulders: line from (0, 0.47) to (0.47, 0.28) -> y + 0.404*|x| <= 0.47
        if y + 0.42 * ax > 0.46 - margin:
            return False
        # Lower shoulders: line from (0, -0.47) to (0.47, -0.22) -> -y + 0.532*|x| <= 0.47
        if -y + 0.55 * ax > 0.46 - margin:
            return False
        return True


def clamp_to_hull(pt, top_view, margin=0.065):
    """Softly pull twig waypoints inside the card hull so woody tips stay cleanly inside."""
    x, y = float(pt[0]), float(pt[1])
    for _ in range(12):
        if inside_card_hull(x, y, top_view, margin=margin):
            break
        x *= 0.92
        y *= 0.92
    pt[0], pt[1] = x, y
    return pt


def build_rime_mesh(name, rime_tracks, seed, top_view):
    """Build organic rime and winter snow ribbons clinging to the upper sides of bare twigs."""
    if not rime_tracks:
        mesh = bpy.data.meshes.new(name)
        obj = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(obj)
        return obj

    mb = bpy.data.metaballs.new(name + "_mb")
    mb.resolution = 0.0085
    mb.render_resolution = 0.0085
    mb.threshold = 0.62

    rng = random.Random(seed + 991)
    for pts, rads, weight in rime_tracks:
        if rng.random() > weight:
            continue
        n_pts = len(pts)
        for i in range(n_pts - 1):
            p0, p1 = pts[i], pts[i + 1]
            r0, r1 = rads[i], rads[i + 1]
            seg = p1 - p0
            slen = float(np.linalg.norm(seg))
            if slen < 1e-4:
                continue
            steps = max(3, int(slen / 0.009))
            for k in range(steps):
                u = (k + 0.5) / steps
                p = p0 + seg * u
                if not inside_card_hull(p[0], p[1], top_view, margin=0.05):
                    continue
                r = r0 * (1.0 - u) + r1 * u
                off_y = r * 0.72 if not top_view else 0.0
                off_z = r * 0.95 + 0.003
                rad_x = max(0.0095, r * 2.05) * rng.uniform(0.88, 1.18)
                rad_y = max(0.0090, r * 1.85) * rng.uniform(0.88, 1.18)
                rad_z = max(0.0085, r * 1.55)
                el = mb.elements.new(type="ELLIPSOID")
                el.co = (float(p[0]), float(p[1] + off_y), float(p[2] + off_z))
                el.radius = 1.0
                el.size_x = float(rad_x)
                el.size_y = float(rad_y)
                el.size_z = float(rad_z)
                el.stiffness = 2.2

    mb_obj = bpy.data.objects.new(name + "_mb_obj", mb)
    bpy.context.collection.objects.link(mb_obj)
    deps = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(mb_obj.evaluated_get(deps))
    mesh.name = name
    bpy.data.objects.remove(mb_obj, do_unlink=True)
    bpy.data.metaballs.remove(mb)

    n_verts = len(mesh.vertices)
    if n_verts > 0:
        coords = np.empty(n_verts * 3, dtype=np.float32)
        mesh.vertices.foreach_get("co", coords)
        pts = coords.reshape(n_verts, 3)
        colors = np.ones((n_verts, 4), dtype=np.float32)
        for i in range(n_verts):
            x, y, z = float(pts[i, 0]), float(pts[i, 1]), float(pts[i, 2])
            n1 = fractal_noise3(x * 2.6, y * 2.6, z * 2.6, seed)
            pts[i, 0] = max(-0.44, min(0.44, x + 0.005 * n1))
            pts[i, 1] = max(-0.44, min(0.44, y + 0.005 * n1))
            pts[i, 2] = z + 0.004 * n1
            ret = max(0.15, min(1.0, 0.55 + 0.35 * n1 + (0.20 * y if not top_view else 0.10)))
            colors[i] = (1.0, 1.0, 1.0, ret)
        mesh.vertices.foreach_set("co", pts.ravel())
        mesh.update()
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
        col_attr = mesh.color_attributes.new(name="Col", type="FLOAT_COLOR", domain="POINT")
        col_attr.data.foreach_set("color", colors.ravel())

    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj


def populate_leaves_on_shoot(
    leaves_full, leaves_sparse, pts, rads, rng, cfg, shoot_outer_frac, top_view, shoot_turn_shift=0.0, sparse_keep_prob=0.14
):
    """Attach fine quarter-area petioled single leaves in loose sprays with open sky holes and high leaf-to-leaf contrast."""
    segs = [pts[i + 1] - pts[i] for i in range(len(pts) - 1)]
    lens = [float(np.linalg.norm(s)) for s in segs]
    total = sum(lens)
    if total < 1e-4:
        return
    count = max(3, int(total * cfg["leaf_density"]))
    golden = 2.399963229728653
    phase = rng.uniform(0.0, math.tau)
    cum = 0.0
    si = 0

    for k in range(count):
        u = (k + rng.uniform(0.10, 0.90)) / count
        if u < cfg["skip_base"]:
            continue
        # Deliberate open pockets along shoots so >= 35-55% of each card is open sky and twigs show through!
        gap_wave = math.sin(u * cfg["gap_freq"] + phase)
        if gap_wave < cfg["gap_thresh"] and rng.random() < 0.78:
            continue

        target_d = u * total
        while si < len(lens) - 1 and cum + lens[si] < target_d:
            cum += lens[si]
            si += 1
        slen = max(lens[si], 1e-7)
        frac = max(0.0, min(1.0, (target_d - cum) / slen))
        p0 = pts[si] + segs[si] * frac
        r_stem = rads[si] * (1.0 - frac) + rads[si + 1] * frac
        tang = segs[si] / slen

        ref = np.array([0.0, 0.0, 1.0]) if abs(tang[2]) < 0.90 else np.array([1.0, 0.0, 0.0])
        sx = np.cross(tang, ref)
        sx /= max(np.linalg.norm(sx), 1e-8)
        sy = np.cross(tang, sx)

        az = phase + k * golden + rng.uniform(-0.42, 0.42)
        side_dir = sx * math.cos(az) + sy * (math.sin(az) * (0.55 if not top_view else 0.78))
        cam_bias = np.array([0.0, 0.0, rng.uniform(0.05, 0.45)])
        fwd = tang * rng.uniform(0.35, 0.90) + side_dir * rng.uniform(0.55, 1.15) + cam_bias * 0.22
        if cfg["droop_leaves"] > 0.0 and not top_view:
            fwd = fwd + np.array([0.0, -cfg["droop_leaves"] * rng.uniform(0.35, 1.05), 0.0])
        fwd /= max(np.linalg.norm(fwd), 1e-8)

        # Strong 3D normal variation between neighbouring leaves (25-70 deg tilt) so sunlit/shaded leaves speckle!
        up = np.array([rng.uniform(-0.85, 0.85), rng.uniform(-0.85, 0.85), rng.uniform(0.32, 1.0)])
        up = up - fwd * np.dot(up, fwd)
        un = np.linalg.norm(up)
        if un < 1e-5:
            up = np.array([0.0, 0.0, 1.0])
        else:
            up /= un
        right = np.cross(fwd, up)
        right /= max(np.linalg.norm(right), 1e-8)
        up = np.cross(right, fwd)

        petiole = r_stem + cfg["leaf_len"] * rng.uniform(0.18, 0.48)
        origin = p0 + fwd * petiole + np.array([0.0, 0.0, rng.uniform(-0.025, 0.032)])

        size_var = rng.uniform(0.72, 1.28) * (1.0 - 0.16 * (u ** 1.6))
        llen = cfg["leaf_len"] * size_var
        lwid = cfg["leaf_wid"] * size_var * rng.uniform(0.86, 1.14)

        tip = origin + fwd * llen
        if not (inside_card_hull(origin[0], origin[1], top_view, margin=0.04) and inside_card_hull(tip[0], tip[1], top_view, margin=0.03)):
            continue

        # Strong per-leaf lightness contrast (bright sunlit flecks right beside dark shadowed leaves!)
        outer_f = max(0.0, min(1.0, 0.42 * shoot_outer_frac + 0.58 * u))
        z_lift = max(-0.18, min(0.18, origin[2] * 3.8))
        speck = rng.uniform(-0.26, 0.28)
        lightness = max(0.16, min(0.95, 0.36 + 0.34 * outer_f + z_lift + speck))
        # Dappled per-shoot and per-leaf autumn turn variation
        turn_bias = max(0.03, min(0.98, 0.24 + 0.46 * outer_f + shoot_turn_shift + rng.uniform(-0.26, 0.26)))
        trans = max(0.42, min(0.96, cfg["trans"] + rng.uniform(-0.12, 0.14)))
        curl = cfg["curl"] * rng.uniform(0.6, 1.5)

        leaves_full.add_leaf(origin, fwd, right, up, llen, lwid, cfg["shape"], lightness, turn_bias, trans, curl)
        if u < 0.75 and rng.random() < sparse_keep_prob:
            leaves_sparse.add_leaf(
                origin, fwd, right, up, llen * 0.92, lwid * 0.92, cfg["shape"],
                lightness * 0.85, min(1.0, turn_bias + 0.25), trans * 0.85, curl * 1.4
            )


def build_twig(kind, seed):
    """Build one broadleaf twig with quarter-area leaves in loose sprays and generous open sky holes."""
    rng = random.Random(seed)
    wood_full = MeshBuilder()
    wood_bare = MeshBuilder()
    leaves_full = MeshBuilder()
    leaves_sparse = MeshBuilder()
    rime_tracks = []

    top_view = kind.startswith("top_")

    # Leaf lengths ~0.022-0.029 (~half linear, ~1/4 area of Round 1!), loose clusters along fine dark twigs,
    # targeting ~0.24-0.34 full-tile coverage (~45-60% inside the hex hull -> >= 40% open sky holes!).
    cfgs = {
        "side_cottonwood": dict(
            shape="cottonwood", stem_r0=0.0085, stem_len=0.78, forks=8, sub_twigs=5,
            crook=0.052, leaf_len=0.0265, leaf_wid=0.0235, leaf_density=360,
            skip_base=0.12, gap_freq=14.0, gap_thresh=-0.06, droop_leaves=0.14,
            trans=0.76, curl=0.16, wood_light=0.26, rime_w=0.76,
        ),
        "side_oak": dict(
            shape="oak", stem_r0=0.0100, stem_len=0.76, forks=8, sub_twigs=5,
            crook=0.095, leaf_len=0.0295, leaf_wid=0.0225, leaf_density=345,
            skip_base=0.13, gap_freq=14.5, gap_thresh=-0.02, droop_leaves=0.08,
            trans=0.68, curl=0.18, wood_light=0.22, rime_w=0.74,
        ),
        "side_birch": dict(
            shape="birch", stem_r0=0.0068, stem_len=0.80, forks=8, sub_twigs=5,
            crook=0.042, leaf_len=0.0220, leaf_wid=0.0168, leaf_density=410,
            skip_base=0.10, gap_freq=15.0, gap_thresh=0.02, droop_leaves=0.70,
            trans=0.88, curl=0.14, wood_light=0.40, rime_w=0.66,
        ),
        "side_bush": dict(
            shape="oval", stem_r0=0.0075, stem_len=0.76, forks=8, sub_twigs=5,
            crook=0.065, leaf_len=0.0240, leaf_wid=0.0180, leaf_density=375,
            skip_base=0.10, gap_freq=14.0, gap_thresh=0.00, droop_leaves=0.14,
            trans=0.80, curl=0.16, wood_light=0.24, rime_w=0.70,
        ),
        "top_broad": dict(
            shape="cottonwood", stem_r0=0.0080, stem_len=0.68, forks=7, sub_twigs=5,
            crook=0.072, leaf_len=0.0265, leaf_wid=0.0230, leaf_density=380,
            skip_base=0.10, gap_freq=13.5, gap_thresh=-0.06, droop_leaves=0.0,
            trans=0.76, curl=0.16, wood_light=0.25, rime_w=0.74,
        ),
        "top_airy": dict(
            shape="birch", stem_r0=0.0065, stem_len=0.66, forks=7, sub_twigs=5,
            crook=0.060, leaf_len=0.0220, leaf_wid=0.0168, leaf_density=420,
            skip_base=0.10, gap_freq=15.0, gap_thresh=0.02, droop_leaves=0.0,
            trans=0.86, curl=0.14, wood_light=0.35, rime_w=0.66,
        ),
    }
    cfg = cfgs[kind]
    w_light = lambda t: cfg["wood_light"] * (0.85 + 0.35 * t)

    def emit_shoot(pts, rads, outer_frac, do_leaves=True, rime_w=None, turn_shift=0.0):
        wood_full.add_tube(pts, rads, 5, w_light, wood_mask=1.0, turn_val=0.35, trans=0.0)
        bare_rads = [max(0.0038, r * 1.45) for r in rads]
        wood_bare.add_tube(pts, bare_rads, 5, w_light, wood_mask=1.0, turn_val=0.35, trans=0.0)
        rime_tracks.append((pts, bare_rads, cfg["rime_w"] if rime_w is None else rime_w))
        if do_leaves:
            populate_leaves_on_shoot(
                leaves_full, leaves_sparse, pts, rads, rng, cfg, outer_frac, top_view, shoot_turn_shift=turn_shift
            )

    if top_view:
        root = np.array([-0.13 + rng.uniform(-0.04, 0.04), -0.32, -0.05])
        n_spine = 9
        spine_pts, spine_rads = [], []
        for k in range(n_spine):
            t = k / (n_spine - 1)
            x = root[0] + 0.23 * t + 0.075 * math.sin(t * math.pi * 1.7 + seed)
            y = root[1] + cfg["stem_len"] * t
            z = -0.05 + 0.06 * math.sin(t * math.pi * 0.9)
            spine_pts.append(clamp_to_hull(np.array([x, y, z]), True, margin=0.07))
            spine_rads.append(max(0.0022, cfg["stem_r0"] * (1.0 - 0.78 * (t ** 0.85))))
        emit_shoot(spine_pts, spine_rads, 0.45, do_leaves=False)

        def sample_spine(t):
            f = max(0.0, min(1.0, t)) * (n_spine - 1)
            i0 = min(n_spine - 2, int(f))
            u = f - i0
            return spine_pts[i0] * (1.0 - u) + spine_pts[i0 + 1] * u, spine_rads[i0] * (1.0 - u) + spine_rads[i0 + 1] * u

        for fi in range(cfg["forks"]):
            for side in (-1.0, 1.0):
                if (fi == 2 and side < 0) or (fi == 4 and side > 0 and rng.random() < 0.45):
                    continue
                ta = max(0.08, min(0.90, (fi + (0.35 if side > 0 else 0.0) + rng.uniform(-0.12, 0.12)) / cfg["forks"]))
                p0, r0 = sample_spine(ta)
                base_ang = side * (1.38 - 0.68 * ta + rng.uniform(-0.24, 0.24))
                reach = (0.35 * (0.65 + 0.45 * math.sin(ta * math.pi))) * rng.uniform(0.72, 1.16)
                pts, rads = [], []
                n_seg = 6
                bend = rng.uniform(-0.42, 0.42)
                for k in range(n_seg):
                    u = k / (n_seg - 1)
                    a = base_ang + bend * u * u
                    z = p0[2] + 0.045 * math.sin(u * math.pi * 0.9) + rng.uniform(-0.012, 0.012)
                    p = clamp_to_hull(p0 + np.array([math.sin(a) * reach * u, math.cos(a) * reach * u, z]), True, margin=0.065)
                    pts.append(p)
                    rads.append(max(0.0018, r0 * 0.62 * (1.0 - 0.72 * u)))
                branch_turn = rng.uniform(-0.18, 0.18)
                emit_shoot(pts, rads, 0.68, turn_shift=branch_turn)

                for bi in range(cfg["sub_twigs"]):
                    tu = 0.22 + 0.66 * (bi + rng.uniform(0.0, 0.55)) / max(1, cfg["sub_twigs"])
                    idx = min(n_seg - 2, int(tu * (n_seg - 1)))
                    tp0 = pts[idx]
                    st_dir = pts[idx + 1] - pts[idx]
                    tside = -1.0 if (bi % 2 == 0) else 1.0
                    sang = math.atan2(st_dir[0], st_dir[1]) + tside * rng.uniform(0.45, 0.95)
                    sreach = reach * rng.uniform(0.32, 0.58) * (1.12 - 0.40 * tu)
                    spts, srads = [], []
                    for m in range(4):
                        v = m / 3.0
                        p = clamp_to_hull(tp0 + np.array([
                            math.sin(sang) * sreach * v,
                            math.cos(sang) * sreach * v,
                            0.020 * math.sin(v * math.pi) - 0.012 * v,
                        ]), True, margin=0.06)
                        spts.append(p)
                        srads.append(max(0.0015, rads[idx] * 0.62 * (1.0 - 0.65 * v)))
                    emit_shoot(spts, srads, 0.94, rime_w=cfg["rime_w"] * 0.62, turn_shift=branch_turn + rng.uniform(-0.12, 0.12))
    else:
        # Side-view branching twig strictly within hex hull, with fine sub-twigs and loose leaf sprays!
        n_stem = 10
        stem_pts, stem_rads = [], []
        y0 = -0.40
        curve_dir = rng.choice((-1.0, 1.0))
        for i in range(n_stem):
            t = i / (n_stem - 1)
            x = curve_dir * 0.036 * math.sin(t * math.pi * 1.2) + cfg["crook"] * math.sin(t * 7.5 + seed) * t
            y = y0 + t * cfg["stem_len"]
            z = 0.026 * math.sin(t * math.pi) - 0.016 * t
            stem_pts.append(clamp_to_hull(np.array([x, y, z]), False, margin=0.065))
            stem_rads.append(max(0.0024, cfg["stem_r0"] * (1.0 - 0.78 * (t ** 0.85))))
        # Leave base of main stem bare wood so woody structure reads clearly!
        emit_shoot(stem_pts, stem_rads, 0.40, do_leaves=False)

        def sample_stem(t):
            f = max(0.0, min(1.0, t)) * (n_stem - 1)
            i0 = min(n_stem - 2, int(f))
            u = f - i0
            return stem_pts[i0] * (1.0 - u) + stem_pts[i0 + 1] * u, stem_rads[i0] * (1.0 - u) + stem_rads[i0 + 1] * u

        pairs = cfg["forks"]
        for pi in range(pairs):
            for side in (-1.0, 1.0):
                if 1 <= pi <= pairs - 2 and rng.random() < 0.22:
                    continue  # open bay showing sky and interior dark twigs!
                t_att = 0.12 + 0.78 * (pi + (0.28 if side > 0 else 0.0) + rng.uniform(-0.14, 0.14)) / pairs
                t_att = max(0.08, min(0.88, t_att))
                p0, r0 = sample_stem(t_att)

                env = (0.52 + 0.56 * math.sin(min(1.0, t_att * 1.25) * math.pi)) * (1.0 - 0.42 * (t_att ** 1.3))
                slen = 0.40 * env * rng.uniform(0.72, 1.20)
                if slen < 0.08:
                    continue

                base_ang = (1.14 - 0.56 * t_att) + rng.uniform(-0.20, 0.20)
                ang = side * base_ang
                dx, dy = math.sin(ang), math.cos(ang)
                spts, srads = [], []
                n_sub = 6
                droop = 0.56 if kind == "side_birch" else (0.08 if kind == "side_oak" else 0.14)
                for k in range(n_sub):
                    u = k / (n_sub - 1)
                    crook_x = cfg["crook"] * 0.68 * math.sin(u * 5.4 + pi * 2.1) * u
                    ux = dx * u + crook_x
                    uy = dy * u - droop * (u ** 1.8)
                    uz = 0.028 * math.sin(u * math.pi) + rng.uniform(-0.018, 0.018) * u
                    p = clamp_to_hull(p0 + np.array([ux * slen, uy * slen, uz]), False, margin=0.065)
                    spts.append(p)
                    srads.append(max(0.0019, r0 * 0.60 * (1.0 - 0.72 * u)))
                branch_turn = rng.uniform(-0.18, 0.18)
                emit_shoot(spts, srads, 0.70, turn_shift=branch_turn)

                n_twigs = max(2, int(cfg["sub_twigs"] * (0.55 + 0.55 * env)))
                for ti in range(n_twigs):
                    tu = 0.20 + 0.68 * (ti + rng.uniform(0.0, 0.58)) / max(1, n_twigs)
                    idx = min(n_sub - 2, int(tu * (n_sub - 1)))
                    tp0 = spts[idx]
                    st_dir = spts[idx + 1] - spts[idx]
                    tside = -1.0 if (ti % 2 == 0) else 1.0
                    tang2 = math.atan2(st_dir[0], st_dir[1]) + tside * rng.uniform(0.45, 0.92)
                    tlen = slen * rng.uniform(0.32, 0.56) * (1.10 - 0.40 * tu)
                    if tlen < 0.045:
                        continue
                    t_droop = 0.76 if kind == "side_birch" else 0.12
                    tpts, trads = [], []
                    for m in range(4):
                        v = m / 3.0
                        p = clamp_to_hull(tp0 + np.array([
                            math.sin(tang2) * tlen * v,
                            math.cos(tang2) * tlen * v - t_droop * tlen * v * v,
                            rng.uniform(-0.016, 0.016) * v,
                        ]), False, margin=0.06)
                        tpts.append(p)
                        trads.append(max(0.0015, srads[idx] * 0.65 * (1.0 - 0.62 * v)))
                    emit_shoot(tpts, trads, 0.96, rime_w=cfg["rime_w"] * 0.62, turn_shift=branch_turn + rng.uniform(-0.12, 0.12))

    wood_obj = wood_full.to_object(f"wood_{kind}")
    bare_obj = wood_bare.to_object(f"bare_{kind}")
    leaf_obj = leaves_full.to_object(f"leaves_{kind}")
    sparse_obj = leaves_sparse.to_object(f"sparse_{kind}")
    rime_obj = build_rime_mesh(f"rime_{kind}", rime_tracks, seed, top_view)
    return wood_obj, bare_obj, leaf_obj, sparse_obj, rime_obj


def periodic_value_noise(h, w, freq_x, freq_y, seed):
    """Smooth periodic 2D value noise on [0,1)^2 with integer periods (freq_x, freq_y)."""
    rng = np.random.default_rng(seed)
    grid = rng.random((freq_y, freq_x), dtype=np.float32)
    y = np.linspace(0.0, freq_y, h, endpoint=False, dtype=np.float32)
    x = np.linspace(0.0, freq_x, w, endpoint=False, dtype=np.float32)
    iy0 = np.floor(y).astype(np.int32) % freq_y
    ix0 = np.floor(x).astype(np.int32) % freq_x
    iy1 = (iy0 + 1) % freq_y
    ix1 = (ix0 + 1) % freq_x
    fy = y - np.floor(y)
    fx = x - np.floor(x)
    fy = fy * fy * (3.0 - 2.0 * fy)
    fx = fx * fx * (3.0 - 2.0 * fx)
    v00 = grid[iy0[:, None], ix0[None, :]]
    v10 = grid[iy0[:, None], ix1[None, :]]
    v01 = grid[iy1[:, None], ix0[None, :]]
    v11 = grid[iy1[:, None], ix1[None, :]]
    return (v00 * (1.0 - fx[None, :]) + v10 * fx[None, :]) * (1.0 - fy[:, None]) + (
        v01 * (1.0 - fx[None, :]) + v11 * fx[None, :]
    ) * fy[:, None]


def pad_periodic(arr, pad):
    """Wrap a periodic (P, P, C) array into a (P + 2*pad, P + 2*pad, C) cell so bilinear & mips never seam."""
    return np.pad(arr, ((pad, pad), (pad, pad), (0, 0)), mode="wrap")


def bake_bark_strips(cell_px=256):
    """Bake two seamless unlit bark strips (furrowed cottonwood/oak + white banded paper birch).
    Returns ((furrow_c, furrow_d, furrow_w), (birch_c, birch_d, birch_w)) each of shape (cell_px, cell_px, 4).
    Inner P = cell_px - 2*pad repeats periodically; outer `pad` pixels wrap seamlessly."""
    pad = cell_px // 16  # 16 px periodic border at 256 px (still >=1 px at mip 4!)
    P = cell_px - 2 * pad
    yy, xx = np.mgrid[0:P, 0:P].astype(np.float32)
    u = xx / P
    v = yy / P

    # --- 1. Deeply furrowed grey-brown bark (cottonwood / oak) ---
    # Irregular craggy vertical bark plates & deep branching fissures (like real cottonwood/oak, never regular sine stripes).
    n_coarse = periodic_value_noise(P, P, 9, 3, 101)
    n_mid = periodic_value_noise(P, P, 18, 5, 102)
    n_fine = periodic_value_noise(P, P, 36, 9, 103)
    n_warp = periodic_value_noise(P, P, 5, 4, 109) - 0.5
    # Ridged multi-octave vertical fissures with natural irregular ridge widths
    ridge1 = 1.0 - np.abs(n_coarse * 2.0 - 1.0)
    ridge2 = 1.0 - np.abs(n_mid * 2.0 - 1.0)
    # Domain-warped secondary vertical crevices so furrows fork and rejoin organically
    u_w = (u + 0.065 * n_warp + 0.030 * (n_mid - 0.5)) % 1.0
    fork_fiss = np.abs(np.sin(math.pi * (u_w * 9.0 + 0.45 * periodic_value_noise(P, P, 4, 4, 110))))
    furrow_net = np.clip(0.46 * (ridge1 ** 1.25) + 0.34 * (ridge2 ** 1.35) + 0.42 * (fork_fiss ** 0.65) - 0.14, 0.0, 1.0)
    # Flatter craggy bark plates broken by horizontal scaly cracks (like Populus deltoides bark!)
    plate_shape = np.clip((furrow_net - 0.12) / 0.72, 0.0, 1.0)
    plate_flat = np.power(plate_shape, 0.62)
    h_crack = periodic_value_noise(P, P, 22, 34, 104)
    cracks = np.clip((h_crack - 0.22) / 0.24, 0.0, 1.0)
    fine_grain = periodic_value_noise(P, P, 64, 16, 105)
    micro = periodic_value_noise(P, P, 96, 56, 106)

    height_f = np.clip(
        plate_flat * (0.76 + 0.24 * cracks) * (0.82 + 0.18 * n_fine) + 0.11 * fine_grain + 0.06 * micro - 0.08,
        0.0, 1.0,
    )
    furrow_mask = np.clip(1.0 - (height_f - 0.14) / 0.56, 0.0, 1.0) ** 1.45
    luma_f = np.clip(0.11 + 0.70 * (height_f ** 1.10) * (0.84 + 0.30 * fine_grain), 0.08, 0.92)
    patch_f = np.clip(0.22 + 0.56 * periodic_value_noise(P, P, 5, 5, 107) + 0.22 * n_mid, 0.0, 1.0)

    dh_du = (np.roll(height_f, -1, axis=1) - np.roll(height_f, 1, axis=1)) * (P * 0.036)
    dh_dv = (np.roll(height_f, -1, axis=0) - np.roll(height_f, 1, axis=0)) * (P * 0.026)
    nz = np.ones_like(height_f)
    nlen = np.sqrt(dh_du * dh_du + dh_dv * dh_dv + nz * nz)
    nx_f = (-dh_du / nlen) * 0.5 + 0.5
    ny_f = (dh_dv / nlen) * 0.5 + 0.5
    ao_f = np.clip(0.18 + 0.82 * (height_f ** 0.85), 0.16, 1.0)
    snow_f = np.clip((height_f - 0.42) * 1.9 * (0.6 + 0.4 * periodic_value_noise(P, P, 8, 8, 108)), 0.0, 1.0)

    fc = pad_periodic(np.stack([np.sqrt(luma_f), furrow_mask, patch_f, np.ones_like(luma_f)], axis=-1), pad)
    fd = pad_periodic(np.stack([nx_f, ny_f, ao_f, np.full_like(luma_f, 0.85)], axis=-1), pad)
    fw = pad_periodic(np.stack([snow_f * 0.65, furrow_mask, snow_f, np.clip(0.4 + 0.6 * height_f, 0.0, 1.0)], axis=-1), pad)

    # --- 2. White paper birch bark with crisp horizontal dark lenticels and rough dark bands ---
    rng_b = np.random.default_rng(209)
    paper_wave = periodic_value_noise(P, P, 4, 24, 201)
    fine_h = periodic_value_noise(P, P, 6, 84, 202)
    peel_edge = np.abs(np.sin(math.pi * (v * 6.0 + 0.14 * periodic_value_noise(P, P, 4, 4, 203))))

    # Thin crisp horizontal dark lenticel dashes (1 px tall, 4-22 px wide, just like real Betula papyrifera!)
    lenticels = np.zeros((P, P), dtype=np.float32)
    for _ in range(520):
        cy = int(rng_b.integers(0, P))
        cx = int(rng_b.integers(0, P))
        half_w = int(rng_b.integers(3, 18))
        tall = rng_b.random() < 0.16
        strength = float(rng_b.uniform(0.48, 0.96))
        for dx in range(-half_w, half_w + 1):
            vx = (cx + dx) % P
            wx = max(0.0, 1.0 - (abs(dx) / (half_w + 0.6)) ** 2.2)
            val = strength * wx
            if val > lenticels[cy, vx]:
                lenticels[cy, vx] = val
            if tall:
                vy2 = (cy + 1) % P
                if val * 0.72 > lenticels[vy2, vx]:
                    lenticels[vy2, vx] = val * 0.72

    # 3 rough dark horizontal bands / gnarled branch-scar patches
    rough_noise = periodic_value_noise(P, P, 24, 44, 204)
    crag = periodic_value_noise(P, P, 48, 48, 207)
    band_warp = 0.026 * (periodic_value_noise(P, P, 5, 4, 205) - 0.5)
    bands = np.zeros((P, P), dtype=np.float32)
    for bv, bw, bstr in ((0.22, 0.036, 0.94), (0.58, 0.028, 0.88), (0.85, 0.024, 0.80)):
        dist = np.abs(((v + band_warp - bv + 0.5) % 1.0) - 0.5)
        band = np.clip(1.0 - dist / (bw * (0.55 + 0.85 * rough_noise)), 0.0, 1.0) ** 1.35
        wrap_mod = np.clip(0.32 + 1.12 * periodic_value_noise(P, P, 3, 2, int(bv * 1000) + 300), 0.12, 1.0)
        bands = np.maximum(bands, band * bstr * wrap_mod * (0.50 + 0.72 * crag))

    dark_mask = np.clip(np.maximum(lenticels * 0.82, bands), 0.0, 1.0)
    # White paper is bright (0.76..0.94 linear), lenticels & dark bands drop to 0.10..0.28!
    paper_luma = 0.78 + 0.14 * paper_wave + 0.04 * fine_h - 0.06 * (1.0 - peel_edge)
    luma_b = np.clip(paper_luma * (1.0 - 0.82 * dark_mask) + 0.08 * dark_mask * rough_noise, 0.08, 0.96)
    # Warm inner peeling bark undertone in B channel
    patch_b = np.clip(0.20 + 0.50 * periodic_value_noise(P, P, 4, 8, 206) + 0.30 * (1.0 - peel_edge), 0.0, 1.0)

    # Heightfield for birch: smooth cylindrical paper with indented lenticels & rough craggy dark bands
    height_b = np.clip(
        0.72 + 0.12 * peel_edge + 0.06 * fine_h - 0.24 * lenticels - 0.44 * bands * (0.6 + 0.6 * (1.0 - rough_noise)),
        0.0, 1.0,
    )
    dh_du_b = (np.roll(height_b, -1, axis=1) - np.roll(height_b, 1, axis=1)) * (P * 0.022)
    dh_dv_b = (np.roll(height_b, -1, axis=0) - np.roll(height_b, 1, axis=0)) * (P * 0.032)
    nlen_b = np.sqrt(dh_du_b * dh_du_b + dh_dv_b * dh_dv_b + 1.0)
    nx_b = (-dh_du_b / nlen_b) * 0.5 + 0.5
    ny_b = (dh_dv_b / nlen_b) * 0.5 + 0.5
    ao_b = np.clip(1.0 - 0.58 * bands - 0.28 * lenticels, 0.28, 1.0)
    snow_b = np.clip(0.25 + 0.55 * bands + 0.20 * paper_wave, 0.0, 1.0)

    bc = pad_periodic(np.stack([np.sqrt(luma_b), dark_mask, patch_b, np.ones_like(luma_b)], axis=-1), pad)
    bd = pad_periodic(np.stack([nx_b, ny_b, ao_b, np.full_like(luma_b, 0.65)], axis=-1), pad)
    bw = pad_periodic(np.stack([snow_b * 0.55, dark_mask, snow_b * 0.85, np.clip(0.4 + 0.5 * bands, 0.0, 1.0)], axis=-1), pad)

    return (fc, fd, fw), (bc, bd, bw)


def make_material(name, mode):
    mat = bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()
    N = nt.nodes.new
    L = nt.links.new
    out = N("ShaderNodeOutputMaterial")

    if mode == "attrs":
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
    elif mode == "rime":
        attr = N("ShaderNodeAttribute")
        attr.attribute_name = "Col"
        comb = N("ShaderNodeCombineColor")
        comb.inputs["Red"].default_value = 1.0
        comb.inputs["Green"].default_value = 1.0
        L(attr.outputs["Alpha"], comb.inputs["Blue"])
        em = N("ShaderNodeEmission")
        L(comb.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], out.inputs["Surface"])
    elif mode == "mask":
        em = N("ShaderNodeEmission")
        em.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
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


def dilate_rgb(rgb, alpha, passes=10, threshold=0.05, bg_val=None):
    out = rgb.copy()
    mask = alpha > threshold
    if bg_val is not None:
        out[~mask] = bg_val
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


def save_rgba_image(arr_u8, path, fmt="WEBP", quality=82):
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

    mat_attrs = make_material("M_Attrs", "attrs")
    mat_norm = make_material("M_NormTrans", "normal_trans")
    mat_ao = make_material("M_AO", "ao")
    mat_rime = make_material("M_Rime", "rime")
    mat_mask = make_material("M_Mask", "mask")
    mat_hold = make_material("M_Holdout", "holdout")

    atlas_px = tile_px * 4
    color_atlas = np.zeros((atlas_px, atlas_px, 4), dtype=np.float32)
    detail_atlas = np.zeros((atlas_px, atlas_px, 4), dtype=np.float32)
    detail_atlas[..., :4] = 0.5
    winter_atlas = np.zeros((atlas_px, atlas_px, 4), dtype=np.float32)

    twigs = [
        ("side_cottonwood", 101, 0, 0),
        ("side_oak", 211, 1, 0),
        ("side_birch", 307, 2, 0),
        ("side_bush", 409, 3, 0),
        ("top_broad", 503, 0, 1),
        ("top_airy", 613, 1, 1),
    ]

    tmp_exr = os.path.join(out_dir, "_tmp_leaf.exr")

    for kind, seed, col_i, row_i in twigs:
        ts = time.time()
        wood_obj, bare_obj, leaf_obj, sparse_obj, rime_obj = build_twig(kind, seed)
        n_leaf_faces = len(leaf_obj.data.polygons)
        print(
            f"Built {kind}: wood {len(wood_obj.data.polygons)}f, leaves {n_leaf_faces}f, "
            f"sparse {len(sparse_obj.data.polygons)}f, rime {len(rime_obj.data.polygons)}f",
            flush=True,
        )

        def set_vis(w=False, b=False, l=False, sp=False, r=False):
            wood_obj.hide_render = not w
            bare_obj.hide_render = not b
            leaf_obj.hide_render = not l
            sparse_obj.hide_render = not sp
            rime_obj.hide_render = not r

        def set_mat(obj, m):
            obj.data.materials.clear()
            obj.data.materials.append(m)

        # Pass 1: Full leafy attributes (R=lightness_lin, G=wood_mask, B=turn_bias, A=coverage)
        set_vis(w=True, l=True)
        set_mat(wood_obj, mat_attrs)
        set_mat(leaf_obj, mat_attrs)
        raw = render_to_array(scene, 14, tmp_exr)
        cov = np.clip(raw[..., 3], 0.0, 1.0)
        safe = np.where(cov > 0.01, cov, 1.0)[..., None]
        attrs_rgb = np.where(cov[..., None] > 0.01, np.clip(raw[..., :3] / safe, 0.0, 1.0), 0.0)
        attrs_rgb = dilate_rgb(attrs_rgb, cov, passes=8, threshold=0.04, bg_val=np.array([0.45, 0.0, 0.50], dtype=np.float32))

        # Pass 2: Normal XY + translucency (thickness)
        set_mat(wood_obj, mat_norm)
        set_mat(leaf_obj, mat_norm)
        nt_raw = render_to_array(scene, 8, tmp_exr)
        nt_a = np.clip(nt_raw[..., 3], 0.0, 1.0)
        safe_nt = np.where(nt_a > 0.01, nt_a, 1.0)[..., None]
        nt_rgb = np.where(nt_a[..., None] > 0.01, np.clip(nt_raw[..., :3] / safe_nt, 0.0, 1.0), np.array([0.5, 0.5, 0.5]))
        nt_rgb = dilate_rgb(nt_rgb, nt_a, passes=8, threshold=0.04, bg_val=np.array([0.5, 0.5, 0.72], dtype=np.float32))

        # Pass 3: Raytraced AO
        set_mat(wood_obj, mat_ao)
        set_mat(leaf_obj, mat_ao)
        ao_raw = render_to_array(scene, 10, tmp_exr)
        ao_a = np.clip(ao_raw[..., 3], 0.0, 1.0)
        safe_ao = np.where(ao_a > 0.01, ao_a, 1.0)
        ao_val = np.where(ao_a > 0.01, np.clip(ao_raw[..., 0] / safe_ao, 0.0, 1.0), 0.5)
        ao_val = dilate_rgb(ao_val[..., None], ao_a, passes=8, threshold=0.04, bg_val=np.array([0.65], dtype=np.float32))[..., 0]
        ao_val = np.clip((ao_val - 0.14) / 0.86, 0.10, 1.0)

        # Pass 4a: Bare woody twigs (exact same skeleton)
        set_vis(b=True)
        set_mat(bare_obj, mat_mask)
        bare_raw = render_to_array(scene, 10, tmp_exr)
        bare_cov = np.clip(bare_raw[..., 3], 0.0, 1.0)

        # Pass 4b: Sparse twig with a few marcescent leaves left
        set_vis(b=True, sp=True)
        set_mat(bare_obj, mat_mask)
        set_mat(sparse_obj, mat_mask)
        sp_raw = render_to_array(scene, 10, tmp_exr)
        sparse_cov = np.clip(sp_raw[..., 3], 0.0, 1.0)

        # Pass 4c: Rime and winter snow clinging to bare twigs
        set_vis(b=True, r=True)
        set_mat(bare_obj, mat_hold)
        set_mat(rime_obj, mat_rime)
        rime_raw = render_to_array(scene, 8, tmp_exr)
        rime_cov = np.clip(rime_raw[..., 3], 0.0, 1.0)
        safe_r = np.where(rime_cov > 0.01, rime_cov, 1.0)
        rime_ret = np.where(rime_cov > 0.01, np.clip(rime_raw[..., 2] / safe_r, 0.0, 1.0), 0.0) * rime_cov

        # Enforce crisp transparent padding around every tile
        pad = max(6, tile_px // 64)
        for m in (cov, bare_cov, sparse_cov, rime_cov, rime_ret):
            m[m < 0.035] = 0.0
            m[:pad, :] = 0.0
            m[-pad:, :] = 0.0
            m[:, :pad] = 0.0
            m[:, -pad:] = 0.0

        y0, y1 = row_i * tile_px, (row_i + 1) * tile_px
        x0, x1 = col_i * tile_px, (col_i + 1) * tile_px

        color_atlas[y0:y1, x0:x1, 0] = np.sqrt(np.clip(attrs_rgb[..., 0], 0.0, 1.0))
        color_atlas[y0:y1, x0:x1, 1] = np.clip(attrs_rgb[..., 1], 0.0, 1.0)
        color_atlas[y0:y1, x0:x1, 2] = np.clip(attrs_rgb[..., 2], 0.0, 1.0)
        color_atlas[y0:y1, x0:x1, 3] = cov

        detail_atlas[y0:y1, x0:x1, 0] = nt_rgb[..., 0]
        detail_atlas[y0:y1, x0:x1, 1] = nt_rgb[..., 1]
        detail_atlas[y0:y1, x0:x1, 2] = ao_val
        detail_atlas[y0:y1, x0:x1, 3] = nt_rgb[..., 2]

        winter_atlas[y0:y1, x0:x1, 0] = bare_cov
        winter_atlas[y0:y1, x0:x1, 1] = sparse_cov
        winter_atlas[y0:y1, x0:x1, 2] = rime_cov
        winter_atlas[y0:y1, x0:x1, 3] = rime_ret

        for obj in (wood_obj, bare_obj, leaf_obj, sparse_obj, rime_obj):
            bpy.data.objects.remove(obj, do_unlink=True)
        for m in list(bpy.data.meshes):
            if m.users == 0:
                bpy.data.meshes.remove(m)
        print(
            f"Baked {kind} in {time.time() - ts:.1f}s "
            f"(cov={cov.mean():.3f}, bare={bare_cov.mean():.3f}, sparse={sparse_cov.mean():.3f}, rime={rime_cov.mean():.3f})",
            flush=True,
        )

    # Bake the two seamless tileable bark strips into Row 1 right: (5,3) furrowed and (7,3) birch!
    cell_px = tile_px // 2
    (fc, fd, fw), (bc, bd, bw) = bake_bark_strips(cell_px)
    for (col_b, row_b), (c_s, d_s, w_s) in [((5, 3), (fc, fd, fw)), ((7, 3), (bc, bd, bw))]:
        y0, y1 = row_b * cell_px, (row_b + 1) * cell_px
        x0, x1 = col_b * cell_px, (col_b + 1) * cell_px
        color_atlas[y0:y1, x0:x1] = c_s
        detail_atlas[y0:y1, x0:x1] = d_s
        winter_atlas[y0:y1, x0:x1] = w_s
    print(f"Baked furrowed & paper birch bark strips ({cell_px}x{cell_px} each)", flush=True)

    if os.path.exists(tmp_exr):
        os.remove(tmp_exr)

    np.save(os.path.join(out_dir, "leaf_twigs_color.npy"), color_atlas)
    np.save(os.path.join(out_dir, "leaf_twigs_detail.npy"), detail_atlas)
    np.save(os.path.join(out_dir, "leaf_twigs_winter.npy"), winter_atlas)

    to_u8 = lambda a: np.clip(np.round(a * 255.0), 0, 255).astype(np.uint8)
    detail_half = downsample_half(detail_atlas)
    winter_half = downsample_half(winter_atlas)

    save_rgba_image(to_u8(color_atlas), os.path.join(out_dir, "leaf_color.webp"), "WEBP", quality=82)
    save_rgba_image(to_u8(detail_half), os.path.join(out_dir, "leaf_detail.webp"), "WEBP", quality=82)
    save_rgba_image(to_u8(winter_half), os.path.join(out_dir, "leaf_winter.webp"), "WEBP", quality=82)

    # Preview contact sheet of the twigs + bark strips
    h_b = tile_px * 2
    bg = np.array([0.36, 0.50, 0.68], dtype=np.float32)
    c_top = color_atlas[:h_b]
    d_top = detail_atlas[:h_b]
    w_top = winter_atlas[:h_b]

    luma = (c_top[..., 0:1] ** 2) * (0.36 + 0.64 * d_top[..., 2:3])
    wood_m = c_top[..., 1:2]
    turn_m = c_top[..., 2:3]
    nx = d_top[..., 0] * 2.0 - 1.0
    ny = d_top[..., 1] * 2.0 - 1.0
    nz = np.sqrt(np.clip(1.0 - nx * nx - ny * ny, 0.0, 1.0))
    lit = np.clip(0.28 + 0.72 * np.maximum(0.0, nx * 0.62 + ny * 0.35 + nz * 0.70), 0.14, 1.0)[..., None]

    col_leaf = (1.0 - turn_m) * np.array([0.24, 0.28, 0.10]) + turn_m * np.array([0.52, 0.42, 0.14])
    col_wood = np.array([0.26, 0.22, 0.19])
    leaf_rgb = np.power(np.clip(luma * ((1.0 - wood_m) * col_leaf + wood_m * col_wood) * lit * 3.4, 0.0, 1.0), 1.0 / 2.2)
    leaf_comp = leaf_rgb * c_top[..., 3:4] + bg * (1.0 - c_top[..., 3:4])

    # Render both bark strips side-by-side in preview_bark.png with side sunlight so furrows & birch bands are clear!
    bark_previews = []
    for (c_s, d_s, base_col, dark_col) in [
        (fc, fd, np.array([0.34, 0.30, 0.25]), np.array([0.14, 0.12, 0.10])),
        (bc, bd, np.array([0.78, 0.76, 0.72]), np.array([0.16, 0.14, 0.13])),
    ]:
        bl = (c_s[..., 0:1] ** 2) * (0.35 + 0.65 * d_s[..., 2:3])
        bm = c_s[..., 1:2]
        bnx = d_s[..., 0] * 2.0 - 1.0
        bny = d_s[..., 1] * 2.0 - 1.0
        bnz = np.sqrt(np.clip(1.0 - bnx * bnx - bny * bny, 0.0, 1.0))
        blit = np.clip(0.24 + 0.86 * np.maximum(0.0, bnx * 0.78 + bny * 0.25 + bnz * 0.56), 0.16, 1.15)[..., None]
        bcol = base_col * (1.0 - bm) + dark_col * bm
        brgb = np.power(np.clip(bl * bcol * blit * 2.2, 0.0, 1.0), 1.0 / 2.2)
        bark_previews.append(np.concatenate([brgb, np.ones((*brgb.shape[:2], 1), dtype=np.float32)], axis=-1))
    save_rgba_image(to_u8(np.concatenate(bark_previews, axis=1)), os.path.join(out_dir, "preview_bark.png"), "PNG")

    bark_w = np.array([0.22, 0.17, 0.16])
    rime_w = np.array([0.88, 0.92, 0.96])
    tot_w_a = np.maximum(w_top[..., 0:1], w_top[..., 2:3])
    wint_fg = bark_w * (1.0 - w_top[..., 2:3]) + rime_w * w_top[..., 2:3]
    wint_comp = wint_fg * tot_w_a + bg * (1.0 - tot_w_a)

    sp_col = bark_w * wood_m + np.array([0.48, 0.28, 0.12]) * (1.0 - wood_m)
    sp_comp = sp_col * w_top[..., 1:2] + bg * (1.0 - w_top[..., 1:2])

    preview = np.concatenate([leaf_comp, sp_comp, wint_comp], axis=0)
    preview_rgba = np.concatenate([preview, np.ones((*preview.shape[:2], 1), dtype=np.float32)], axis=-1)
    save_rgba_image(to_u8(downsample_half(preview_rgba)), os.path.join(out_dir, "preview_broadleaf_twigs.png"), "PNG")

    for fn in ("leaf_color.webp", "leaf_detail.webp", "leaf_winter.webp"):
        p = os.path.join(out_dir, fn)
        print(f"  {fn}: {os.path.getsize(p) / 1024:.1f} KB")
    print(f"Done baking all 6 broadleaf twigs + 2 bark strips in {time.time() - t0:.1f}s", flush=True)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out_dir = argv[0] if len(argv) > 0 else "core/target/leaf2/sheets"
    tile_px = int(argv[1]) if len(argv) > 1 else 512
    bake_all(out_dir, tile_px)
