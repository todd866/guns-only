#!/usr/bin/env python3
"""Build finished 3D White Spruce and Black Spruce trees in Blender using the baked bough sheets,
then bake 8 azimuth views of each into rows 2-3 of the tree atlas (tree_color/detail/snow.webp).

Run headless after bake_boughs.py:
    nice blender -b -t 8 --python tools/workshop/trees/bake_impostors.py -- OUT_DIR [TILE_PX]

Layout of the combined 2048x2048 atlas (4x4 grid of 512x512 tiles):
  Row 0-1 (top half):   6 bough tiles (512x512 each)
  Row 2 (y=1024..1536): 8 azimuth views (256x512 each) of White Spruce (0,45,...,315 deg)
  Row 3 (y=1536..2048): 8 azimuth views (256x512 each) of Black Spruce (0,45,...,315 deg)
"""
import math
import os
import random
import sys
import time

import bpy
import numpy as np


TILE_UV = [
    (0, 0),  # 0: long_lower
    (1, 0),  # 1: mid_bough
    (2, 0),  # 2: short_top
    (3, 0),  # 3: dead_lower
    (0, 1),  # 4: tip_leader
    (1, 1),  # 5: end_on
]


def tile_uv_map(tile_id, u, v):
    col, row_top = TILE_UV[tile_id]
    au = (col + u) * 0.25
    av = 1.0 - (row_top + (1.0 - v)) * 0.25
    return (au, av)


