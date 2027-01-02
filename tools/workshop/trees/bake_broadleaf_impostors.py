#!/usr/bin/env python3
"""Build finished 3D Cottonwood, Oak, Birch, and Bush trees in Blender from the newly baked fine
broadleaf twig sheets, then bake 8 side views + overhead views of each into Layer 1 while
preserving the two tileable bark strips at (5,3) and (7,3).

Run headless after bake_broadleaf.py:
    nice -n 10 blender -b -t 12 --python tools/workshop/trees/bake_broadleaf_impostors.py -- OUT_DIR [TILE_PX]

Layout of the combined 2048x2048 broadleaf atlas (Layer 1, 8x8 grid of 256x256 cells):
  Row 0-1 (y=0..512):          4 side twig tiles (512x512): cottonwood, oak, birch, bush
  Row 2-3 left (x=0..1024):    2 top-down twig tiles (512x512): broad, airy
  Row 2-3 right (x=1024..2048): 6 overhead impostor views + 2 tileable bark strips (256x256 each):
      (4,2) cottonwood top 0, (5,2) cottonwood top 1, (6,2) oak top 0, (7,2) oak top 1
      (4,3) birch top 0,      (5,3) BARK_FURROWED,    (6,3) bush top 0, (7,3) BARK_BIRCH
  Rows 4-7 (y=1024..2048):     4 rows x 8 columns (256x256 each) of side views (0,45,...,315 deg):
      y=1024..1280: species 0 (cottonwood)
      y=1280..1536: species 1 (oak)
      y=1536..1792: species 2 (birch)
      y=1792..2048: species 3 (bush)
"""
import math
import os
import random
import sys
import time

import bpy
import numpy as np


TILE_UV = [
    (0, 0),  # 0: side_cottonwood
    (1, 0),  # 1: side_oak
    (2, 0),  # 2: side_birch
    (3, 0),  # 3: side_bush
    (0, 1),  # 4: top_broad
    (1, 1),  # 5: top_airy
]


def tile_uv_map(tile_id, u, v):
    col, row_top = TILE_UV[tile_id]
    au = (col + u) * 0.25
    av = 1.0 - (row_top + (1.0 - v)) * 0.25
    return (au, av)


def add_limb_tube(verts, faces, uvs, vdata, vnorms, pts, rads, sides, bark_luma, dark_foot=False, tall=16.0):
    """Add a tapered woody trunk or limb segment (vdata.a = 1.0 marks solid wood)."""
    n_pts = len(pts)
    if n_pts < 2:
        return
    base_v = len(verts)
    prev_u = np.array([1.0, 0.0, 0.0])
    for i, (p, r) in enumerate(zip(pts, rads)):
        if i == 0:
            tang = pts[1] - pts[0]
        elif i == n_pts - 1:
            tang = pts[-1] - pts[-2]
        else:
            tang = pts[i + 1] - pts[i - 1]
        tn = np.linalg.norm(tang)
        tang = tang / tn if tn > 1e-6 else np.array([0.0, 0.0, 1.0])
        ref = np.array([0.0, 0.0, 1.0]) if abs(tang[2]) < 0.92 else np.array([1.0, 0.0, 0.0])
        u = np.cross(tang, ref)
        un = np.linalg.norm(u)
        u = u / un if un > 1e-6 else prev_u
        v = np.cross(tang, u)
        prev_u = u
        hf = i / max(1, n_pts - 1)
        foot_dark = max(0.0, 1.0 - max(0.0, float(p[2])) / max(0.8, tall * 0.15)) if dark_foot else 0.0
        bl = bark_luma * (1.0 - 0.78 * foot_dark) * (0.80 + 0.22 * hf)
        for s in range(sides):
            ang = math.tau * s / sides
            n = math.cos(ang) * u + math.sin(ang) * v
            pos = p + n * r
            verts.append((float(pos[0]), float(pos[1]), float(pos[2])))
            vnorms.append((float(n[0]), float(n[1]), float(n[2])))
            vdata.append((bl, 1.0, 0.30, 1.0))
    for i in range(n_pts - 1):
        r0 = base_v + i * sides
        r1 = base_v + (i + 1) * sides
        for s in range(sides):
            sn = (s + 1) % sides
            faces.append((r0 + s, r0 + sn, r1 + sn, r1 + s))
            uvs.extend([(0.0, 0.0)] * 4)


