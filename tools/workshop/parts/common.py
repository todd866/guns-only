"""Shared geometry and material-recipe helpers for the workshop parts shelf.

Local part frame (Blender axes, metres):
  +X  left (as seen by the driver / pilot)
  -Y  forward (into the panel / away from the eye)
  +Y  back (toward the eye; mounting plane is at Y = 0, fronts face +Y)
  +Z  up

All parts accept `lod="full"` or `lod="light"` and return a list of Blender mesh
objects whose material slots carry workshop recipe names (e.g. `paint_satin:#5b6166,0.3`).
"""

from __future__ import annotations

import math
from typing import Iterable, Sequence

import bpy
import bmesh
from mathutils import Matrix, Vector

MM = 0.001

# Default (RGB linear-ish sRGB, roughness, metallic, bump_scale, bump_strength, mode)
# Colors are specified in sRGB hex and converted to linear for Blender Principled BSDF.
RECIPES: dict[str, tuple[str, float, float, float, float, str]] = {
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
    "glass_dial":     ("#d8e4e6", 0.04, 0.00,    0.0, 0.000, "glass"),
    "glass_screen":   ("#d4e0e2", 0.06, 0.00,    0.0, 0.000, "glass"),
    "wood":           ("#7a5230", 0.36, 0.00,  160.0, 0.060, "wood"),
    "lamp":           ("#d89020", 0.22, 0.00,    0.0, 0.000, "lamp"),
    "lettering":      ("#e8e4d8", 0.42, 0.00,    0.0, 0.000, "satin"),
    "decal":          ("#d8d4c8", 0.38, 0.00,  220.0, 0.015, "satin"),
    "placard":        ("#25282c", 0.45, 0.06,  320.0, 0.020, "satin"),
    "hazard":         ("#d8a418", 0.44, 0.04,  340.0, 0.030, "hazard"),
    "wire":           ("#30445c", 0.42, 0.00,  400.0, 0.025, "satin"),
    "hose":           ("#26282c", 0.72, 0.00,  750.0, 0.090, "grain"),
    "skin_glove":     ("#8c623d", 0.62, 0.00,  950.0, 0.140, "leather"),
    "screen":         ("#0e1316", 0.14, 0.00,    0.0, 0.000, "screen"),
}


def srgb_to_linear(c: float) -> float:
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def hex_to_linear(h: str) -> tuple[float, float, float]:
    h = h.lstrip("#")
    if len(h) == 3:
        h = "".join(ch * 2 for ch in h)
    r = int(h[0:2], 16) / 255.0
    g = int(h[2:4], 16) / 255.0
    b = int(h[4:6], 16) / 255.0
    return (srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b))


def parse_recipe(name: str) -> tuple[str, tuple[float, float, float], float, float, float, float, float, str]:
    """Parse `base[:#rrggbb[,wear]]` into shading parameters."""
    base, *rest = name.split(":", 1)
    base_key = base.split(".")[0]
    default_hex, rough, metal, bscale, bstr, mode = RECIPES.get(base_key, RECIPES["paint_satin"])
    color_hex = default_hex
    wear = 0.18
    if rest:
        tokens = [t.strip() for t in rest[0].split(",") if t.strip()]
        for tok in tokens:
            if tok.startswith("#") and len(tok) in (4, 7):
                color_hex = tok
            else:
                try:
                    wear = max(0.0, min(1.0, float(tok)))
                except ValueError:
                    pass
    return base_key, hex_to_linear(color_hex), rough, metal, bscale, bstr, wear, mode