def build_spruce_mesh(name, black_spruce, seed):
    """Build a 3D Alaskan spruce matching conifer.rs:
    - White spruce: full conical spire, drooping snow-laden lower boughs, dense overlapping upper crown,
      rounded outward crown normals, dark inner core, barked lower stem.
    - Black spruce: slender crooked stem, steeply drooping shaggy skirts, bare gaps, iconic bushy club top!
    """
    rng = random.Random(seed)
    verts = []
    faces = []
    uvs = []
    # VData: R = snow load (0..1), G = openness/AO, B = unused, A = is_bark/core (1=bark, 0.8=core, 0=bough)
    vdata = []
    vnorms = []

    tall = 16.0 if black_spruce else 22.0
    wide = 2.35 if black_spruce else 4.35
    foot = tall * (0.10 if black_spruce else 0.05)

    lean_x = (0.48 if black_spruce else 0.16) * rng.uniform(-1.0, 1.0)
    lean_y = (0.48 if black_spruce else 0.16) * rng.uniform(-1.0, 1.0)
    crook_phase = rng.uniform(0.0, math.tau)
    crook_amp = 0.26 if black_spruce else 0.06

    def trunk_at(h_frac):
        z = h_frac * tall
        x = lean_x * h_frac + crook_amp * math.sin(h_frac * 5.2 + crook_phase) * h_frac
        y = lean_y * h_frac + crook_amp * math.cos(h_frac * 4.1 + crook_phase) * h_frac
        return np.array([x, y, z], dtype=np.float64)

    # 1. Barked tapered trunk (slender dark stem on black spruce so it tucks cleanly inside the shaggy skirt)
    t_rings, t_sides = 9, 7
    r_base = 0.135 if black_spruce else 0.32
    base_v = len(verts)
    for ri in range(t_rings):
        hf = ri / (t_rings - 1)
        center = trunk_at(hf * 0.96)
        rad = r_base * ((1.0 - 0.88 * hf) ** 1.15)
        for si in range(t_sides):
            ang = math.tau * si / t_sides
            ca, sa = math.cos(ang), math.sin(ang)
            p = center + np.array([ca * rad, sa * rad, 0.0])
            verts.append(tuple(p))
            vnorms.append((ca, sa, 0.15))
            vdata.append((0.0, 0.35 + 0.35 * hf, 0.0, 1.0))
    for ri in range(t_rings - 1):
        r0 = base_v + ri * t_sides
        r1 = base_v + (ri + 1) * t_sides
        for si in range(t_sides):
            sn = (si + 1) % t_sides
            faces.append((r0 + si, r0 + sn, r1 + sn, r1 + si))
            uvs.extend([(0.0, 0.0)] * 4)

    # 2. Dark shaded inner crown core (stops well below top so spire tapers cleanly without a pole!)
    c_sides = 7
    c_base = len(verts)
    c_top_h = tall * (0.82 if black_spruce else 0.76)
    c_r = wide * (0.24 if black_spruce else 0.27)
    p_foot = trunk_at(foot / tall)
    for si in range(c_sides):
        ang = math.tau * si / c_sides
        ca, sa = math.cos(ang), math.sin(ang)
        verts.append((p_foot[0] + ca * c_r, p_foot[1] + sa * c_r, foot + 0.4))
        vnorms.append((ca, sa, 0.25))
        vdata.append((0.0, 0.18, 0.0, 0.8))
    p_top = trunk_at(c_top_h / tall)
    verts.append((p_top[0], p_top[1], c_top_h))
    vnorms.append((0.0, 0.0, 1.0))
    vdata.append((0.0, 0.30, 0.0, 0.8))
    for si in range(c_sides):
        sn = (si + 1) % c_sides
        faces.append((c_base + si, c_base + sn, c_base + c_sides))
        uvs.extend([(0.0, 0.0)] * 3)

    def spread(t):
        if black_spruce:
            # Shaggy narrow drooping lower skirt with prominent tufted club-top at t in [0.76..0.95]
            body = wide * (0.94 - 0.56 * t) * (0.78 + 0.22 * math.sin(t * math.pi * 1.4))
            club = wide * 0.80 * math.exp(-((t - 0.84) / 0.125) ** 2)
            return max(body, club) * (1.0 - 0.62 * max(0.0, (t - 0.90) / 0.10))
        # White spruce: full conical crown tapering smoothly all the way to a crisp feathery spire (zero neck!)
        return wide * ((1.0 - t) ** 0.56) * min(1.0, 0.86 + 1.4 * t)

    wind_dir = rng.uniform(0.0, math.tau)
    wind_vec = np.array([math.cos(wind_dir), math.sin(wind_dir)])

    def add_bough_card(root, fwd, right, up, length, half_w, droop_end, tile_id, snow_load, t_height, roll_rad=0.0):
        cr, sr = math.cos(roll_rad), math.sin(roll_rad)
        r_vec = right * cr + up * sr
        u_vec = -right * sr + up * cr

        stations = [(0.0, 0.42, 0.0), (0.48, 1.0, -0.32 * droop_end), (1.0, 0.48, -droop_end)]
        across = [-1.0, 0.0, 1.0]
        b0 = len(verts)
        for along, w_mul, z_off in stations:
            tip_lift = 0.16 * length * (along ** 2.4) if (not black_spruce and t_height < 0.75 and along > 0.55) else 0.0
            rib = root + fwd * (length * along) + np.array([0.0, 0.0, z_off + tip_lift])
            for side in across:
                # Arch down at edges so card catches light as a rounded cushion from the side!
                sag = -0.26 * half_w * w_mul * (side * side)
                p = rib + r_vec * (side * half_w * w_mul) + u_vec * sag
                verts.append(tuple(p))
                # Rounded whole-crown normal: outward from trunk + upward
                radial = p[:2] - trunk_at(min(1.0, max(0.0, p[2] / tall)))[:2]
                rn = np.linalg.norm(radial)
                rx, ry = (radial[0] / rn, radial[1] / rn) if rn > 1e-4 else (fwd[0], fwd[1])
                nz = 0.48 + 0.30 * along + 0.14 * t_height
                n = np.array([rx * 0.80, ry * 0.80, nz])
                n /= np.linalg.norm(n)
                vnorms.append(tuple(n))
                openness = (0.38 + 0.60 * along) * (0.68 + 0.32 * t_height)
                vdata.append((snow_load, openness, 1.0, 0.0))

        for k in range(2):
            for j in range(2):
                a = b0 + k * 3 + j
                u0, u1 = (across[j] * 0.5 + 0.5), (across[j + 1] * 0.5 + 0.5)
                v0, v1 = stations[k][0], stations[k + 1][0]
                faces.append((a, a + 1, a + 4, a + 3))
                uvs.extend([
                    tile_uv_map(tile_id, u0, v0),
                    tile_uv_map(tile_id, u1, v0),
                    tile_uv_map(tile_id, u1, v1),
                    tile_uv_map(tile_id, u0, v1),
                ])

    # 3. Whorls of 5-7 boughs (denser in upper crown so there are ZERO sky-striped shelves!)
    n_whorls = 26 if black_spruce else 32
    for wi in range(n_whorls):
        # Pack slightly denser toward upper half where boughs are shorter
        u_w = (wi + rng.uniform(0.15, 0.85)) / n_whorls
        t = 1.0 - (1.0 - u_w) ** 1.15
        if t > 0.965:
            continue
        # Black spruce has occasional sparse notch below the club top (never severed)
        if black_spruce and 0.56 < t < 0.70 and rng.random() < 0.10:
            continue
        z_whorl = foot + (tall * 0.97 - foot) * t
        origin = trunk_at(z_whorl / tall)
        n_boughs = rng.randint(5, 6) if black_spruce else rng.randint(5, 7)
        if black_spruce and t > 0.74:
            n_boughs = rng.randint(6, 8)  # lush bushy club top!
        az_base = wi * 0.96 + rng.uniform(0.0, 0.5)

        for bi in range(n_boughs):
            ang = az_base + math.tau * bi / n_boughs + rng.uniform(-0.22, 0.22)
            ca, sa = math.cos(ang), math.sin(ang)
            wind_dot = ca * wind_vec[0] + sa * wind_vec[1]
            if wind_dot > 0.58 and rng.random() < 0.14:
                continue

            tip_f = max(0.0, min(1.0, (t - 0.82) / 0.18))
            length = spread(t) * rng.uniform(0.80, 1.20) * (1.0 - 0.14 * max(0.0, wind_dot))
            length = max(length, tall * (0.060 if black_spruce else 0.048) * (1.0 - 0.45 * tip_f))

            # Lower/mid boughs droop under snow so their snow-draped upper faces tilt toward the eye!
            # Upper boughs rise gently toward the spire!
            if black_spruce:
                pitch = (-0.68 + 0.55 * t) if t < 0.74 else (-0.15 + 0.75 * ((t - 0.74) / 0.26))
            else:
                pitch = -0.46 + 0.95 * (t ** 1.75) + 0.35 * tip_f * tip_f
            pitch += rng.uniform(-0.14, 0.14)
            cp, sp = math.cos(pitch), math.sin(pitch)
            fwd = np.array([ca * cp, sa * cp, sp])
            right = np.array([-sa, ca, 0.0])
            up = np.cross(right, fwd)
            up /= max(np.linalg.norm(up), 1e-8)

            if t < 0.14 and rng.random() < (0.45 if black_spruce else 0.26):
                tile = 3  # dead_lower
            elif t < 0.38:
                tile = 0  # long_lower
            elif t < 0.74:
                tile = 1  # mid_bough
            elif t < 0.90:
                tile = 2  # short_top
            else:
                tile = 4  # tip_leader

            shelter = 0.5 + 0.5 * (-wind_dot)
            slipped = rng.random() < 0.18
            snow_load = 0.12 if tile == 3 else (
                (0.22 if slipped else (0.72 + 0.28 * (1.0 - t * 0.40) * shelter)) * rng.uniform(0.82, 1.12)
            )
            snow_load = max(0.0, min(1.0, snow_load))

            # Generous bough width + real droop so neighboring whorls overlap organically!
            half_w = length * (0.58 if tile in (0, 1) else 0.54) * rng.uniform(0.88, 1.16)
            droop_end = length * (0.36 * (1.0 - 0.65 * t) + 0.10)

            # Card 1: Sweeping snow-draped upper bough tilted slightly (±18 deg)
            roll1 = rng.uniform(-0.30, 0.30)
            add_bough_card(origin, fwd, right, up, length, half_w, droop_end, tile, snow_load, t, roll_rad=roll1)

            # Card 2: Steep crossing volume curtain (±60 deg) all the way up the crown so upper whorls never vanish edge-on!
            # Keep snow minimal on the vertical curtain so snow sits cleanly on top of arched boughs.
            if tile != 3 and t < 0.96:
                roll2 = (1.05 if (bi + wi) % 2 == 0 else -1.05) + rng.uniform(-0.15, 0.15)
                add_bough_card(
                    origin + np.array([0.0, 0.0, -0.07 * length]),
                    fwd, right, up, length * 0.94, half_w * 0.86, droop_end * 1.08,
                    tile, snow_load * 0.12, t, roll_rad=roll2,
                )

            # Outer end-on tufted rosette on prominent boughs so no bough looks flat head-on!
            if tile != 3 and (t < 0.62 and bi % 2 == 0 or (black_spruce and t > 0.76)):
                tip_pos = origin + fwd * (length * 0.72) + np.array([0.0, 0.0, -droop_end * 0.55])
                e_u = np.array([0.0, 0.0, 1.0])
                add_bough_card(
                    tip_pos - e_u * (half_w * 0.45), e_u, right, -fwd,
                    half_w * 0.98, half_w * 0.56, 0.0, 5, snow_load * 0.82, t, roll_rad=0.0,
                )

    # 4. Delicate seamlessly seated spire tip (small enough to look natural even when forest trees sink 42%)
    apex = trunk_at(0.88 if black_spruce else 0.90)
    for k in range(3):
        ang = k * math.tau / 3.0 + 0.25
        right = np.array([math.cos(ang), math.sin(ang), 0.0])
        fwd = np.array([0.0, 0.0, 1.0])
        up = np.cross(right, fwd)
        h_tip = tall * (0.115 if black_spruce else 0.088)
        w_tip = h_tip * (0.34 if black_spruce else 0.25)
        add_bough_card(apex, fwd, right, up, h_tip, w_tip, 0.0, 4, 0.24, 1.0, roll_rad=0.0)

    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))

    uv_layer = mesh.uv_layers.new(name="UVMap")
    for idx, uv in enumerate(uvs):
        uv_layer.data[idx].uv = uv

    col_attr = mesh.color_attributes.new(name="VData", type="FLOAT_COLOR", domain="POINT")
    col_attr.data.foreach_set("color", np.asarray(vdata, dtype=np.float32).ravel())

    norm_attr = mesh.color_attributes.new(name="CrownNorm", type="FLOAT_COLOR", domain="POINT")
    nc = [(n[0] * 0.5 + 0.5, n[1] * 0.5 + 0.5, n[2] * 0.5 + 0.5, 1.0) for n in vnorms]
    norm_attr.data.foreach_set("color", np.asarray(nc, dtype=np.float32).ravel())

    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    return obj, tall, wide