def build_broadleaf_mesh(species, seed):
    """Build one finished 3D deciduous tree/bush matching the Round 2 broadleaf.rs architecture:
    12-18 varied clumps starting at a third of height or lower, real forking limbs, smaller
    mixed-angle cards with whole-crown depth darkening, and natural twiggy outlines."""
    rng = random.Random(seed)
    verts, faces, uvs, vdata, vnorms = [], [], [], [], []

    if species == "cottonwood":
        tall, spread, bark_luma = 22.0, 10.6, 0.24
        side_tile, top_tile = 0, 4
        crown_base = tall * 0.27
    elif species == "oak":
        tall, spread, bark_luma = 17.5, 11.4, 0.20
        side_tile, top_tile = 1, 4
        crown_base = tall * 0.23
    elif species == "birch":
        tall, spread, bark_luma = 16.0, 6.4, 0.72
        side_tile, top_tile = 2, 5
        crown_base = tall * 0.21
    else:  # bush
        tall, spread, bark_luma = 2.6, 2.7, 0.22
        side_tile, top_tile = 3, 5
        crown_base = tall * 0.14

    crown_mid = np.array([0.0, 0.0, 0.5 * (crown_base + tall)])
    crown_rx = spread * 1.04
    crown_ry = (tall - crown_base) * 0.52
    wind_ang = rng.uniform(0.0, math.tau)
    wind_vec = np.array([math.cos(wind_ang), math.sin(wind_ang)])
    clumps = []  # (center_np, radius, turn_zone, height_frac, outer)

    if species == "bush":
        n_stems = 7
        for i in range(n_stems):
            ang = math.tau * i / n_stems + rng.uniform(-0.28, 0.28)
            ca, sa = math.cos(ang), math.sin(ang)
            wind_dot = ca * wind_vec[0] + sa * wind_vec[1]
            reach = spread * rng.uniform(0.46, 0.88) * (1.0 - 0.18 * max(0.0, wind_dot))
            h_tip = tall * rng.uniform(0.54, 0.94)
            pts = [
                np.array([ca * 0.08, sa * 0.08, -0.05]),
                np.array([ca * reach * 0.46, sa * reach * 0.46, h_tip * 0.46]),
                np.array([ca * reach * 0.84, sa * reach * 0.84, h_tip * 0.82]),
            ]
            add_limb_tube(verts, faces, uvs, vdata, vnorms, pts, [0.055, 0.036, 0.015], 5, bark_luma, False, tall)
            clump_r = spread * rng.uniform(0.28, 0.40)
            cpos = np.array([ca * reach * 0.72, sa * reach * 0.72, h_tip * 0.78])
            clumps.append((cpos, clump_r, 0.45 + 0.45 * (h_tip / tall), h_tip / tall, True))
            if i % 2 == 0:
                clumps.append((np.array([ca * reach * 0.42, sa * reach * 0.42, h_tip * 0.52]), clump_r * 0.82, 0.35, 0.5, False))
        clumps.append((np.array([0.18 * spread, -0.14 * spread, tall * 0.78]), spread * 0.34, 0.90, 0.95, True))
        clumps.append((np.array([-0.22 * spread, 0.16 * spread, tall * 0.64]), spread * 0.32, 0.78, 0.80, True))
    else:
        lean_x = rng.uniform(-0.04, 0.04) * tall
        lean_y = rng.uniform(-0.04, 0.04) * tall
        r_base = tall * (0.029 if species == "oak" else (0.0155 if species == "birch" else 0.025))
        stem_top_z = tall * (0.54 if species == "oak" else (0.78 if species == "birch" else 0.66))
        is_birch = (species == "birch")

        trunk_pts, trunk_rads = [], []
        n_t = 7
        for k in range(n_t):
            t = k / (n_t - 1)
            z = -0.25 + (stem_top_z + 0.25) * t
            sway = 0.022 * tall * math.sin(t * 4.2 + seed) * t
            trunk_pts.append(np.array([lean_x * t + sway, lean_y * t - sway * 0.5, z]))
            trunk_rads.append(r_base * (1.30 if k == 0 else max(0.16, 1.0 - 0.74 * t)))
        add_limb_tube(verts, faces, uvs, vdata, vnorms, trunk_pts, trunk_rads, 7, bark_luma, is_birch, tall)

        def sample_trunk(u):
            f = max(0.0, min(1.0, u)) * (n_t - 1)
            i0 = min(n_t - 2, int(f))
            fr = f - i0
            return trunk_pts[i0] * (1.0 - fr) + trunk_pts[i0 + 1] * fr, trunk_rads[i0] * (1.0 - fr) + trunk_rads[i0 + 1] * fr

        if species in ("cottonwood", "oak"):
            n_leaders = 2 if species == "cottonwood" else 1
            for li in range(n_leaders):
                sp_root, sp_r = sample_trunk(0.44 if li == 0 else 0.58)
                sp_ang = wind_ang + 1.65 + li * 2.55
                out_sp = spread * (0.34 if species == "oak" else 0.28)
                sp_mid = sp_root + np.array([math.cos(sp_ang) * out_sp * 0.65, math.sin(sp_ang) * out_sp * 0.65, tall * 0.16])
                sp_end = sp_mid + np.array([math.cos(sp_ang) * out_sp * 0.55, math.sin(sp_ang) * out_sp * 0.55, min(tall * 0.17, tall * 0.80 - sp_mid[2])])
                sp_tip = sp_mid + (sp_end - sp_mid) * 0.72
                add_limb_tube(verts, faces, uvs, vdata, vnorms, [sp_root, sp_mid, sp_tip], [sp_r * 0.68, sp_r * 0.40, sp_r * 0.10], 5, bark_luma, False, tall)
                sp_hf = max(0.0, min(1.0, (sp_end[2] - crown_base) / max(1.0, tall - crown_base)))
                clumps.append((sp_end, spread * 0.36, sp_hf, sp_hf, True))

        n_limbs = 10 if species in ("cottonwood", "birch") else 9
        for li in range(n_limbs):
            is_top = (li >= n_limbs - 2)
            u0 = max(0.24, min(0.48, (crown_base * 0.96) / max(1.0, stem_top_z)))
            u_att = (0.84 + 0.12 * (li - (n_limbs - 2))) if is_top else (u0 + (0.84 - u0) * (li / max(1, n_limbs - 3)))
            att_pt, att_r = sample_trunk(u_att)
            ang = li * 2.399963 + rng.uniform(-0.20, 0.20)
            ca, sa = math.cos(ang), math.sin(ang)
            wind_dot = ca * wind_vec[0] + sa * wind_vec[1]
            thin_mul = 1.0 - 0.22 * max(0.0, wind_dot)
            if species == "birch":
                height_env = max(0.38, min(1.08, 1.05 - 0.50 * u_att))
            elif species == "cottonwood":
                height_env = max(0.58, min(1.12, 0.82 + 0.32 * math.sin(u_att * math.pi)))
            else:
                height_env = max(0.62, min(1.12, 0.94 + 0.20 * math.sin(u_att * math.pi)))

            if is_top:
                is_peak = (li == n_limbs - 1)
                off = spread * (0.12 if is_peak else 0.30) * thin_mul
                z_end = tall * (0.87 if is_peak else 0.78)
                end_pt = np.array([att_pt[0] + ca * off, att_pt[1] + sa * off, z_end])
                tip_pt = att_pt + (end_pt - att_pt) * 0.78
                mid_pt = 0.50 * att_pt + 0.50 * tip_pt + np.array([ca * off * 0.25, sa * off * 0.25, tall * 0.03])
                l_rad = att_r * 0.56
                add_limb_tube(verts, faces, uvs, vdata, vnorms, [att_pt, mid_pt, tip_pt], [l_rad, l_rad * 0.50, l_rad * 0.14], 5, bark_luma, False, tall)
                clump_r = spread * (0.37 if species == "oak" else (0.44 if species == "birch" else 0.40)) * rng.uniform(0.86, 1.12)
                hf = 0.98 if is_peak else 0.84
                clumps.append((end_pt, clump_r, hf, hf, True))
                f_ang = ang + 1.55
                f_off = spread * (0.24 if is_peak else 0.36) * thin_mul
                f_end = np.array([att_pt[0] + math.cos(f_ang) * f_off, att_pt[1] + math.sin(f_ang) * f_off, max(crown_base + 1.0, z_end - tall * 0.05)])
                clumps.append((f_end, clump_r * 0.90, hf - 0.08, hf - 0.08, True))
            else:
                r_frac = (0.56 if species == "oak" else (0.42 if species == "birch" else 0.50)) * height_env * rng.uniform(0.72, 1.14) * thin_mul
                z_rise = tall * (0.13 if species == "oak" else (0.12 if species == "birch" else 0.19)) + rng.uniform(-0.025, 0.025) * tall
                z_end = max(crown_base + tall * 0.04, min(tall * 0.84, att_pt[2] + z_rise))
                end_pt = np.array([att_pt[0] + ca * spread * r_frac, att_pt[1] + sa * spread * r_frac, z_end])
                tip_pt = att_pt + (end_pt - att_pt) * 0.76
                elbow_z = -tall * 0.010 if species == "oak" else tall * 0.028
                crook = rng.uniform(-0.11, 0.11) * spread * r_frac
                mid1 = att_pt + (tip_pt - att_pt) * 0.45 + np.array([-sa * crook, ca * crook, elbow_z * 0.6])
                mid2 = att_pt + (tip_pt - att_pt) * 0.78 + np.array([sa * crook * 0.5, -ca * crook * 0.5, elbow_z])
                l_rad = att_r * 0.48
                add_limb_tube(verts, faces, uvs, vdata, vnorms, [att_pt, mid1, mid2, tip_pt], [l_rad, l_rad * 0.58, l_rad * 0.34, l_rad * 0.12], 5, bark_luma, False, tall)
                clump_r = spread * (0.38 if species == "oak" else (0.46 if species == "birch" else 0.40)) * rng.uniform(0.78, 1.16) * thin_mul
                hf = max(0.0, min(1.0, (z_end - crown_base) / max(1.0, tall - crown_base)))
                clumps.append((end_pt, clump_r, hf, hf, True))

                # Forking Y-sub-limb for 14-18 varied clumps!
                if li < (n_limbs - 2 if species in ("cottonwood", "oak") else 6):
                    f_side = 1.0 if li % 2 == 0 else -1.0
                    f_ang = ang + f_side * rng.uniform(0.55, 0.90)
                    f_reach = spread * r_frac * rng.uniform(0.44, 0.68)
                    f_z = max(crown_base + tall * 0.04, min(tall * 0.86, mid1[2] + tall * rng.uniform(0.05, 0.14)))
                    f_end = np.array([mid1[0] + math.cos(f_ang) * f_reach, mid1[1] + math.sin(f_ang) * f_reach, f_z])
                    f_tip = mid1 + (f_end - mid1) * 0.72
                    add_limb_tube(verts, faces, uvs, vdata, vnorms, [mid1, f_tip], [l_rad * 0.44, l_rad * 0.14], 4, bark_luma, False, tall)
                    f_hf = max(0.0, min(1.0, (f_z - crown_base) / max(1.0, tall - crown_base)))
                    clumps.append((f_end, clump_r * rng.uniform(0.78, 1.04), f_hf, f_hf, True))

        mid_t, _ = sample_trunk(0.56)
        clumps.append((np.array([mid_t[0] - wind_vec[0] * spread * 0.10, mid_t[1] - wind_vec[1] * spread * 0.10, (crown_base + tall) * 0.46]), spread * 0.44, 0.44, 0.44, False))
        up_t, _ = sample_trunk(0.76)
        clumps.append((np.array([up_t[0] + wind_vec[0] * spread * 0.10, up_t[1] + wind_vec[1] * spread * 0.10, (crown_base + tall) * 0.64]), spread * 0.40, 0.68, 0.68, False))

    def add_twig_card(center, fwd, right, up, length, half_w, tile_id, clump_c, turn_z, card_luma, is_top):
        b0 = len(verts)
        if is_top:
            pts_uv = [
                (0.50, 0.06, 0.0, -0.44),
                (0.08, 0.28, -0.42, -0.22),
                (0.08, 0.72, -0.42, 0.22),
                (0.50, 0.94, 0.0, 0.44),
                (0.92, 0.72, 0.42, 0.22),
                (0.92, 0.28, 0.42, -0.22),
            ]
            for u, v, sx, sy in pts_uv:
                r2 = (sx * sx + sy * sy) / 0.22
                sag = -0.15 * length * min(1.0, r2)
                p = center + right * (sx * 2.0 * half_w) + fwd * (sy * 2.0 * length * 0.5) + up * sag
                verts.append((float(p[0]), float(p[1]), float(p[2])))
                dx, dy, dz = (p[0] - crown_mid[0]) / crown_rx, (p[1] - crown_mid[1]) / crown_rx, (p[2] - crown_mid[2]) / crown_ry
                wn = np.array([dx, dy, dz * 1.12 + 0.28])
                wn /= max(np.linalg.norm(wn), 1e-4)
                ln = p - clump_c
                ln /= max(np.linalg.norm(ln), 1e-4)
                n = wn * 0.78 + ln * 0.22
                n /= max(np.linalg.norm(n), 1e-4)
                vnorms.append((float(n[0]), float(n[1]), float(n[2])))
                shell = math.sqrt(dx * dx + dy * dy + dz * dz)
                shell_f = max(0.0, min(1.0, (shell - 0.16) / 0.90))
                hn = max(0.0, min(1.0, (p[2] - crown_base) / max(0.5, tall - crown_base)))
                depth_l = max(0.56, min(1.0, (0.62 + 0.22 * shell_f + 0.18 * hn) * card_luma))
                vdata.append((depth_l, 0.0, turn_z, 0.0))
        else:
            pts_uv = [
                (0.50, 0.03, 0.0, -0.47),
                (0.03, 0.28, -0.94, -0.22),
                (0.03, 0.78, -0.94, 0.28),
                (0.50, 0.97, 0.0, 0.47),
                (0.97, 0.78, 0.94, 0.28),
                (0.97, 0.28, 0.94, -0.22),
            ]
            for u, v, sx, sy in pts_uv:
                bow = -0.18 * half_w * (sx * sx + sy * sy * 1.4)
                p = center + fwd * (sy * length) + right * (sx * half_w) + up * bow
                verts.append((float(p[0]), float(p[1]), float(p[2])))
                dx, dy, dz = (p[0] - crown_mid[0]) / crown_rx, (p[1] - crown_mid[1]) / crown_rx, (p[2] - crown_mid[2]) / crown_ry
                wn = np.array([dx, dy, dz * 1.12 + 0.14])
                wn /= max(np.linalg.norm(wn), 1e-4)
                ln = p - clump_c
                ln /= max(np.linalg.norm(ln), 1e-4)
                n = wn * 0.78 + ln * 0.22
                n /= max(np.linalg.norm(n), 1e-4)
                vnorms.append((float(n[0]), float(n[1]), float(n[2])))
                shell = math.sqrt(dx * dx + dy * dy + dz * dz)
                shell_f = max(0.0, min(1.0, (shell - 0.16) / 0.90))
                hn = max(0.0, min(1.0, (p[2] - crown_base) / max(0.5, tall - crown_base)))
                depth_l = max(0.52, min(1.0, (0.58 + 0.24 * shell_f + 0.20 * hn) * card_luma))
                vdata.append((depth_l, 0.0, turn_z, 0.0))

        for k in range(1, 5):
            faces.append((b0, b0 + k, b0 + k + 1))
            uvs.extend([
                tile_uv_map(tile_id, pts_uv[0][0], pts_uv[0][1]),
                tile_uv_map(tile_id, pts_uv[k][0], pts_uv[k][1]),
                tile_uv_map(tile_id, pts_uv[k + 1][0], pts_uv[k + 1][1]),
            ])

    for ci, (cc, cr, tz, hf, outer) in enumerate(clumps):
        cr_eff = cr * (1.08 if species == "birch" else 1.06)
        n_sprays = 4 if (species != "bush" and outer) else 3
        for si in range(n_sprays):
            ang = math.tau * si / n_sprays + ci * 1.618 + rng.uniform(-0.28, 0.28)
            ca, sa = math.cos(ang), math.sin(ang)
            tilt_up = rng.uniform(-0.10, 0.50) if species == "birch" else rng.uniform(0.06, 0.78)
            up_n = np.array([ca * math.cos(tilt_up), sa * math.cos(tilt_up), math.sin(tilt_up)])
            right = np.array([-sa, ca, 0.0])
            fwd = np.cross(right, up_n)
            fwd /= max(np.linalg.norm(fwd), 1e-5)
            roll = rng.uniform(-0.52, 0.52)
            cr_r, sr_r = math.cos(roll), math.sin(roll)
            r_rot = right * cr_r + fwd * sr_r
            f_rot = -right * sr_r + fwd * cr_r

            rad_off = cr_eff * rng.uniform(0.24, 0.48)
            pos = cc + np.array([ca * rad_off, sa * rad_off, rng.uniform(-0.28, 0.22) * cr_eff])
            slen = cr_eff * rng.uniform(1.12, 1.46)
            hw = slen * rng.uniform(0.48, 0.62)
            c_tz = max(0.0, min(1.0, tz + rng.uniform(-0.24, 0.24)))
            add_twig_card(pos, f_rot, r_rot, up_n, slen, hw, side_tile, cc, c_tz, rng.uniform(0.82, 1.16), is_top=False)

        # 1 overhead canopy cap card per clump
        ang = ci * 1.9 + rng.uniform(0.0, math.tau)
        ca, sa = math.cos(ang), math.sin(ang)
        tilt = rng.uniform(0.18, 0.48)
        up_c = np.array([ca * math.sin(tilt), sa * math.sin(tilt), math.cos(tilt)])
        right_c = np.array([-sa, ca, 0.0])
        fwd_c = np.cross(up_c, right_c)
        cap_pos = cc + np.array([rng.uniform(-0.16, 0.16) * cr_eff, rng.uniform(-0.16, 0.16) * cr_eff, cr_eff * 0.26])
        cap_s = cr_eff * rng.uniform(0.88, 1.12)
        add_twig_card(cap_pos, fwd_c, right_c, up_c, cap_s, cap_s * 0.50, top_tile, cc, min(1.0, tz + 0.16), rng.uniform(0.86, 1.16), is_top=True)

    mesh = bpy.data.meshes.new(f"tree_{species}")
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))

    uv_layer = mesh.uv_layers.new(name="UVMap")
    for idx, uv in enumerate(uvs):
        uv_layer.data[idx].uv = uv

    vd_attr = mesh.color_attributes.new(name="VData", type="FLOAT_COLOR", domain="POINT")
    vd_attr.data.foreach_set("color", np.asarray(vdata, dtype=np.float32).ravel())

    nm_attr = mesh.color_attributes.new(name="CrownNorm", type="FLOAT_COLOR", domain="POINT")
    nc = [(n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5, 1.0) for n in vnorms]
    nm_attr.data.foreach_set("color", np.asarray(nc, dtype=np.float32).ravel())

    obj = bpy.data.objects.new(f"tree_{species}", mesh)
    bpy.context.collection.objects.link(obj)
    return obj, tall, spread