def recipe_material(name: str) -> bpy.types.Material:
    """Return a Blender Material with exact workshop recipe name and preview Cycles nodes."""
    mat = bpy.data.materials.get(name)
    if mat is not None:
        return mat
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    tree = mat.node_tree
    nodes = tree.nodes
    links = tree.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    out.location = (600, 0)
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.location = (260, 0)
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    base_key, rgb, rough, metal, bscale, bstr, wear, mode = parse_recipe(name)

    if mode == "glass":
        # Thin architectural/instrument glass: crystal-clear transmission with crisp Fresnel glint.
        nodes.remove(bsdf)
        transp = nodes.new("ShaderNodeBsdfTransparent")
        transp.location = (80, 120)
        transp.inputs["Color"].default_value = (0.94, 0.96, 0.97, 1.0)
        gloss = nodes.new("ShaderNodeBsdfGlossy")
        gloss.location = (80, -80)
        gloss.inputs["Color"].default_value = (0.96, 0.98, 1.0, 1.0)
        gloss.inputs["Roughness"].default_value = max(0.02, rough)
        fresnel = nodes.new("ShaderNodeLayerWeight")
        fresnel.location = (80, 260)
        fresnel.inputs["Blend"].default_value = 0.045
        mix = nodes.new("ShaderNodeMixShader")
        mix.location = (340, 40)
        links.new(fresnel.outputs["Facing"], mix.inputs["Fac"])
        links.new(transp.outputs["BSDF"], mix.inputs[1])
        links.new(gloss.outputs["BSDF"], mix.inputs[2])
        links.new(mix.outputs["Shader"], out.inputs["Surface"])
        return mat

    if mode == "screen":
        bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
        bsdf.inputs["Roughness"].default_value = rough
        if "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = 0.65
            bsdf.inputs["Coat Roughness"].default_value = 0.06
        if "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (0.015, 0.048, 0.038, 1.0)
            bsdf.inputs["Emission Strength"].default_value = 0.35
        return mat

    if mode == "lamp":
        bsdf.inputs["Base Color"].default_value = (*rgb, 1.0)
        bsdf.inputs["Roughness"].default_value = rough
        if "Coat Weight" in bsdf.inputs:
            bsdf.inputs["Coat Weight"].default_value = 0.8
            bsdf.inputs["Coat Roughness"].default_value = 0.08
        if "Emission Color" in bsdf.inputs:
            bsdf.inputs["Emission Color"].default_value = (*rgb, 1.0)
            bsdf.inputs["Emission Strength"].default_value = 0.85
        return mat

    texcoord = nodes.new("ShaderNodeTexCoord")
    texcoord.location = (-780, 0)

    # Macro tonal variation so no hand-sized patch is one flat colour.
    macro = nodes.new("ShaderNodeTexNoise")
    macro.location = (-520, 220)
    macro.inputs["Scale"].default_value = 14.0
    macro.inputs["Detail"].default_value = 4.0
    macro.inputs["Roughness"].default_value = 0.55
    links.new(texcoord.outputs["Object"], macro.inputs["Vector"])

    # Fine surface grain / weave / hazard.
    fine = nodes.new("ShaderNodeTexNoise")
    fine.location = (-520, -40)
    fine.inputs["Scale"].default_value = max(bscale, 120.0)
    fine.inputs["Detail"].default_value = 5.0
    fine.inputs["Roughness"].default_value = 0.62
    links.new(texcoord.outputs["Object"], fine.inputs["Vector"])

    # AO darkening in crevices.
    ao = nodes.new("ShaderNodeAmbientOcclusion")
    ao.location = (-260, 320)
    ao.samples = 8
    ao.inputs["Distance"].default_value = 0.045

    # Mix base colour with subtle tonal drift.
    c_dark = tuple(max(0.0, c * (0.86 - 0.12 * wear)) for c in rgb)
    c_lite = tuple(min(1.0, c * (1.10 + 0.15 * wear) + 0.008 * wear) for c in rgb)

    if mode == "hazard":
        wave = nodes.new("ShaderNodeTexWave")
        wave.location = (-520, 420)
        wave.wave_type = "BANDS"
        wave.bands_direction = "DIAGONAL"
        wave.inputs["Scale"].default_value = 16.0
        wave.inputs["Distortion"].default_value = 0.0
        links.new(texcoord.outputs["Object"], wave.inputs["Vector"])
        ramp = nodes.new("ShaderNodeValToRGB")
        ramp.location = (-280, 420)
        ramp.color_ramp.interpolation = "CONSTANT"
        ramp.color_ramp.elements[0].position = 0.0
        ramp.color_ramp.elements[0].color = (0.018, 0.019, 0.021, 1.0)
        ramp.color_ramp.elements[1].position = 0.5
        ramp.color_ramp.elements[1].color = (*rgb, 1.0)
        links.new(wave.outputs["Fac"], ramp.inputs["Fac"])
        col_out = ramp.outputs["Color"]
    elif mode == "weave":
        wave_x = nodes.new("ShaderNodeTexWave")
        wave_x.location = (-520, 420)
        wave_x.bands_direction = "X"
        wave_x.inputs["Scale"].default_value = 140.0
        links.new(texcoord.outputs["Object"], wave_x.inputs["Vector"])
        mix_w = nodes.new("ShaderNodeMix")
        mix_w.data_type = "RGBA"
        mix_w.location = (-240, 200)
        mix_w.inputs["A"].default_value = (*c_dark, 1.0)
        mix_w.inputs["B"].default_value = (*c_lite, 1.0)
        links.new(wave_x.outputs["Fac"], mix_w.inputs["Factor"])
        col_out = mix_w.outputs["Result"]
    elif mode == "wood":
        wave = nodes.new("ShaderNodeTexWave")
        wave.location = (-520, 420)
        wave.wave_type = "RINGS"
        wave.inputs["Scale"].default_value = 18.0
        wave.inputs["Distortion"].default_value = 4.5
        wave.inputs["Detail"].default_value = 4.0
        links.new(texcoord.outputs["Object"], wave.inputs["Vector"])
        mix_w = nodes.new("ShaderNodeMix")
        mix_w.data_type = "RGBA"
        mix_w.location = (-240, 200)
        mix_w.inputs["A"].default_value = (*c_dark, 1.0)
        mix_w.inputs["B"].default_value = (*c_lite, 1.0)
        links.new(wave.outputs["Fac"], mix_w.inputs["Factor"])
        col_out = mix_w.outputs["Result"]
    else:
        mix_c = nodes.new("ShaderNodeMix")
        mix_c.data_type = "RGBA"
        mix_c.location = (-240, 200)
        mix_c.inputs["A"].default_value = (*c_dark, 1.0)
        mix_c.inputs["B"].default_value = (*c_lite, 1.0)
        links.new(macro.outputs["Fac"], mix_c.inputs["Factor"])
        col_out = mix_c.outputs["Result"]

    # Multiply subtle crease darkening into colour for preview depth.
    ao_mix = nodes.new("ShaderNodeMix")
    ao_mix.data_type = "RGBA"
    ao_mix.blend_type = "MULTIPLY"
    ao_mix.location = (20, 200)
    ao_mix.inputs["Factor"].default_value = 0.42
    links.new(col_out, ao_mix.inputs["A"])
    links.new(ao.outputs["Color"], ao_mix.inputs["B"])
    links.new(ao_mix.outputs["Result"], bsdf.inputs["Base Color"])

    # Roughness variation from macro + wear.
    rmap = nodes.new("ShaderNodeMapRange")
    rmap.location = (-40, 20)
    rmap.inputs["To Min"].default_value = max(0.05, rough - 0.08 - 0.06 * wear)
    rmap.inputs["To Max"].default_value = min(0.98, rough + 0.08 + 0.05 * wear)
    links.new(macro.outputs["Fac"], rmap.inputs["Value"])
    links.new(rmap.outputs["Result"], bsdf.inputs["Roughness"])

    bsdf.inputs["Metallic"].default_value = metal

    if mode == "gloss" and "Coat Weight" in bsdf.inputs:
        bsdf.inputs["Coat Weight"].default_value = 0.55
        bsdf.inputs["Coat Roughness"].default_value = 0.12
    elif mode in ("weave", "leather") and "Sheen Weight" in bsdf.inputs:
        bsdf.inputs["Sheen Weight"].default_value = 0.25 if mode == "weave" else 0.08

    if bstr > 0.0:
        bump = nodes.new("ShaderNodeBump")
        bump.location = (20, -180)
        bump.inputs["Strength"].default_value = bstr
        bump.inputs["Distance"].default_value = 0.0008
        links.new(fine.outputs["Fac"], bump.inputs["Height"])
        links.new(bump.outputs["Normal"], bsdf.inputs["Normal"])

    return mat