def make_impostor_material(name, mode, img_col, img_det, img_sn):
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

    tex_d = N("ShaderNodeTexImage")
    tex_d.image = img_det
    L(uv.outputs["UV"], tex_d.inputs["Vector"])

    tex_s = N("ShaderNodeTexImage")
    tex_s.image = img_sn
    L(uv.outputs["UV"], tex_s.inputs["Vector"])

    transp = N("ShaderNodeBsdfTransparent")
    mix_s = N("ShaderNodeMixShader")
    L(transp.outputs["BSDF"], mix_s.inputs[1])
    L(mix_s.outputs["Shader"], out.inputs["Surface"])

    cov = N("ShaderNodeMath")
    cov.operation = "MAXIMUM"
    L(tex_c.outputs["Alpha"], cov.inputs[0])
    L(is_solid.outputs["Value"], cov.inputs[1])

    if mode == "albedo":
        sq = N("ShaderNodeVectorMath")
        sq.operation = "MULTIPLY"
        L(tex_c.outputs["Color"], sq.inputs[0])
        L(tex_c.outputs["Color"], sq.inputs[1])
        is_bark = N("ShaderNodeMath")
        is_bark.operation = "GREATER_THAN"
        is_bark.inputs[1].default_value = 0.9
        L(vdata.outputs["Alpha"], is_bark.inputs[0])
        mix_solid = N("ShaderNodeMix")
        mix_solid.data_type = "RGBA"
        mix_solid.inputs["A"].default_value = (0.032, 0.056, 0.028, 1.0)
        mix_solid.inputs["B"].default_value = (0.068, 0.052, 0.038, 1.0)
        L(is_bark.outputs["Value"], mix_solid.inputs["Factor"])

        mix_c = N("ShaderNodeMix")
        mix_c.data_type = "RGBA"
        L(is_solid.outputs["Value"], mix_c.inputs["Factor"])
        L(sq.outputs["Vector"], mix_c.inputs["A"])
        L(mix_solid.outputs["Result"], mix_c.inputs["B"])

        em = N("ShaderNodeEmission")
        L(mix_c.outputs["Result"], em.inputs["Color"])
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(cov.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "normal_trans":
        cn = N("ShaderNodeAttribute")
        cn.attribute_name = "CrownNorm"
        em = N("ShaderNodeEmission")
        L(cn.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], mix_s.inputs[2])
        L(cov.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "ao_trans":
        ao = N("ShaderNodeAmbientOcclusion")
        ao.samples = 16
        ao.inputs["Distance"].default_value = 2.6
        ao.inputs["Color"].default_value = (1.0, 1.0, 1.0, 1.0)

        sep_d = N("ShaderNodeSeparateColor")
        L(tex_d.outputs["Color"], sep_d.inputs["Color"])
        # Lift bough AO floor so distant impostors do not double-darken against near 3D trees.
        soft_b = N("ShaderNodeMapRange")
        soft_b.inputs["From Min"].default_value = 0.0
        soft_b.inputs["From Max"].default_value = 1.0
        soft_b.inputs["To Min"].default_value = 0.62
        soft_b.inputs["To Max"].default_value = 1.0
        L(sep_d.outputs["Blue"], soft_b.inputs["Value"])
        bough_ao = N("ShaderNodeMath")
        bough_ao.operation = "MAXIMUM"
        L(soft_b.outputs["Result"], bough_ao.inputs[0])
        L(is_solid.outputs["Value"], bough_ao.inputs[1])

        tot_ao = N("ShaderNodeMath")
        tot_ao.operation = "MULTIPLY"
        L(ao.outputs["AO"], tot_ao.inputs[0])
        L(bough_ao.outputs["Value"], tot_ao.inputs[1])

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
        L(cov.outputs["Value"], mix_s.inputs["Fac"])

    elif mode == "snow":
        # Snow sits on the upper side of boughs (world normal Z > -0.15 so drooping bough tops & snow rims read clearly!)
        geom = N("ShaderNodeNewGeometry")
        sep_gn = N("ShaderNodeSeparateXYZ")
        L(geom.outputs["True Normal"], sep_gn.inputs["Vector"])
        # Allow both front-facing tops and steep side cushions, reject true undersides (nz < -0.25)
        up_ok = N("ShaderNodeMapRange")
        up_ok.inputs["From Min"].default_value = -0.30
        up_ok.inputs["From Max"].default_value = 0.15
        up_ok.clamp = True
        L(sep_gn.outputs["Z"], up_ok.inputs["Value"])

        inv_s = N("ShaderNodeMath")
        inv_s.operation = "SUBTRACT"
        inv_s.inputs[0].default_value = 1.0
        L(is_solid.outputs["Value"], inv_s.inputs[1])

        sep_s = N("ShaderNodeSeparateColor")
        L(tex_s.outputs["Color"], sep_s.inputs["Color"])

        # Boost snow cushion contrast so snow clumps read vividly on far spruces as in real winter woods
        m1 = N("ShaderNodeMath")
        m1.operation = "MULTIPLY"
        L(tex_s.outputs["Alpha"], m1.inputs[0])
        L(sep_vd.outputs["Red"], m1.inputs[1])
        m2 = N("ShaderNodeMath")
        m2.operation = "MULTIPLY"
        L(m1.outputs["Value"], m2.inputs[0])
        L(up_ok.outputs["Result"], m2.inputs[1])
        sn_ret = N("ShaderNodeMath")
        sn_ret.operation = "MULTIPLY"
        L(m2.outputs["Value"], sn_ret.inputs[0])
        L(inv_s.outputs["Value"], sn_ret.inputs[1])

        c1 = N("ShaderNodeMath")
        c1.operation = "MULTIPLY"
        L(sep_s.outputs["Red"], c1.inputs[0])
        L(sep_vd.outputs["Red"], c1.inputs[1])
        c2 = N("ShaderNodeMath")
        c2.operation = "MULTIPLY"
        L(c1.outputs["Value"], c2.inputs[0])
        L(up_ok.outputs["Result"], c2.inputs[1])
        sn_cov = N("ShaderNodeMath")
        sn_cov.operation = "MULTIPLY"
        L(c2.outputs["Value"], sn_cov.inputs[0])
        L(inv_s.outputs["Value"], sn_cov.inputs[1])

        comb = N("ShaderNodeCombineColor")
        L(sn_cov.outputs["Value"], comb.inputs["Red"])
        L(sn_ret.outputs["Value"], comb.inputs["Green"])
        comb.inputs["Blue"].default_value = 0.0
        em = N("ShaderNodeEmission")
        L(comb.outputs["Color"], em.inputs["Color"])
        L(em.outputs["Emission"], mix_s.inputs[2])
        tot_cov = N("ShaderNodeMath")
        tot_cov.operation = "MAXIMUM"
        L(cov.outputs["Value"], tot_cov.inputs[0])
        L(sn_cov.outputs["Value"], tot_cov.inputs[1])
        L(tot_cov.outputs["Value"], mix_s.inputs["Fac"])

    return mat


def dilate_rgb(rgb, alpha, passes=12, threshold=0.05):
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
    color_atlas = np.load(os.path.join(out_dir, "boughs_color.npy"))
    detail_atlas = np.load(os.path.join(out_dir, "boughs_detail.npy"))
    snow_atlas = np.load(os.path.join(out_dir, "boughs_snow.npy"))

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.max_bounces = 2
    scene.cycles.diffuse_bounces = 1
    scene.cycles.glossy_bounces = 0
    scene.cycles.transparent_max_bounces = 16
    view_w = tile_px // 2
    view_h = tile_px
    scene.render.resolution_x = view_w
    scene.render.resolution_y = view_h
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

    img_col = bpy.data.images.load(os.path.join(out_dir, "tree_color.webp"))
    img_col.colorspace_settings.name = "Non-Color"
    img_col.alpha_mode = "CHANNEL_PACKED"
    img_det = bpy.data.images.load(os.path.join(out_dir, "tree_detail.webp"))
    img_det.colorspace_settings.name = "Non-Color"
    img_det.alpha_mode = "CHANNEL_PACKED"
    img_sn = bpy.data.images.load(os.path.join(out_dir, "tree_snow.webp"))
    img_sn.colorspace_settings.name = "Non-Color"
    img_sn.alpha_mode = "CHANNEL_PACKED"

    mat_alb = make_impostor_material("Imp_Alb", "albedo", img_col, img_det, img_sn)
    mat_nrm = make_impostor_material("Imp_Nrm", "normal_trans", img_col, img_det, img_sn)
    mat_ao = make_impostor_material("Imp_AO", "ao_trans", img_col, img_det, img_sn)
    mat_sn = make_impostor_material("Imp_Sn", "snow", img_col, img_det, img_sn)

    cam_data = bpy.data.cameras.new("ImpCam")
    cam_data.type = "ORTHO"
    cam_data.clip_start = 0.1
    cam_data.clip_end = 200.0
    cam_obj = bpy.data.objects.new("ImpCam", cam_data)
    bpy.context.collection.objects.link(cam_obj)
    scene.camera = cam_obj

    tmp_exr = os.path.join(out_dir, "_tmp_imp.exr")

    # Gentle 9-deg downward camera pitch so snow cushions sitting atop drooping boughs show naturally!
    cam_pitch = math.radians(9.0)

    for row_i, (label, is_black, seed) in ((2, ("white_spruce", False, 709)), (3, ("black_spruce", True, 811))):
        ts = time.time()
        tree_obj, tall, wide = build_spruce_mesh(label, is_black, seed)
        # Generous 14% vertical headroom keeps ~20 px pure alpha=0 sky padding at top and bottom of every cell!
        ortho_h = max(tall * 1.14, wide * 4.5)
        cam_data.sensor_fit = "VERTICAL"
        cam_data.ortho_scale = ortho_h
        dist = 42.0
        target_z = tall * 0.50

        print(f"Built {label}: {len(tree_obj.data.polygons)} faces, tall={tall:.1f}m, ortho_h={ortho_h:.1f}m", flush=True)

        for view_k in range(8):
            az = math.tau * view_k / 8.0
            horiz = dist * math.cos(cam_pitch)
            cam_x = math.sin(az) * horiz
            cam_y = math.cos(az) * horiz
            cam_z = target_z + dist * math.sin(cam_pitch)
            cam_obj.location = (cam_x, cam_y, cam_z)
            cam_obj.rotation_euler = (math.pi * 0.5 - cam_pitch, 0.0, math.pi - az)

            cam_right = np.array([-math.cos(az), math.sin(az), 0.0], dtype=np.float32)

            # Pass 1: Albedo + Coverage
            tree_obj.data.materials.clear()
            tree_obj.data.materials.append(mat_alb)
            alb_raw = render_to_array(scene, 12, tmp_exr)
            cov = np.clip(alb_raw[..., 3], 0.0, 1.0)
            safe_a = np.where(cov > 0.01, cov, 1.0)[..., None]
            alb_rgb = np.where(cov[..., None] > 0.01, np.clip(alb_raw[..., :3] / safe_a, 0.0, 1.0), 0.0)
            alb_rgb = dilate_rgb(alb_rgb, cov, passes=12, threshold=0.04)

            # Pass 2: World crown normal -> card local (right, up)
            tree_obj.data.materials[0] = mat_nrm
            nrm_raw = render_to_array(scene, 6, tmp_exr)
            na = np.clip(nrm_raw[..., 3], 0.0, 1.0)
            safe_n = np.where(na > 0.01, na, 1.0)[..., None]
            wn = np.where(na[..., None] > 0.01, nrm_raw[..., :3] / safe_n, 0.5) * 2.0 - 1.0
            nx = np.clip(wn[..., 0] * cam_right[0] + wn[..., 1] * cam_right[1], -1.0, 1.0) * 0.5 + 0.5
            ny = np.clip(wn[..., 2], -1.0, 1.0) * 0.5 + 0.5
            nxy = dilate_rgb(np.stack([nx, ny], axis=-1), na, passes=12, threshold=0.04)

            # Pass 3: Crown AO + Translucency
            tree_obj.data.materials[0] = mat_ao
            ao_raw = render_to_array(scene, 10, tmp_exr)
            aa = np.clip(ao_raw[..., 3], 0.0, 1.0)
            safe_ao = np.where(aa > 0.01, aa, 1.0)[..., None]
            aot = np.where(aa[..., None] > 0.01, np.clip(ao_raw[..., :2] / safe_ao, 0.0, 1.0), 0.5)
            aot = dilate_rgb(aot, aa, passes=12, threshold=0.04)

            # Pass 4: Snow mask + retention on crown
            tree_obj.data.materials[0] = mat_sn
            sn_raw = render_to_array(scene, 8, tmp_exr)
            sa = np.clip(sn_raw[..., 3], 0.0, 1.0)
            safe_s = np.where(sa > 0.01, sa, 1.0)[..., None]
            sval = np.where(sa[..., None] > 0.01, np.clip(sn_raw[..., :2] / safe_s, 0.0, 1.0), 0.0)
            sn_cov = np.clip(sval[..., 0] * sa * 1.35, 0.0, 1.0)
            sn_ret = np.clip(sval[..., 1] * sa * 1.35, 0.0, 1.0)

            y0, y1 = row_i * tile_px, (row_i + 1) * tile_px
            x0, x1 = view_k * view_w, (view_k + 1) * view_w

            # Enforce crisp 8 px empty alpha=0 border around every impostor cell so adjacent rows/columns never bleed!
            cov_cell = np.maximum(cov, sn_cov * 0.85)
            cov_cell = np.where(cov_cell < 0.04, 0.0, cov_cell)
            sn_cov = np.where(sn_cov < 0.04, 0.0, sn_cov)
            sn_ret = np.where(sn_cov < 0.04, 0.0, sn_ret)
            pad = max(8, view_w // 32)
            for arr_m in (cov_cell, sn_cov, sn_ret):
                arr_m[:pad, :] = 0.0
                arr_m[-pad:, :] = 0.0
                arr_m[:, :pad] = 0.0
                arr_m[:, -pad:] = 0.0

            color_atlas[y0:y1, x0:x1, :3] = np.sqrt(np.clip(alb_rgb, 0.0, 1.0))
            color_atlas[y0:y1, x0:x1, 3] = cov_cell

            detail_atlas[y0:y1, x0:x1, 0] = nxy[..., 0]
            detail_atlas[y0:y1, x0:x1, 1] = nxy[..., 1]
            detail_atlas[y0:y1, x0:x1, 2] = np.clip(aot[..., 0] * 1.15, 0.12, 1.0)
            detail_atlas[y0:y1, x0:x1, 3] = aot[..., 1]

            snow_atlas[y0:y1, x0:x1, 0] = sn_cov
            snow_atlas[y0:y1, x0:x1, 1] = nxy[..., 0]
            snow_atlas[y0:y1, x0:x1, 2] = np.clip(nxy[..., 1] * 0.55 + 0.45, 0.0, 1.0)
            snow_atlas[y0:y1, x0:x1, 3] = sn_ret

        bpy.data.objects.remove(tree_obj, do_unlink=True)
        for m in list(bpy.data.meshes):
            if m.users == 0:
                bpy.data.meshes.remove(m)
        print(f"Baked 8 views of {label} in {time.time() - ts:.1f}s", flush=True)

    if os.path.exists(tmp_exr):
        os.remove(tmp_exr)

    to_u8 = lambda a: np.clip(np.round(a * 255.0), 0, 255).astype(np.uint8)
    detail_half = downsample_half(detail_atlas)
    snow_half = downsample_half(snow_atlas)

    save_rgba_image(to_u8(color_atlas), os.path.join(out_dir, "tree_color.webp"), "WEBP", quality=84)
    save_rgba_image(to_u8(detail_half), os.path.join(out_dir, "tree_detail.webp"), "WEBP", quality=84)
    save_rgba_image(to_u8(snow_half), os.path.join(out_dir, "tree_snow.webp"), "WEBP", quality=82)

    h_b = tile_px * 2
    bg = np.array([0.52, 0.66, 0.84], dtype=np.float32)
    c_bot, d_bot, s_bot = color_atlas[h_b:], detail_atlas[h_b:], snow_atlas[h_b:]
    nx = d_bot[..., 0] * 2.0 - 1.0
    ny = d_bot[..., 1] * 2.0 - 1.0
    nz = np.sqrt(np.clip(1.0 - nx * nx - ny * ny, 0.0, 1.0))
    lit = np.clip(0.32 + 0.68 * np.maximum(0.0, nx * 0.78 + ny * 0.35 + nz * 0.52), 0.16, 1.0)
    bare = (c_bot[..., :3] ** 2) * (0.35 + 0.65 * d_bot[..., 2:3]) * lit[..., None] * 6.0
    bare_srgb = np.power(np.clip(bare, 0.0, 1.0), 1.0 / 2.2)
    sn_col = np.stack([lit * 0.92, lit * 0.95, lit * 1.00], axis=-1)
    wint = bare_srgb * (1.0 - s_bot[..., 0:1]) + sn_col * s_bot[..., 0:1]
    comp = wint * c_bot[..., 3:4] + bg * (1.0 - c_bot[..., 3:4])
    comp_rgba = np.concatenate([comp, np.ones((*comp.shape[:2], 1), dtype=np.float32)], axis=-1)
    save_rgba_image(to_u8(downsample_half(comp_rgba)), os.path.join(out_dir, "preview_impostors.png"), "PNG")

    total = 0
    for fn in ("tree_color.webp", "tree_detail.webp", "tree_snow.webp"):
        sz = os.path.getsize(os.path.join(out_dir, fn))
        total += sz
        print(f"  {fn}: {sz / 1024:.1f} KB")
    print(f"Combined sheets: {total / 1024:.1f} KB ({total / 1e6:.3f} MB) in {time.time() - t0:.1f}s", flush=True)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    out_dir = argv[0] if len(argv) > 0 else "core/target/trees/sheets"
    tile_px = int(argv[1]) if len(argv) > 1 else 512
    bake_impostors(out_dir, tile_px)