def make_impostor_material(name, mode, img_col, img_det, img_win):
    mat = bpy.data.materials.new(name)
    nt = mat.node_tree
    nt.nodes.clear()
    N = nt.nodes.new
    L = nt.links.new
    out = N("ShaderNodeOutputMaterial")

    uv = N("ShaderNodeUVMap")
    uv.uv_map = "UVMap"
    vdata = N("ShaderNodeAttribute")
    vdata.attribute_name = "VData"
    sep_vd = N("ShaderNodeSeparateColor")
    L(vdata.outputs["Color"], sep_vd.inputs["Color"])
    is_solid = N("ShaderNodeMath")
    is_solid.operation = "GREATER_THAN"
    is_solid.inputs[1].default_value = 0.5
    L(vdata.outputs["Alpha"], is_solid.inputs[0])

    tex_c = N("ShaderNodeTexImage")
    tex_c.image = img_col
    L(uv.outputs["UV"], tex_c.inputs["Vector"])
    sep_c = N("ShaderNodeSeparateColor")
    L(tex_c.outputs["Color"], sep_c.inputs["Color"])

    tex_d = N("ShaderNodeTexImage")
    tex_d.image = img_det
    L(uv.outputs["UV"], tex_d.inputs["Vector"])
    sep_d = N("ShaderNodeSeparateColor")
    L(tex_d.outputs["Color"], sep_d.inputs["Color"])

    tex_w = N("ShaderNodeTexImage")
    tex_w.image = img_win
    L(uv.outputs["UV"], tex_w.inputs["Vector"])
    sep_w = N("ShaderNodeSeparateColor")
    L(tex_w.outputs["Color"], sep_w.inputs["Color"])

    transp = N("ShaderNodeBsdfTransparent")
    mix_s = N("ShaderNodeMixShader")
    L(transp.outputs["BSDF"], mix_s.inputs[1])
    L(mix_s.outputs["Shader"], out.inputs["Surface"])

    cov_full = N("ShaderNodeMath")
    cov_full.operation = "MAXIMUM"
    L(tex_c.outputs["Alpha"], cov_full.inputs[0])
    L(is_solid.outputs["Value"], cov_full.inputs[1])

    if mode == "attrs":
        luma_sq = N("ShaderNodeMath")
        luma_sq.operation = "MULTIPLY"
        L(sep_c.outputs["Red"], luma_sq.inputs[0])
        L(sep_c.outputs["Red"], luma_sq.inputs[1])

        # Modulate leaf lightness by whole-crown depth darkening stored in VData.R!
        leaf_luma = N("ShaderNodeMath")
        leaf_luma.operation = "MULTIPLY"
        L(luma_sq.outputs["Value"], leaf_luma.inputs[0])
        L(sep_vd.outputs["Red"], leaf_luma.inputs[1])

        luma = N("ShaderNodeMix")
        luma.data_type = "FLOAT"
        L(is_solid.outputs["Value"], luma.inputs["Factor"])
        L(leaf_luma.outputs["Value"], luma.inputs["A"])
        L(sep_vd.outputs["Red"], luma.inputs["B"])

        wmask = N("ShaderNodeMath")
        wmask.operation = "MAXIMUM"
        L(sep_c.outputs["Green"], wmask.inputs[0])
        L(is_solid.outputs["Value"], wmask.inputs[1])

        turn = N("ShaderNodeMix")
        turn.data_type = "FLOAT"
        turn.inputs["Factor"].default_value = 0.55
        L(sep_c.outputs["Blue"], turn.inputs["A"])
        L(sep_vd.outputs["Blue"], turn.inputs["B"])

        comb = N("ShaderNodeCombineColor")
        L(luma.outputs["Result"], comb.inputs["Red"])
        L(wmask.outputs["Value"], comb.inputs["Green"])
        L(turn.outputs["Result"], comb.inputs["Blue"])

        em = N("ShaderNodeEmission")
        L(comb.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(cov_full.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "normal":
        cn = N("ShaderNodeAttribute")
        cn.attribute_name = "CrownNorm"
        em = N("ShaderNodeEmission")
        L(cn.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(cov_full.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "ao_trans":
        ao = N("ShaderNodeAmbientOcclusion")
        ao.samples = 14
        ao.inputs["Distance"].default_value = 3.4
        ao.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)

        soft_b = N("ShaderNodeMapRange")
        soft_b.inputs["From Min"].default_value = 0.0
        soft_b.inputs["From Max"].default_value = 1.0
        soft_b.inputs["To Min"].default_value = 0.50
        soft_b.inputs["To Max"].default_value = 1.0
        L(sep_d.outputs["Blue"], soft_b.inputs["Value"])
        twig_ao = N("ShaderNodeMath")
        twig_ao.operation = "MAXIMUM"
        L(soft_b.outputs["Result"], twig_ao.inputs[0])
        L(is_solid.outputs["Value"], twig_ao.inputs[1])

        tot_ao = N("ShaderNodeMath")
        tot_ao.operation = "MULTIPLY"
        L(ao.outputs["AO"], tot_ao.inputs[0])
        L(twig_ao.outputs["Value"], tot_ao.inputs[1])

        inv_s = N("ShaderNodeMath")
        inv_s.operation = "SUBTRACT"
        inv_s.inputs[0].default_value = 1.0
        L(is_solid.outputs["Value"], inv_s.inputs[1])
        trans = N("ShaderNodeMath")
        trans.operation = "MULTIPLY"
        L(tex_d.outputs["Alpha"], trans.inputs[0])
        L(inv_s.outputs["Value"], trans.inputs[1])

        comb = N("ShaderNodeCombineColor")
        L(tot_ao.outputs["Value"], comb.inputs["Red"])
        L(trans.outputs["Value"], comb.inputs["Green"])
        comb.inputs["Blue"].default_value = 0.0
        em = N("ShaderNodeEmission")
        L(comb.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(cov_full.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "winter_bare":
        cov_b = N("ShaderNodeMath")
        cov_b.operation = "MAXIMUM"
        L(sep_w.outputs["Red"], cov_b.inputs[0])
        L(is_solid.outputs["Value"], cov_b.inputs[1])
        em = N("ShaderNodeEmission")
        em.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(cov_b.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "winter_sparse":
        cov_sp = N("ShaderNodeMath")
        cov_sp.operation = "MAXIMUM"
        L(sep_w.outputs["Green"], cov_sp.inputs[0])
        L(is_solid.outputs["Value"], cov_sp.inputs[1])
        em = N("ShaderNodeEmission")
        em.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(cov_sp.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "winter_rime":
        geom = N("ShaderNodeNewGeometry")
        sep_gn = N("ShaderNodeSeparateXYZ")
        L(geom.outputs["True Normal"], sep_gn.inputs["Vector"])
        up_limb = N("ShaderNodeMapRange")
        up_limb.inputs["From Min"].default_value = 0.15
        up_limb.inputs["From Max"].default_value = 0.70
        up_limb.clamp = True
        L(sep_gn.outputs["Z"], up_limb.inputs["Value"])

        limb_rime = N("ShaderNodeMath")
        limb_rime.operation = "MULTIPLY"
        L(is_solid.outputs["Value"], limb_rime.inputs[0])
        L(up_limb.outputs["Result"], limb_rime.inputs[1])

        rime_cov = N("ShaderNodeMath")
        rime_cov.operation = "MAXIMUM"
        L(sep_w.outputs["Blue"], rime_cov.inputs[0])
        L(limb_rime.outputs["Value"], rime_cov.inputs[1])

        rime_ret = N("ShaderNodeMath")
        rime_ret.operation = "MAXIMUM"
        L(tex_w.outputs["Alpha"], rime_ret.inputs[0])
        L(limb_rime.outputs["Value"], rime_ret.inputs[1])

        comb = N("ShaderNodeCombineColor")
        L(rime_cov.outputs["Value"], comb.inputs["Red"])
        L(rime_ret.outputs["Value"], comb.inputs["Green"])
        comb.inputs["Blue"].default_value = 0.0
        em = N("ShaderNodeEmission")
        L(comb.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(rime_cov.outputs["Value"], mix_s.inputs["Fac"])

    return mat


def dilate_rgb(rgb, alpha, passes=6, threshold=0.04, bg_val=None):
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


def save_rgba_image(arr_u8, path, fmt="WEBP", quality=76):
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


def bake_impostors(out_dir, tile_px=512):
    t0 = time.time()
    color_atlas = np.load(os.path.join(out_dir, "leaf_twigs_color.npy"))
    detail_atlas = np.load(os.path.join(out_dir, "leaf_twigs_detail.npy"))
    winter_atlas = np.load(os.path.join(out_dir, "leaf_twigs_winter.npy"))

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.max_bounces = 2
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 0
    scene.cycles.transparent_max_bounces = 18

    cell = tile_px // 2  # 256x256 square impostor cells
    scene.render.resolution_x = cell
    scene.render.resolution_y = cell
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Raw"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0.0
    scene.view_settings.gamma = 1.0
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    scene.render.image_settings.color_depth = "32"
    scene.world = bpy.data.worlds.new("W")

    img_col = bpy.data.images.load(os.path.join(out_dir, "leaf_color.webp"))
    img_col.colorspace_settings.name = "Non-Color"
    img_col.alpha_mode = "CHANNEL_PACKED"
    img_det = bpy.data.images.load(os.path.join(out_dir, "leaf_detail.webp"))
    img_det.colorspace_settings.name = "Non-Color"
    img_det.alpha_mode = "CHANNEL_PACKED"
    img_win = bpy.data.images.load(os.path.join(out_dir, "leaf_winter.webp"))
    img_win.colorspace_settings.name = "Non-Color"
    img_win.alpha_mode = "CHANNEL_PACKED"

    mat_attrs = make_impostor_material("LImp_Attrs", "attrs", img_col, img_det, img_win)
    mat_nrm = make_impostor_material("LImp_Nrm", "normal", img_col, img_det, img_win)
    mat_ao = make_impostor_material("LImp_AO", "ao_trans", img_col, img_det, img_win)
    mat_bare = make_impostor_material("LImp_Bare", "winter_bare", img_col, img_det, img_win)
    mat_sparse = make_impostor_material("LImp_Sparse", "winter_sparse", img_col, img_det, img_win)
    mat_rime = make_impostor_material("LImp_Rime", "winter_rime", img_col, img_det, img_win)

    cam_data = bpy.data.cameras.new("ImpCam")
    cam_data.type = "ORTHO"
    cam_data.clip_start = 0.1
    cam_data.clip_end = 200.0
    cam_obj = bpy.data.objects.new("ImpCam", cam_data)
    bpy.context.collection.objects.link(cam_obj)
    scene.camera = cam_obj

    tmp_exr = os.path.join(out_dir, "_tmp_limp.exr")

    species_list = [
        (0, "cottonwood", 701),
        (1, "oak", 809),
        (2, "birch", 911),
        (3, "bush", 1013),
    ]

    def bake_view(tree_obj, cam_pos, cam_rot, cam_right, cam_up, ortho_scale, y0, x0):
        cam_data.ortho_scale = ortho_scale
        cam_obj.location = cam_pos
        cam_obj.rotation_euler = cam_rot

        tree_obj.data.materials.clear()
        tree_obj.data.materials.append(mat_attrs)
        raw = render_to_array(scene, 10, tmp_exr)
        cov = np.clip(raw[..., 3], 0.0, 1.0)
        safe = np.where(cov > 0.01, cov, 1.0)[..., None]
        attrs = np.where(cov[..., None] > 0.01, np.clip(raw[..., :3] / safe, 0.0, 1.0), 0.0)
        attrs = dilate_rgb(attrs, cov, passes=5, threshold=0.04, bg_val=np.array([0.42, 0.0, 0.50], dtype=np.float32))

        tree_obj.data.materials[0] = mat_nrm
        nrm_raw = render_to_array(scene, 6, tmp_exr)
        na = np.clip(nrm_raw[..., 3], 0.0, 1.0)
        safe_n = np.where(na > 0.01, na, 1.0)[..., None]
        wn = np.where(na[..., None] > 0.01, nrm_raw[..., :3] / safe_n, 0.5) * 2.0 - 1.0
        nx = np.clip(wn[..., 0] * cam_right[0] + wn[..., 1] * cam_right[1] + wn[..., 2] * cam_right[2], -1.0, 1.0) * 0.5 + 0.5
        ny = np.clip(wn[..., 0] * cam_up[0] + wn[..., 1] * cam_up[1] + wn[..., 2] * cam_up[2], -1.0, 1.0) * 0.5 + 0.5
        nxy = dilate_rgb(np.stack([nx, ny], axis=-1), na, passes=5, threshold=0.04, bg_val=np.array([0.5, 0.5], dtype=np.float32))

        tree_obj.data.materials[0] = mat_ao
        ao_raw = render_to_array(scene, 8, tmp_exr)
        aa = np.clip(ao_raw[..., 3], 0.0, 1.0)
        safe_ao = np.where(aa > 0.01, aa, 1.0)[..., None]
        aot = np.where(aa[..., None] > 0.01, np.clip(ao_raw[..., :2] / safe_ao, 0.0, 1.0), 0.5)
        aot = dilate_rgb(aot, aa, passes=5, threshold=0.04, bg_val=np.array([0.60, 0.55], dtype=np.float32))

        tree_obj.data.materials[0] = mat_bare
        bare_cov = np.clip(render_to_array(scene, 6, tmp_exr)[..., 3], 0.0, 1.0)

        tree_obj.data.materials[0] = mat_sparse
        sparse_cov = np.clip(render_to_array(scene, 6, tmp_exr)[..., 3], 0.0, 1.0)

        tree_obj.data.materials[0] = mat_rime
        r_raw = render_to_array(scene, 6, tmp_exr)
        ra = np.clip(r_raw[..., 3], 0.0, 1.0)
        safe_r = np.where(ra > 0.01, ra, 1.0)[..., None]
        rval = np.where(ra[..., None] > 0.01, np.clip(r_raw[..., :2] / safe_r, 0.0, 1.0), 0.0)
        rime_cov = np.clip(rval[..., 0] * ra * 1.35, 0.0, 1.0)
        rime_ret = np.clip(rval[..., 1] * ra * 1.35, 0.0, 1.0)

        pad = max(6, cell // 36)
        for m in (cov, bare_cov, sparse_cov, rime_cov, rime_ret):
            m[m < 0.04] = 0.0
            m[:pad, :] = 0.0
            m[-pad:, :] = 0.0
            m[:, :pad] = 0.0
            m[:, -pad:] = 0.0

        y1, x1 = y0 + cell, x0 + cell
        color_atlas[y0:y1, x0:x1, 0] = np.sqrt(np.clip(attrs[..., 0], 0.0, 1.0))
        color_atlas[y0:y1, x0:x1, 1] = attrs[..., 1]
        color_atlas[y0:y1, x0:x1, 2] = attrs[..., 2]
        color_atlas[y0:y1, x0:x1, 3] = cov

        detail_atlas[y0:y1, x0:x1, 0] = nxy[..., 0]
        detail_atlas[y0:y1, x0:x1, 1] = nxy[..., 1]
        detail_atlas[y0:y1, x0:x1, 2] = np.clip(aot[..., 0] * 1.15, 0.14, 1.0)
        detail_atlas[y0:y1, x0:x1, 3] = aot[..., 1]

        winter_atlas[y0:y1, x0:x1, 0] = bare_cov
        winter_atlas[y0:y1, x0:x1, 1] = sparse_cov
        winter_atlas[y0:y1, x0:x1, 2] = rime_cov
        winter_atlas[y0:y1, x0:x1, 3] = rime_ret

    for sp_idx, sp_name, seed in species_list:
        ts = time.time()
        tree_obj, tall, spread = build_broadleaf_mesh(sp_name, seed)
        coords = np.array([v.co for v in tree_obj.data.vertices], dtype=np.float64)
        max_r = float(np.max(np.hypot(coords[:, 0], coords[:, 1])))
        z_max = float(np.max(coords[:, 2]))
        ortho_side = max(z_max * 1.16, max_r * 2.22)
        ortho_top = max_r * 2.22
        dist = max(48.0, ortho_side * 2.2)
        target_z = z_max * 0.48
        print(f"Built {sp_name}: {len(tree_obj.data.polygons)} faces, z_max={z_max:.1f}m, max_r={max_r:.1f}m, ortho={ortho_side:.1f}m", flush=True)

        side_pitch = math.radians(12.0)
        row_y0 = (4 + sp_idx) * cell
        for vk in range(8):
            az = math.tau * vk / 8.0
            horiz = dist * math.cos(side_pitch)
            cam_pos = (math.sin(az) * horiz, math.cos(az) * horiz, target_z + dist * math.sin(side_pitch))
            cam_rot = (math.pi * 0.5 - side_pitch, 0.0, math.pi - az)
            cam_right = np.array([-math.cos(az), math.sin(az), 0.0], dtype=np.float32)
            cam_up = np.array([-math.sin(az) * math.sin(side_pitch), -math.cos(az) * math.sin(side_pitch), math.cos(side_pitch)], dtype=np.float32)
            bake_view(tree_obj, cam_pos, cam_rot, cam_right, cam_up, ortho_side, row_y0, vk * cell)

        # Measure exact non-empty UV bounds across the 8 side views so broadleaf.rs registers seamlessly!
        row_cov = color_atlas[row_y0:row_y0 + cell, :, 3].reshape(cell, 8, cell)
        u_max_dev, v_bot_min, v_top_max = 0.0, 1.0, 0.0
        for vk in range(8):
            m = row_cov[:, vk, :] > 0.12
            if m.any():
                ys, xs = np.where(m)
                u_max_dev = max(u_max_dev, max(abs(xs.min() / cell - 0.5), abs(xs.max() / cell - 0.5)))
                v_bot_min = min(v_bot_min, 1.0 - ys.max() / cell)
                v_top_max = max(v_top_max, 1.0 - ys.min() / cell)
        print(f"  {sp_name} measured side UV bounds: u_half={u_max_dev + 0.015:.3f}, v_bot={max(0.03, v_bot_min - 0.01):.3f}, v_top={min(0.97, v_top_max + 0.01):.3f}", flush=True)

        # Overhead views: cottonwood & oak get 2 views; birch & bush get 1 view (preserving bark at (5,3) & (7,3)!).
        top_pitch = math.radians(68.0)
        top_row = 2 + (sp_idx // 2)
        top_col_base = 4 + (sp_idx % 2) * 2
        top_angles = (0.0, math.pi * 0.5) if sp_idx < 2 else (0.0,)
        for tk, az in enumerate(top_angles):
            horiz = dist * math.cos(top_pitch)
            cam_pos = (math.sin(az) * horiz, math.cos(az) * horiz, target_z + dist * math.sin(top_pitch))
            cam_rot = (math.pi * 0.5 - top_pitch, 0.0, math.pi - az)
            cam_right = np.array([-math.cos(az), math.sin(az), 0.0], dtype=np.float32)
            cam_up = np.array([-math.sin(az) * math.sin(top_pitch), -math.cos(az) * math.sin(top_pitch), math.cos(top_pitch)], dtype=np.float32)
            bake_view(tree_obj, cam_pos, cam_rot, cam_right, cam_up, ortho_top, top_row * cell, (top_col_base + tk) * cell)

        bpy.data.objects.remove(tree_obj, do_unlink=True)
        for m in list(bpy.data.meshes):
            if m.users == 0:
                bpy.data.meshes.remove(m)
        print(f"Baked 8 side + {len(top_angles)} overhead views of {sp_name} in {time.time() - ts:.1f}s", flush=True)

    if os.path.exists(tmp_exr):
        os.remove(tmp_exr)

    to_u8 = lambda a: np.clip(np.round(a * 255.0), 0, 255).astype(np.uint8)
    color_out = color_atlas.copy()
    color_out[..., 3] = np.where(
        color_out[..., 3] < 0.04, 0.0,
        np.where(color_out[..., 3] > 0.92, 1.0, np.round(color_out[..., 3] * 15.0) / 15.0)
    )
    detail_half = downsample_half(detail_atlas)
    detail_half[..., 3] = np.round(detail_half[..., 3] * 7.0) / 7.0
    winter_half = downsample_half(winter_atlas)
    for k in range(3):
        winter_half[..., k] = np.where(winter_half[..., k] < 0.04, 0.0, winter_half[..., k])
    winter_half[..., 3] = np.where(winter_half[..., 2] < 0.04, 0.0, np.round(winter_half[..., 3] * 7.0) / 7.0)

    save_rgba_image(to_u8(color_out), os.path.join(out_dir, "leaf_color.webp"), "WEBP", quality=76)
    save_rgba_image(to_u8(detail_half), os.path.join(out_dir, "leaf_detail.webp"), "WEBP", quality=72)
    save_rgba_image(to_u8(winter_half), os.path.join(out_dir, "leaf_winter.webp"), "WEBP", quality=72)

    # Preview contact sheet of the entire 2048x2048 broadleaf atlas (quiet straw-yellow autumn tinted)
    bg = np.array([0.42, 0.56, 0.74], dtype=np.float32)
    luma = (color_atlas[..., 0:1] ** 2) * (0.36 + 0.64 * detail_atlas[..., 2:3])
    wood = color_atlas[..., 1:2]
    turn = color_atlas[..., 2:3]
    nx = detail_atlas[..., 0] * 2.0 - 1.0
    ny = detail_atlas[..., 1] * 2.0 - 1.0
    nz = np.sqrt(np.clip(1.0 - nx * nx - ny * ny, 0.0, 1.0))
    lit = np.clip(0.30 + 0.70 * np.maximum(0.0, nx * 0.72 + ny * 0.38 + nz * 0.58), 0.14, 1.0)[..., None]
    col_leaf = (1.0 - turn) * np.array([0.24, 0.28, 0.11]) + turn * np.array([0.52, 0.42, 0.14])
    col_wood = np.array([0.28, 0.24, 0.20])
    rgb = np.power(np.clip(luma * ((1.0 - wood) * col_leaf + wood * col_wood) * lit * 3.6, 0.0, 1.0), 1.0 / 2.2)
    comp = rgb * color_atlas[..., 3:4] + bg * (1.0 - color_atlas[..., 3:4])
    comp_rgba = np.concatenate([comp, np.ones((*comp.shape[:2], 1), dtype=np.float32)], axis=-1)
    save_rgba_image(to_u8(downsample_half(comp_rgba)), os.path.join(out_dir, "preview_broadleaf_atlas.png"), "PNG")

    total = 0
    for fn in ("leaf_color.webp", "leaf_detail.webp", "leaf_winter.webp"):
        sz = os.path.getsize(os.path.join(out_dir, fn))
        total += sz
        print(f"  {fn}: {sz / 1024:.1f} KB")
    print(f"Combined broadleaf sheets: {total / 1024:.1f} KB ({total / 1e6:.3f} MB) in {time.time() - t0:.1f}s", flush=True)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out_dir = argv[0] if len(argv) > 0 else "core/target/leaf2/sheets"
    tile_px = int(argv[1]) if len(argv) > 1 else 512
    bake_impostors(out_dir, tile_px)