def _ortho_basis(axis: Vector) -> tuple[Vector, Vector, Vector]:
    w = axis.normalized()
    ref = Vector((0.0, 0.0, 1.0)) if abs(w.z) < 0.92 else Vector((1.0, 0.0, 0.0))
    u = ref.cross(w).normalized()
    v = w.cross(u).normalized()
    return u, v, w


def ensure_collection(name: str | None = None) -> bpy.types.Collection:
    if not name:
        return bpy.context.scene.collection
    col = bpy.data.collections.get(name)
    if col is None:
        col = bpy.data.collections.new(name)
        bpy.context.scene.collection.children.link(col)
    return col


class PartBuilder:
    """Ergonomic bmesh builder with multi-recipe slots, silhouette bevels, and weighted normals."""

    def __init__(self, lod: str = "full"):
        self.lod = lod
        self.bm = bmesh.new()
        self.uv_layer = self.bm.loops.layers.uv.new("UVMap")
        self.recipes: list[str] = []
        self._slot_map: dict[str, int] = {}

    @property
    def is_light(self) -> bool:
        return self.lod == "light"

    def segs(self, full: int, light: int | None = None) -> int:
        if not self.is_light:
            return full
        return light if light is not None else max(6, full // 2)

    def bsegs(self, full: int = 2) -> int:
        return 1 if self.is_light else full

    def slot(self, recipe: str) -> int:
        idx = self._slot_map.get(recipe)
        if idx is None:
            idx = len(self.recipes)
            self.recipes.append(recipe)
            self._slot_map[recipe] = idx
        return idx

    def _assign(self, faces: Iterable[bmesh.types.BMFace], mat_idx: int, smooth: bool = True) -> None:
        for f in faces:
            if f.is_valid:
                f.material_index = mat_idx
                f.smooth = smooth

    def box(
        self,
        center: Sequence[float],
        size: Sequence[float],
        recipe: str,
        bevel: float = 0.0018,
        segs: int | None = None,
        rot: Matrix | None = None,
    ) -> list[bmesh.types.BMFace]:
        mat_idx = self.slot(recipe)
        sx, sy, sz = size
        scale_m = Matrix.Diagonal((sx, sy, sz, 1.0))
        xform = Matrix.Translation(center) @ (rot if rot is not None else Matrix.Identity(4)) @ scale_m
        ret = bmesh.ops.create_cube(self.bm, size=1.0, matrix=xform)
        verts = ret["verts"]
        faces = list({f for v in verts for f in v.link_faces})
        edges = list({e for f in faces for e in f.edges})
        self._assign(faces, mat_idx, smooth=False)
        b_width = min(bevel, min(abs(sx), abs(sy), abs(sz)) * 0.38)
        b_segs = self.bsegs(2 if segs is None else segs)
        if b_width > 1e-5 and b_segs > 0:
            bev = bmesh.ops.bevel(
                self.bm,
                geom=edges,
                offset=b_width,
                offset_type="OFFSET",
                segments=b_segs,
                profile=0.5,
                affect="EDGES",
                clamp_overlap=True,
            )
            all_f = set(faces) | set(bev.get("faces", ()))
            self._assign(all_f, mat_idx, smooth=True)
            return list(all_f)
        return faces

    def prism_xz(
        self,
        pts_xz: Sequence[tuple[float, float]],
        y0: float,
        y1: float,
        recipe: str,
        bevel: float = 0.0015,
        segs: int | None = None,
    ) -> list[bmesh.types.BMFace]:
        """Extrude a 2D CCW/CW polygon in XZ from y0 to y1 with bevelled edges."""
        mat_idx = self.slot(recipe)
        if y0 > y1:
            y0, y1 = y1, y0
        # Ensure signed area > 0 in (x, z) so front (+Y) face normal points +Y.
        area = sum(
            pts_xz[i][0] * pts_xz[(i + 1) % len(pts_xz)][1]
            - pts_xz[(i + 1) % len(pts_xz)][0] * pts_xz[i][1]
            for i in range(len(pts_xz))
        )
        pts = list(pts_xz) if area < 0 else list(reversed(pts_xz))
        n = len(pts)
        v_back = [self.bm.verts.new((x, y0, z)) for x, z in pts]
        v_front = [self.bm.verts.new((x, y1, z)) for x, z in pts]
        faces = []
        faces.append(self.bm.faces.new(list(reversed(v_back))))
        faces.append(self.bm.faces.new(v_front))
        for i in range(n):
            j = (i + 1) % n
            faces.append(self.bm.faces.new((v_back[i], v_back[j], v_front[j], v_front[i])))
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        self._assign(faces, mat_idx, smooth=False)
        edges = list({e for f in faces for e in f.edges})
        b_segs = self.bsegs(2 if segs is None else segs)
        b_w = min(bevel, (y1 - y0) * 0.38)
        if b_w > 1e-5 and b_segs > 0:
            bev = bmesh.ops.bevel(
                self.bm,
                geom=edges,
                offset=b_w,
                offset_type="OFFSET",
                segments=b_segs,
                profile=0.5,
                affect="EDGES",
                clamp_overlap=True,
            )
            all_f = set(faces) | set(bev.get("faces", ()))
            self._assign(all_f, mat_idx, smooth=True)
            return list(all_f)
        return faces

    def cyl(
        self,
        p0: Sequence[float],
        p1: Sequence[float],
        r0: float,
        r1: float | None = None,
        segs: int = 20,
        recipe: str = "metal_bare",
        bevel: float = 0.001,
        cap0: bool = True,
        cap1: bool = True,
    ) -> list[bmesh.types.BMFace]:
        if r1 is None:
            r1 = r0
        mat_idx = self.slot(recipe)
        v0, v1 = Vector(p0), Vector(p1)
        d = v1 - v0
        length = d.length
        if length < 1e-6:
            return []
        u, v, w = _ortho_basis(d)
        n = self.segs(segs, max(8, segs // 2))
        b = min(bevel, length * 0.25, min(r0, r1) * 0.35) if bevel > 0 else 0.0

        # Build profile stations along axis for clean end chamfers without fragile bevel ops.
        stations: list[tuple[float, float]] = []
        if b > 1e-5 and cap0:
            if self.is_light:
                stations.append((0.0, max(1e-5, r0 - b)))
                stations.append((b, r0))
            else:
                stations.append((0.0, max(1e-5, r0 - b)))
                stations.append((b * 0.35, max(1e-5, r0 - b * 0.3)))
                stations.append((b, r0))
        else:
            stations.append((0.0, r0))
        if b > 1e-5 and cap1:
            if self.is_light:
                stations.append((length - b, r1))
                stations.append((length, max(1e-5, r1 - b)))
            else:
                stations.append((length - b, r1))
                stations.append((length - b * 0.35, max(1e-5, r1 - b * 0.3)))
                stations.append((length, max(1e-5, r1 - b)))
        else:
            stations.append((length, r1))

        rings = []
        for dist, rad in stations:
            c = v0 + w * dist
            ring = []
            for k in range(n):
                ang = math.tau * k / n
                pt = c + (u * math.cos(ang) + v * math.sin(ang)) * rad
                ring.append(self.bm.verts.new(pt))
            rings.append(ring)

        faces = []
        for a, b_ring in zip(rings, rings[1:]):
            for k in range(n):
                kn = (k + 1) % n
                faces.append(self.bm.faces.new((a[k], a[kn], b_ring[kn], b_ring[k])))
        if cap0:
            faces.append(self.bm.faces.new(list(reversed(rings[0]))))
        if cap1:
            faces.append(self.bm.faces.new(rings[-1]))
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        self._assign(faces, mat_idx, smooth=True)
        return faces

    def ring_bezel(
        self,
        center: Sequence[float],
        r_in: float,
        r_out: float,
        y0: float,
        y1: float,
        segs: int = 32,
        recipe: str = "paint_crinkle",
        chamfer: float = 0.002,
    ) -> list[bmesh.types.BMFace]:
        """Revolved hollow bevelled bezel ring facing +Y around center (cx, _, cz)."""
        mat_idx = self.slot(recipe)
        cx, _, cz = center
        n = self.segs(segs, max(14, segs // 2))
        ch = min(chamfer, (r_out - r_in) * 0.38, abs(y1 - y0) * 0.42)
        # Profile in (radius, y) going around the cross-section.
        if self.is_light or ch < 1e-5:
            prof = [
                (r_in, y0),
                (r_out, y0),
                (r_out, y1 - ch),
                (r_out - ch, y1),
                (r_in + ch, y1),
                (r_in, y1 - ch),
            ]
        else:
            prof = [
                (r_in, y0),
                (r_out, y0),
                (r_out, y1 - ch),
                (r_out - ch * 0.35, y1 - ch * 0.25),
                (r_out - ch, y1),
                (r_in + ch, y1),
                (r_in + ch * 0.35, y1 - ch * 0.25),
                (r_in, y1 - ch),
            ]
        rings = []
        for rad, y in prof:
            ring = []
            for k in range(n):
                a = math.tau * k / n
                ring.append(self.bm.verts.new((cx + math.cos(a) * rad, y, cz + math.sin(a) * rad)))
            rings.append(ring)
        faces = []
        m = len(rings)
        for i in range(m):
            a = rings[i]
            b = rings[(i + 1) % m]
            for k in range(n):
                kn = (k + 1) % n
                faces.append(self.bm.faces.new((a[k], a[kn], b[kn], b[k])))
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        self._assign(faces, mat_idx, smooth=True)
        return faces

    def torus(
        self,
        center: Sequence[float],
        major_r: float,
        minor_r: float,
        seg_u: int = 36,
        seg_v: int = 12,
        recipe: str = "rubber_grip",
        axis: str = "Y",
        arc: tuple[float, float] = (0.0, math.tau),
        minor_y_scale: float = 1.0,
    ) -> list[bmesh.types.BMFace]:
        mat_idx = self.slot(recipe)
        nu = self.segs(seg_u, max(16, seg_u // 2))
        nv = self.segs(seg_v, max(6, seg_v // 2))
        c = Vector(center)
        closed = abs((arc[1] - arc[0]) - math.tau) < 1e-4
        steps_u = nu if closed else nu + 1
        rings = []
        for i in range(steps_u):
            t = i / nu if closed else i / nu
            ang = arc[0] + (arc[1] - arc[0]) * t
            ca, sa = math.cos(ang), math.sin(ang)
            ring = []
            for j in range(nv):
                phi = math.tau * j / nv
                cp, sp = math.cos(phi), math.sin(phi)
                rr = major_r + minor_r * cp
                zz = minor_r * sp * minor_y_scale
                if axis == "Y":
                    pt = c + Vector((ca * rr, zz, sa * rr))
                elif axis == "Z":
                    pt = c + Vector((ca * rr, sa * rr, zz))
                else:
                    pt = c + Vector((zz, ca * rr, sa * rr))
                ring.append(self.bm.verts.new(pt))
            rings.append(ring)
        faces = []
        count = nu if closed else nu
        for i in range(count):
            a = rings[i]
            b = rings[(i + 1) % len(rings)]
            for j in range(nv):
                jn = (j + 1) % nv
                faces.append(self.bm.faces.new((a[j], a[jn], b[jn], b[j])))
        if not closed:
            faces.append(self.bm.faces.new(list(reversed(rings[0]))))
            faces.append(self.bm.faces.new(rings[-1]))
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        self._assign(faces, mat_idx, smooth=True)
        return faces

    def tube(
        self,
        points: Sequence[Sequence[float]],
        radii: float | Sequence[float],
        segs: int = 12,
        recipe: str = "metal_bare",
        cap0: bool = True,
        cap1: bool = True,
    ) -> list[bmesh.types.BMFace]:
        """Sweep a circular cross-section along 3D polyline using parallel transport."""
        pts = [Vector(p) for p in points]
        if len(pts) < 2:
            return []
        if isinstance(radii, (int, float)):
            rads = [float(radii)] * len(pts)
        else:
            rads = [float(r) for r in radii]
        mat_idx = self.slot(recipe)
        n = self.segs(segs, max(6, segs // 2))

        tangents = []
        for i in range(len(pts)):
            if i == 0:
                t = pts[1] - pts[0]
            elif i == len(pts) - 1:
                t = pts[-1] - pts[-2]
            else:
                t = (pts[i + 1] - pts[i]).normalized() + (pts[i] - pts[i - 1]).normalized()
            tangents.append(t.normalized() if t.length > 1e-8 else Vector((0, 0, 1)))

        u, v, _ = _ortho_basis(tangents[0])
        rings = []
        for i, (pt, rad, tan) in enumerate(zip(pts, rads, tangents)):
            if i > 0:
                prev_t = tangents[i - 1]
                cross = prev_t.cross(tan)
                if cross.length > 1e-6:
                    ang = math.acos(max(-1.0, min(1.0, prev_t.dot(tan))))
                    rot = Matrix.Rotation(ang, 3, cross.normalized())
                    u = (rot @ u).normalized()
                u = (u - tan * u.dot(tan)).normalized()
                v = tan.cross(u).normalized()
            ring = []
            for k in range(n):
                a = math.tau * k / n
                ring.append(self.bm.verts.new(pt + (u * math.cos(a) + v * math.sin(a)) * rad))
            rings.append(ring)

        faces = []
        for a, b in zip(rings, rings[1:]):
            for k in range(n):
                kn = (k + 1) % n
                faces.append(self.bm.faces.new((a[k], a[kn], b[kn], b[k])))
        if cap0:
            faces.append(self.bm.faces.new(list(reversed(rings[0]))))
        if cap1:
            faces.append(self.bm.faces.new(rings[-1]))
        bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        self._assign(faces, mat_idx, smooth=True)
        return faces

    def loft(
        self,
        rings_pts: Sequence[Sequence[Sequence[float]]],
        recipe: str,
        closed_ring: bool = True,
        cap0: bool = False,
        cap1: bool = False,
        smooth: bool = True,
        face_toward: Sequence[float] | None = None,
    ) -> list[bmesh.types.BMFace]:
        mat_idx = self.slot(recipe)
        rings = [[self.bm.verts.new(p) for p in r] for r in rings_pts]
        faces = []
        for a, b in zip(rings, rings[1:]):
            n = len(a)
            limit = n if closed_ring else n - 1
            for k in range(limit):
                kn = (k + 1) % n
                faces.append(self.bm.faces.new((a[k], a[kn], b[kn], b[k])))
        if cap0 and closed_ring:
            faces.append(self.bm.faces.new(list(reversed(rings[0]))))
        if cap1 and closed_ring:
            faces.append(self.bm.faces.new(rings[-1]))
        if face_toward is not None:
            target = Vector(face_toward)
            for f in faces:
                f.normal_update()
                if f.normal.dot(target - f.calc_center_median()) < 0.0:
                    f.normal_flip()
        else:
            bmesh.ops.recalc_face_normals(self.bm, faces=faces)
        self._assign(faces, mat_idx, smooth=smooth)
        return faces

    def sphere(
        self,
        center: Sequence[float],
        radius: float,
        recipe: str,
        segs_u: int = 16,
        segs_v: int = 10,
        scale: Sequence[float] = (1.0, 1.0, 1.0),
    ) -> list[bmesh.types.BMFace]:
        mat_idx = self.slot(recipe)
        nu = self.segs(segs_u, max(8, segs_u // 2))
        nv = self.segs(segs_v, max(6, segs_v // 2))
        xform = Matrix.Translation(center) @ Matrix.Diagonal((scale[0], scale[1], scale[2], 1.0))
        ret = bmesh.ops.create_uvsphere(self.bm, u_segments=nu, v_segments=nv, radius=radius, matrix=xform)
        faces = list({f for v in ret["verts"] for f in v.link_faces})
        self._assign(faces, mat_idx, smooth=True)
        return faces

    def quad_screen(
        self,
        center: Sequence[float],
        width: float,
        height: float,
        recipe: str = "screen",
    ) -> bmesh.types.BMFace:
        """Front-facing (+Y) quad with exact screen UVs: u 0 left(+X) to 1 right(-X), v 1 top(+Z) to 0 bottom(-Z)."""
        cx, cy, cz = center
        hw, hh = width * 0.5, height * 0.5
        # Looking from +Y toward -Y: left is +X, right is -X, top is +Z, bottom is -Z.
        v_tl = self.bm.verts.new((cx + hw, cy, cz + hh))
        v_tr = self.bm.verts.new((cx - hw, cy, cz + hh))
        v_br = self.bm.verts.new((cx - hw, cy, cz - hh))
        v_bl = self.bm.verts.new((cx + hw, cy, cz - hh))
        f = self.bm.faces.new((v_bl, v_br, v_tr, v_tl))
        f.material_index = self.slot(recipe)
        f.smooth = False
        # In glTF V=0 is top; Blender's UV origin is bottom-left so V=1 in Blender exports as V=0 in glTF.
        uvs = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
        for loop, uv in zip(f.loops, uvs):
            loop[self.uv_layer].uv = uv
        return f

    def disc_screen(
        self,
        center: Sequence[float],
        radius: float,
        segs: int = 32,
        recipe: str = "screen",
    ) -> list[bmesh.types.BMFace]:
        """Front-facing (+Y) circular dial face with planar 0..1 UVs matching screen conventions."""
        cx, cy, cz = center
        n = self.segs(segs, max(16, segs // 2))
        mat_idx = self.slot(recipe)
        vc = self.bm.verts.new((cx, cy, cz))
        ring = []
        for k in range(n):
            ang = math.tau * k / n
            ring.append(self.bm.verts.new((cx + math.cos(ang) * radius, cy, cz + math.sin(ang) * radius)))
        faces = []
        for k in range(n):
            kn = (k + 1) % n
            # Winding so normal points +Y: (vc, ring[kn], ring[k])
            f = self.bm.faces.new((vc, ring[kn], ring[k]))
            f.material_index = mat_idx
            f.smooth = False
            for loop in f.loops:
                co = loop.vert.co
                u = 0.5 - (co.x - cx) / (2.0 * radius)  # +X (left) -> u=0, -X (right) -> u=1
                v = 0.5 + (co.z - cz) / (2.0 * radius)  # +Z (top) -> v=1 (glTF 0), -Z (bot) -> v=0 (glTF 1)
                loop[self.uv_layer].uv = (u, v)
            faces.append(f)
        return faces

    def hex_nut(
        self,
        center: Sequence[float],
        flat_to_flat: float,
        thickness: float,
        recipe: str = "metal_chrome",
        axis: str = "Y",
    ) -> list[bmesh.types.BMFace]:
        r = flat_to_flat / math.sqrt(3.0)
        cx, cy, cz = center
        if axis == "Y":
            p0, p1 = (cx, cy, cz), (cx, cy + thickness, cz)
        elif axis == "Z":
            p0, p1 = (cx, cy, cz), (cx, cy, cz + thickness)
        else:
            p0, p1 = (cx, cy, cz), (cx + thickness, cy, cz)
        return self.cyl(p0, p1, r, r, segs=6, recipe=recipe, bevel=min(0.0008, thickness * 0.22))

    def screw_head(
        self,
        center: Sequence[float],
        radius: float,
        height: float,
        recipe: str = "metal_bare",
        slot_recipe: str = "metal_anodised:#1c1e22",
    ) -> None:
        cx, cy, cz = center
        self.cyl((cx, cy, cz), (cx, cy + height, cz), radius, radius * 0.86, segs=12, recipe=recipe, bevel=height * 0.35)
        if not self.is_light:
            sw = radius * 0.22
            sl = radius * 1.15
            self.box((cx, cy + height + 0.00015, cz), (sl, 0.0005, sw), slot_recipe, bevel=0.0001, segs=1)
            self.box((cx, cy + height + 0.00015, cz), (sw, 0.0005, sl), slot_recipe, bevel=0.0001, segs=1)

    def build(
        self,
        name: str,
        collection: bpy.types.Collection | None = None,
        weighted: bool = True,
        location: Sequence[float] = (0.0, 0.0, 0.0),
    ) -> bpy.types.Object:
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=1e-6)
        mesh = bpy.data.meshes.new(name)
        self.bm.to_mesh(mesh)
        self.bm.free()

        for rec in self.recipes:
            mesh.materials.append(recipe_material(rec))

        obj = bpy.data.objects.new(name, mesh)
        obj.location = location
        col = collection or bpy.context.scene.collection
        col.objects.link(obj)

        if weighted and len(mesh.polygons) > 0:
            mod = obj.modifiers.new("WeightedNormal", "WEIGHTED_NORMAL")
            mod.weight = 50
            mod.keep_sharp = False
            # Bake weighted normals cleanly into the mesh so export sees exact normals.
            deps = bpy.context.evaluated_depsgraph_get()
            ev = obj.evaluated_get(deps)
            new_mesh = bpy.data.meshes.new_from_object(ev)
            for rec in self.recipes:
                if rec not in [m.name for m in new_mesh.materials if m]:
                    new_mesh.materials.append(recipe_material(rec))
            obj.modifiers.remove(mod)
            old_mesh = obj.data
            obj.data = new_mesh
            bpy.data.meshes.remove(old_mesh)
        return obj


def set_role(obj: bpy.types.Object, role: str, **extras) -> bpy.types.Object:
    """Tag an object with workshop metadata (e.g. moving pivot, axis, screen name)."""
    obj["ws_role"] = role
    for k, v in extras.items():
        obj[k] = v
    return obj


def transform_objects(
    objs: Sequence[bpy.types.Object],
    location: Sequence[float],
    rotation_euler: Sequence[float] = (0.0, 0.0, 0.0),
    scale: Sequence[float] | float = 1.0,
) -> list[bpy.types.Object]:
    """Place a list of returned shelf objects at a target transform without breaking local pivots."""
    loc = Vector(location)
    rot_m = Matrix.Euler(rotation_euler, "XYZ").to_4x4()
    if isinstance(scale, (int, float)):
        s_vec = Vector((scale, scale, scale))
    else:
        s_vec = Vector(scale)
    s_m = Matrix.Diagonal((s_vec.x, s_vec.y, s_vec.z, 1.0))
    world_m = Matrix.Translation(loc) @ rot_m @ s_m
    for o in objs:
        o.matrix_world = world_m @ o.matrix_world
    return list(objs)
