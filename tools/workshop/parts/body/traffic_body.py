"""Parametric Blender 5.2 vehicle body builder for all six traffic & parked car layouts.

Builds each vehicle as a watertight closed shell from smooth longitudinal cross-sections
(with 3-6 cm rounded shoulders, cut wheel arches with deep wheelhouse liners, real solid
painted window frames with glass recessed 1 cm deep and dark rubber/frit reveals, vehicle-
specific recessed grilles, headlamps, taillamps, bumper shadow gaps, door shut lines,
sculpted handles, mirrors, roof rails/rack, Alaska plates, seated driver + passenger, and
a thick 10-20 cm rounded snow lid with a broken edge).

Exports 4 purpose-built LODs sharing ONE CC0-backed 1024x1024 PBR trim-sheet atlas:
  - lod0: near    <= 6,000 tris
  - lod1: 25 m    <= 1,500 tris (TV near tier)
  - lod2: 70 m    <=   400 tris (TV 25 m tier, opaque reflective glass)
  - lod3: 200 m   <=    90 tris (TV 70 m+ tier)

GLB nodes:
  `body`, `wheel_fl`, `wheel_fr`, `wheel_rl`, `wheel_rr`, `driver`, `passenger`, `snow_cap`
  plus `bed_cap` on vehicles with a pickup topper cap, and locators on LOD0.
"""

from __future__ import annotations

import argparse
import json
import math
import struct
import sys
import tomllib
from pathlib import Path
from typing import Any, Callable, Sequence

import bpy
import bmesh
import numpy as np
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from tools.workshop.parts.body.traffic_atlas import tile_uv_gltf

LOD_LIMITS = {0: 6000, 1: 1500, 2: 400, 3: 90}


def clamp(v: float, lo: float, hi: float) -> float:
    return lo if v < lo else (hi if v > hi else v)


def smoothstep(e0: float, e1: float, x: float) -> float:
    if e1 == e0:
        return 0.0 if x < e0 else 1.0
    t = clamp((x - e0) / (e1 - e0), 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def c2b(x: float, y: float, z: float) -> tuple[float, float, float]:
    """Car-floor (+X right, +Y up, +Z fwd) -> Blender (+X left, -Y fwd, +Z up)."""
    return (-x, -z, y)


def v_c2b(x: float, y: float, z: float) -> Vector:
    return Vector((-x, -z, y))


# =============================================================================
# PARAMETRIC VEHICLE SPECIFICATION (READS LAYOUT TOML)
# =============================================================================

class CarSpec:
    """Continuous curved hull equations parameterized cleanly from a layout TOML."""

    def __init__(self, cfg: dict[str, Any]):
        m = cfg["meta"]
        b = cfg["body"]
        self.name: str = m["name"]
        self.kind: str = m["kind"]
        self.plate_slot: int = int(m.get("plate_slot", 0))
        self.default_paint_hex: str = m.get("default_paint_hex", "#2d4c68")

        mm = 0.001
        self.length = m["length_mm"] * mm
        self.width = m["width_mm"] * mm
        self.half_w = self.width * 0.5
        self.height = m["height_mm"] * mm
        self.wheelbase = m["wheelbase_mm"] * mm
        self.front_overhang = m["front_overhang_mm"] * mm
        self.rear_overhang = m["rear_overhang_mm"] * mm
        self.track = m["track_mm"] * mm
        self.half_track = self.track * 0.5
        self.tyre_r = m["tyre_radius_mm"] * mm
        self.tyre_w = m["tyre_width_mm"] * mm
        self.rim_r = m["rim_radius_mm"] * mm
        self.rim_spokes = int(m.get("rim_spokes", 5))
        self.dual_rear_wheels = bool(m.get("dual_rear_wheels", False))

        self.axle_f = self.wheelbase * 0.5
        self.axle_r = -self.wheelbase * 0.5

        self.rocker_y = b["rocker_y_mm"] * mm
        self.floor_y = b.get("floor_y_mm", b["rocker_y_mm"] + 80) * mm
        self.waist_y = b["waist_y_mm"] * mm
        self.shoulder_y = b["shoulder_y_mm"] * mm
        self.roof_edge_y = b["roof_edge_y_mm"] * mm
        self.roof_crown_y = b["roof_crown_y_mm"] * mm
        self.cap_roof_y = b.get("cap_roof_y_mm", b["roof_crown_y_mm"]) * mm
        self.hood_front_y = b["hood_front_y_mm"] * mm
        self.hood_rear_y = b["hood_rear_y_mm"] * mm
        self.trunk_y = b["trunk_y_mm"] * mm

        self.nose_z = b["nose_z_mm"] * mm
        self.hood_rear_z = b["hood_rear_z_mm"] * mm
        self.ws_top_z = b["windscreen_top_z_mm"] * mm
        self.roof_rear_z = b["roof_rear_z_mm"] * mm
        self.trunk_front_z = b["trunk_front_z_mm"] * mm
        self.tail_z = b["tail_z_mm"] * mm
        self.cab_rear_z = b.get("cab_rear_z_mm", b["roof_rear_z_mm"]) * mm
        self.bed_front_z = b.get("bed_front_z_mm", b["roof_rear_z_mm"]) * mm

        self.tumblehome = b["tumblehome_mm"] * mm
        self.barrel = b["barrel_mm"] * mm
        self.shoulder_bevel = b.get("shoulder_bevel_mm", 45) * mm
        self.arch_clear = b["arch_clearance_mm"] * mm
        self.arch_flare = b["arch_flare_mm"] * mm
        self.arch_r = self.tyre_r + self.arch_clear
        self.arch_cy = self.tyre_r + (0.015 if not b.get("school_bus") else 0.020)

        self.cladding_y = b.get("cladding_y_mm", 0) * mm
        self.door_seams_z = [z * mm for z in b.get("door_seams_z_mm", [])]
        self.handle_y = b["handle_y_mm"] * mm
        self.handle_z = [z * mm for z in b.get("handle_z_mm", [])]
        self.bumper_style: str = b.get("bumper_style", "painted")
        self.grille_style: str = b.get("grille_style", "saloon")

        self.roof_rails = bool(b.get("roof_rails", False))
        self.roof_rack = bool(b.get("roof_rack", False))
        self.running_boards = bool(b.get("running_boards", False))
        self.bed_cap = bool(b.get("bed_cap", False))
        self.panel_van = bool(b.get("panel_van", False))
        self.school_bus = bool(b.get("school_bus", False))

        self.exhaust_x = b["exhaust_x_mm"] * mm
        self.exhaust_y = b["exhaust_y_mm"] * mm
        self.driver_x = b["driver_x_mm"] * mm
        self.driver_y = b["driver_y_mm"] * mm
        self.driver_z = b["driver_z_mm"] * mm
        self.snow_roof = b.get("snow_roof_mm", 145) * mm
        self.snow_hood = b.get("snow_hood_mm", 100) * mm

        # For pickup: greenhouse rear is cab_rear_z; for others it is trunk_front_z/roof_rear_z
        self.gh_rear_bot_z = self.cab_rear_z if self.kind == "work_pickup" else self.trunk_front_z
        self.gh_rear_top_z = (self.cab_rear_z + 0.14) if self.kind == "work_pickup" else self.roof_rear_z

    def nose_plan_z(self, x: float) -> float:
        hw = self.bus_hood_half_w() if self.school_bus else self.half_w
        u = clamp(abs(x) / max(hw, 0.2), 0.0, 1.05)
        if self.school_bus:
            return self.nose_z - 0.030 * (u * u) - 0.055 * max(0.0, u - 0.72) ** 1.6
        if self.panel_van:
            return self.nose_z - 0.075 * (u * u) - 0.130 * max(0.0, u - 0.66) ** 1.7
        if self.kind in ("saloon", "estate"):
            return self.nose_z - 0.095 * (u * u) - 0.185 * max(0.0, u - 0.62) ** 1.65
        return self.nose_z - 0.055 * (u * u) - 0.120 * max(0.0, u - 0.68) ** 1.6

    def tail_plan_z(self, x: float) -> float:
        u = clamp(abs(x) / max(self.half_w, 0.2), 0.0, 1.05)
        if self.school_bus:
            return self.tail_z + 0.015 * (u * u) + 0.045 * max(0.0, u - 0.78) ** 1.6
        if self.panel_van:
            return self.tail_z + 0.025 * (u * u) + 0.065 * max(0.0, u - 0.74) ** 1.6
        if self.kind in ("saloon", "estate"):
            return self.tail_z + 0.055 * (u * u) + 0.135 * max(0.0, u - 0.64) ** 1.65
        return self.tail_z + 0.024 * (u * u) + 0.065 * max(0.0, u - 0.74) ** 1.6

    def bus_hood_half_w(self) -> float:
        return 0.76

    def belt_y(self, z: float) -> float:
        if self.school_bus:
            if z > self.hood_rear_z:
                t = smoothstep(self.hood_rear_z, self.nose_z, z)
                return self.hood_rear_y + (self.hood_front_y - self.hood_rear_y) * (t ** 1.2)
            return self.waist_y
        if z >= self.hood_rear_z:
            t = smoothstep(self.hood_rear_z, self.nose_z, z)
            return self.hood_rear_y + (self.hood_front_y - self.hood_rear_y) * (t ** 1.2)
        if z <= self.trunk_front_z and self.kind == "saloon":
            t = smoothstep(self.trunk_front_z, self.tail_z, z)
            return self.trunk_y - 0.060 * (t ** 1.3)
        if self.kind == "work_pickup" and z <= self.bed_front_z:
            return self.waist_y
        t_mid = clamp((z - self.tail_z) / max(self.hood_rear_z - self.tail_z, 0.5), 0.0, 1.0)
        return self.waist_y + 0.018 * (1.0 - t_mid)

    def flank_half_w_base(self, z: float) -> float:
        """Plan-view base half-width at station z (before vertical barrel/bevel)."""
        hw = self.half_w
        if self.school_bus:
            if z < self.tail_z + 0.35:
                t = smoothstep(self.tail_z + 0.35, self.tail_z, z)
                hw -= 0.025 * (t * t)
            return hw
        if z > self.axle_f + 0.12:
            t = smoothstep(self.axle_f + 0.12, self.nose_z, z)
            taper = 0.115 if self.kind in ("saloon", "estate") else (0.090 if self.panel_van else 0.065)
            hw -= taper * (t * t)
        elif z < self.axle_r - 0.12:
            t = smoothstep(self.axle_r - 0.12, self.tail_z, z)
            taper = 0.080 if self.kind in ("saloon", "estate") else 0.038
            hw -= taper * (t * t)
        return hw

    def flank_x(self, y: float, z: float, with_flare: bool = True) -> float:
        """Smooth cross-section flank surface from rocker to beltline with 3-6 cm rounded shoulder bevel."""
        hw = self.flank_half_w_base(z)
        by = self.belt_y(z)
        span = max(by - self.rocker_y, 0.25)
        vy = clamp((y - self.rocker_y) / span, 0.0, 1.0)

        # Lower rocker bevel (4 cm rounded roll-under)
        rocker_tuck = -(0.032 if self.school_bus else 0.052) * (1.0 - smoothstep(0.0, 0.24, vy)) ** 1.5
        # Smooth vertical barrel curvature
        barrel_u = (vy - 0.54) / 0.50
        barrel = self.barrel * (1.0 - clamp(barrel_u * barrel_u, 0.0, 1.0))
        # Subtle crisp character shoulder highlight
        sh_v = clamp((self.shoulder_y - self.rocker_y) / span, 0.65, 0.92)
        shoulder = (0.008 if self.school_bus else 0.014) * math.exp(-((vy - sh_v) / 0.085) ** 2)
        # 3-6 cm rounded upper shoulder bevel rolling cleanly into the beltline/window sill
        bev_span = clamp(self.shoulder_bevel * 1.4 / span, 0.08, 0.25)
        belt_roll = -(self.shoulder_bevel * 0.95) * smoothstep(1.0 - bev_span, 1.0, vy) ** 1.45

        x = hw + rocker_tuck + barrel + shoulder + belt_roll

        if with_flare and self.arch_flare > 0.002:
            r_lip = self.arch_r + 0.032
            r_blend = self.arch_r + 0.115
            axles = (self.axle_r,) if self.school_bus else (self.axle_f, self.axle_r)
            for az in axles:
                r = math.hypot(z - az, y - self.arch_cy)
                if self.arch_r - 0.04 <= r <= r_blend and y >= self.rocker_y - 0.02:
                    if r <= r_lip:
                        t = smoothstep(self.arch_r - 0.015, r_lip, r)
                        x += self.arch_flare * t
                    else:
                        t = 1.0 - smoothstep(r_lip, r_blend, r)
                        x += self.arch_flare * (t * t)
        return x

    def arch_half_chord(self, rocker_y: float | None = None) -> float:
        ry = self.rocker_y if rocker_y is None else rocker_y
        dy = clamp(ry - self.arch_cy, -self.arch_r * 0.92, self.arch_r * 0.60)
        return math.sqrt(max(0.01, self.arch_r * self.arch_r - dy * dy))

    def hood_y(self, x: float, z: float) -> float:
        if self.school_bus:
            w = self.bus_hood_half_w()
            u = clamp(abs(x) / w, 0.0, 1.0)
            t = smoothstep(self.hood_rear_z, self.nose_z, z)
            base = self.hood_rear_y + (self.hood_front_y - self.hood_rear_y) * (t ** 1.15)
            crown = 0.065 * (1.0 - u * u) - 0.045 * smoothstep(0.76, 1.0, u) ** 1.8
            nose_roll = -0.055 * smoothstep(self.nose_z - 0.16, self.nose_z, z) ** 1.8
            return base + crown + nose_roll
        w = self.flank_x(self.belt_y(z), z, with_flare=False)
        u = clamp(abs(x) / max(w, 0.2), 0.0, 1.0)
        base = self.belt_y(z)
        # Crown peaks at center (u=0) and meets exact belt_y(z) at u=1 -> 0.000 mm seam with flanks!
        crown = 0.046 * (1.0 - u * u)
        zn = self.nose_plan_z(x)
        drop_span = 0.22 if self.kind in ("saloon", "estate") else 0.15
        nose_roll = -(0.058 if self.kind in ("saloon", "estate") else 0.036) * smoothstep(zn - drop_span, zn, z) ** 1.75
        return base + crown + nose_roll

    def trunk_lid_y(self, x: float, z: float) -> float:
        w = self.flank_x(self.belt_y(z), z, with_flare=False)
        u = clamp(abs(x) / max(w, 0.2), 0.0, 1.0)
        base = self.belt_y(z)
        crown = 0.032 * (1.0 - u * u)
        tail_roll = -0.024 * smoothstep(self.tail_z + 0.14, self.tail_z, z) ** 1.8
        return base + crown + tail_roll

    def roof_half_w(self, z: float) -> float:
        base = self.flank_x(self.belt_y(clamp(z, self.tail_z, self.hood_rear_z)),
                            clamp(z, self.tail_z, self.hood_rear_z), with_flare=False) - self.tumblehome
        if not self.school_bus and not self.panel_van:
            if z > self.ws_top_z - 0.35:
                t = smoothstep(self.ws_top_z - 0.35, self.ws_top_z, z)
                base -= 0.022 * t
            if z < self.gh_rear_top_z + 0.35:
                t = smoothstep(self.gh_rear_top_z + 0.35, self.gh_rear_top_z, z)
                base -= (0.038 if self.kind == "saloon" else 0.018) * t
        return max(base, 0.45)

    def roof_y(self, x: float, z: float) -> float:
        rw = self.roof_half_w(z)
        u = clamp(abs(x) / max(rw, 0.1), 0.0, 1.0)
        z0 = self.gh_rear_top_z
        z1 = self.ws_top_z
        z_mid = 0.5 * (z0 + z1)
        z_half = max(0.5 * (z1 - z0), 0.3)
        zf = clamp((z - z_mid) / z_half, -1.0, 1.0)
        crown_h = self.roof_crown_y - self.roof_edge_y
        fore_arch = crown_h * (0.12 if self.school_bus or self.panel_van else 0.28) * (1.0 - zf * zf)
        # Smooth rounded 4-6 cm roof shoulder rolling cleanly into roof crown!
        trans_arch = crown_h * 0.90 * (1.0 - (u ** 2.2))
        return self.roof_edge_y + fore_arch + trans_arch

    def greenhouse_x(self, y: float, z: float) -> float:
        """Exact continuous side surface from beltline (t=0) to roof shoulder edge (t=1)."""
        zc = clamp(z, self.tail_z, self.hood_rear_z)
        by = self.belt_y(zc)
        t = clamp((y - by) / max(self.roof_edge_y - by, 0.2), 0.0, 1.0)
        w_bot = self.flank_x(by, zc, with_flare=False)
        w_top = self.roof_half_w(zc)
        bow = (0.018 if self.school_bus else 0.030) * t * (1.0 - t)
        return w_bot * (1.0 - t) + w_top * t + bow

    def gh_front_bot_z(self, u: float) -> float:
        """Bottom Z of windscreen across u in [-1, 1]; matches hood rear edge exactly!"""
        bow = 1.0 - u * u
        return self.hood_rear_z + bow * (0.035 if self.school_bus else 0.055)

    def gh_front_top_z(self, u: float) -> float:
        bow = 1.0 - u * u
        return self.ws_top_z + bow * (0.040 if self.school_bus else 0.035)

    def gh_rear_bot_z_at(self, u: float) -> float:
        bow = 1.0 - u * u
        if self.kind == "work_pickup":
            return self.cab_rear_z - bow * 0.018
        if self.school_bus or self.panel_van:
            return self.tail_plan_z(u * self.flank_x(self.belt_y(self.tail_z), self.tail_z, with_flare=False))
        return self.trunk_front_z - bow * 0.040

    def gh_rear_top_z_at(self, u: float) -> float:
        bow = 1.0 - u * u
        return self.gh_rear_top_z - bow * (0.015 if self.school_bus or self.panel_van else 0.025)

    def windscreen_pt(self, u: float, t: float) -> tuple[float, float, float]:
        """Outer painted greenhouse front face: u in [-1, 1], t in [0, 1] bottom->top."""
        z_bot = self.gh_front_bot_z(u)
        z_top = self.gh_front_top_z(u)
        z = z_bot * (1.0 - t) + z_top * t
        rw = self.roof_half_w(z_top)
        y_bot = self.belt_y(self.hood_rear_z) if not self.school_bus else self.waist_y
        if not self.school_bus:
            # Meet exact hood_y along the cowl so there is ZERO gap!
            wb = self.flank_x(self.belt_y(self.hood_rear_z), self.hood_rear_z, with_flare=False)
            y_bot = self.hood_y(u * wb, self.hood_rear_z)
        y_top = self.roof_y(u * rw, z_top)
        y = y_bot * (1.0 - t) + y_top * t
        w = self.greenhouse_x(y, min(z, self.hood_rear_z))
        return (u * w, y, z)

    def rear_gh_pt(self, u: float, t: float) -> tuple[float, float, float]:
        """Outer painted greenhouse rear face: u in [-1, 1], t in [0, 1] bottom->top."""
        z_bot = self.gh_rear_bot_z_at(u)
        z_top = self.gh_rear_top_z_at(u)
        z = z_bot * (1.0 - t) + z_top * t
        rw = self.roof_half_w(z_top)
        if self.kind == "saloon":
            wb = self.flank_x(self.belt_y(self.trunk_front_z), self.trunk_front_z, with_flare=False)
            y_bot = self.trunk_lid_y(u * wb, self.trunk_front_z)
        else:
            y_bot = self.belt_y(clamp(z_bot, self.tail_z, self.hood_rear_z))
        y_top = self.roof_y(u * rw, z_top)
        y = y_bot * (1.0 - t) + y_top * t
        w = self.greenhouse_x(y, clamp(z, self.tail_z, self.hood_rear_z))
        return (u * w, y, z)

    def side_gh_pt(self, h: float, u: float, t: float) -> tuple[float, float, float]:
        """Outer painted greenhouse side surface: u in [0, 1] rear->front, t in [0, 1] belt->roof_edge.
        At u=0 matches rear_gh_pt(h, t) and at u=1 matches windscreen_pt(h, t) WATERTIGHT!
        In the middle, B-pillars and mullions stay cleanly vertical instead of slanting with the windscreen!
        """
        z_b0 = self.gh_rear_bot_z_at(h)
        z_b1 = self.gh_front_bot_z(h)
        z_t0 = self.gh_rear_top_z_at(h)
        z_t1 = self.gh_front_top_z(h)
        z_bot = z_b0 + (z_b1 - z_b0) * u
        if self.school_bus:
            # Bus windscreen is nearly upright so linear blend keeps mullions crisp & evenly spaced
            z_top = z_t0 + (z_t1 - z_t0) * u
        else:
            # Smoothly map u -> z_top so the middle stays vertical (z_top == z_bot) while u->0/1 meet C/A-pillars!
            z_lin = z_t0 + (z_t1 - z_t0) * u
            z_vert = clamp(z_bot, z_t0 + 0.02, z_t1 - 0.02)
            # Near ends (u < 0.15 or u > 0.85) blend smoothly into exact z_t0 / z_t1
            w_end = smoothstep(0.20, 0.0, u) + smoothstep(0.80, 1.0, u)
            z_top = z_vert * (1.0 - w_end) + z_lin * w_end
        z = z_bot * (1.0 - t) + z_top * t
        zc = clamp(z, self.tail_z, self.hood_rear_z)
        y_bot = self.belt_y(zc)
        y_top = self.roof_y(h * self.roof_half_w(z_top), z_top)
        y = y_bot * (1.0 - t) + y_top * t
        x = h * self.greenhouse_x(y, zc)
        return (x, y, z)


# =============================================================================
# UV-AWARE TRIM-SHEET BMESH BUILDER
# =============================================================================

class TrafficMesh:
    """Builds curved multi-material geometry with direct trim-sheet UV coordinates."""

    def __init__(self, name: str, col: bpy.types.Collection):
        self.name = name
        self.col = col
        self.bm = bmesh.new()
        self.uv_layer = self.bm.loops.layers.uv.new("UVMap")
        self.mats: list[str] = []
        self._mat_idx: dict[str, int] = {}

    def mat(self, game_mat: str) -> int:
        idx = self._mat_idx.get(game_mat)
        if idx is None:
            idx = len(self.mats)
            self.mats.append(game_mat)
            self._mat_idx[game_mat] = idx
        return idx

    def _v(self, p: Sequence[float]) -> bmesh.types.BMVert:
        return self.bm.verts.new(c2b(p[0], p[1], p[2]))

    def _set_quad_uv(self, face: bmesh.types.BMFace, tile: str, u0: float, v0: float, u1: float, v1: float) -> None:
        tu0, tv0, tu1, tv1 = tile_uv_gltf(tile)

        def uv_pt(su: float, sv: float) -> tuple[float, float]:
            ug = tu0 + (tu1 - tu0) * clamp(su, 0.0, 1.0)
            vg = tv0 + (tv1 - tv0) * clamp(sv, 0.0, 1.0)
            return (ug, 1.0 - vg)

        coords = [uv_pt(u0, v0), uv_pt(u1, v0), uv_pt(u1, v1), uv_pt(u0, v1)]
        for loop, c in zip(face.loops, coords):
            loop[self.uv_layer].uv = c

    def _set_poly_uv_box(self, face: bmesh.types.BMFace, tile: str) -> None:
        tu0, tv0, tu1, tv1 = tile_uv_gltf(tile)
        um = 0.5 * (tu0 + tu1)
        vm = 1.0 - 0.5 * (tv0 + tv1)
        du = (tu1 - tu0) * 0.35
        dv = (tv1 - tv0) * 0.35
        n = len(face.loops)
        for k, loop in enumerate(face.loops):
            a = 2.0 * math.pi * k / max(n, 3)
            loop[self.uv_layer].uv = (um + du * math.cos(a), vm + dv * math.sin(a))

    def grid(
        self,
        pts: list[list[tuple[float, float, float]]],
        game_mat: str,
        tile: str,
        smooth: bool = True,
        out_dir: tuple[float, float, float] | None = None,
        out_hint: tuple[float, float, float] | None = None,
        closed_u: bool = False,
        closed_v: bool = False,
    ) -> None:
        mi = self.mat(game_mat)
        nu, nv = len(pts), len(pts[0])
        vg = [[self._v(p) for p in row] for row in pts]
        u_end = nu if closed_u else nu - 1
        v_end = nv if closed_v else nv - 1
        dir_bl = Vector(c2b(*out_dir)) if out_dir is not None else None
        hint_bl = Vector(c2b(*out_hint)) if out_hint is not None else None
        for iu in range(u_end):
            iu1 = (iu + 1) % nu
            u0, u1 = iu / max(u_end, 1), (iu + 1) / max(u_end, 1)
            for iv in range(v_end):
                iv1 = (iv + 1) % nv
                v0, v1 = iv / max(v_end, 1), (iv + 1) / max(v_end, 1)
                quad = [vg[iu][iv], vg[iu1][iv], vg[iu1][iv1], vg[iu][iv1]]
                if len({v for v in quad}) < 3:
                    continue
                try:
                    f = self.bm.faces.new(quad)
                except ValueError:
                    continue
                f.material_index = mi
                f.smooth = smooth
                if dir_bl is not None or hint_bl is not None:
                    f.normal_update()
                    tgt = dir_bl if dir_bl is not None else (hint_bl - f.calc_center_median())
                    if f.normal.dot(tgt) < 0.0:
                        f.normal_flip()
                self._set_quad_uv(f, tile, u0, v0, u1, v1)

    def quad(
        self,
        p0: tuple[float, float, float],
        p1: tuple[float, float, float],
        p2: tuple[float, float, float],
        p3: tuple[float, float, float],
        game_mat: str,
        tile: str,
        out_dir: tuple[float, float, float],
        smooth: bool = False,
        flip_u: bool = False,
    ) -> None:
        mi = self.mat(game_mat)
        vs = [self._v(p) for p in (p0, p1, p2, p3)]
        try:
            f = self.bm.faces.new(vs)
        except ValueError:
            return
        f.material_index = mi
        f.smooth = smooth
        f.normal_update()
        if f.normal.dot(Vector(c2b(*out_dir))) < 0.0:
            f.normal_flip()
        tu0, tv0, tu1, tv1 = tile_uv_gltf(tile, pad_px=4)
        ua, ub = (tu1, tu0) if flip_u else (tu0, tu1)
        vb, vt = 1.0 - tv1, 1.0 - tv0
        uv_by_v = {vs[0]: (ua, vb), vs[1]: (ub, vb), vs[2]: (ub, vt), vs[3]: (ua, vt)}
        for loop in f.loops:
            loop[self.uv_layer].uv = uv_by_v[loop.vert]

    def loft_rings(
        self,
        rings: list[list[tuple[float, float, float]]],
        game_mat: str,
        tile: str,
        closed_ring: bool = True,
        cap0: bool = False,
        cap1: bool = False,
        smooth: bool = True,
    ) -> None:
        mi = self.mat(game_mat)
        vr = [[self._v(p) for p in ring] for ring in rings]
        faces: list[bmesh.types.BMFace] = []
        n = len(vr[0])
        k_end = n if closed_ring else n - 1
        nr = len(vr)
        for i in range(nr - 1):
            r0, r1 = vr[i], vr[i + 1]
            u0, u1 = i / max(nr - 1, 1), (i + 1) / max(nr - 1, 1)
            for k in range(k_end):
                k1 = (k + 1) % n
                v0, v1 = k / max(k_end, 1), (k + 1) / max(k_end, 1)
                try:
                    f = self.bm.faces.new([r0[k], r0[k1], r1[k1], r1[k]])
                    f.material_index = mi
                    f.smooth = smooth
                    self._set_quad_uv(f, tile, u0, v0, u1, v1)
                    faces.append(f)
                except ValueError:
                    pass
        if cap0 and len(vr[0]) >= 3:
            try:
                f = self.bm.faces.new(list(reversed(vr[0])))
                f.material_index = mi
                f.smooth = False
                self._set_poly_uv_box(f, tile)
                faces.append(f)
            except ValueError:
                pass
        if cap1 and len(vr[-1]) >= 3:
            try:
                f = self.bm.faces.new(vr[-1])
                f.material_index = mi
                f.smooth = False
                self._set_poly_uv_box(f, tile)
                faces.append(f)
            except ValueError:
                pass
        if closed_ring and cap0 and cap1 and faces:
            bmesh.ops.recalc_face_normals(self.bm, faces=faces)

    def tube(
        self,
        path: Sequence[tuple[float, float, float]],
        radii: float | Sequence[float],
        game_mat: str,
        tile: str,
        sides: int = 8,
        cap0: bool = True,
        cap1: bool = True,
        smooth: bool = True,
    ) -> None:
        n_pts = len(path)
        rad_list = [radii] * n_pts if isinstance(radii, (int, float)) else list(radii)
        rings: list[list[tuple[float, float, float]]] = []
        prev_u: Vector | None = None
        for i, p in enumerate(path):
            pv = Vector(p)
            if i == 0:
                t = (Vector(path[1]) - pv).normalized()
            elif i == n_pts - 1:
                t = (pv - Vector(path[-2])).normalized()
            else:
                t = (Vector(path[i + 1]) - Vector(path[i - 1])).normalized()
            if prev_u is None:
                ref = Vector((0.0, 1.0, 0.0)) if abs(t.y) < 0.85 else Vector((1.0, 0.0, 0.0))
                u = t.cross(ref).normalized()
            else:
                u = prev_u - t * prev_u.dot(t)
                u = u.normalized() if u.length > 1e-6 else t.cross(Vector((0.0, 1.0, 0.0))).normalized()
            v = t.cross(u).normalized()
            prev_u = u
            r = rad_list[i]
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides
                q = pv + (u * math.cos(a) + v * math.sin(a)) * r
                ring.append((q.x, q.y, q.z))
            rings.append(ring)
        self.loft_rings(rings, game_mat, tile, closed_ring=True, cap0=cap0, cap1=cap1, smooth=smooth)

    def revolved(
        self,
        profile_rz: Sequence[tuple[float, float]],
        center: tuple[float, float, float],
        axis: tuple[float, float, float],
        game_mat: str,
        tile: str,
        sides: int = 16,
        smooth: bool = True,
        closed_profile: bool = True,
    ) -> None:
        ax = Vector(axis).normalized()
        ref = Vector((0.0, 1.0, 0.0)) if abs(ax.y) < 0.85 else Vector((1.0, 0.0, 0.0))
        u = ax.cross(ref).normalized()
        v = ax.cross(u).normalized()
        c = Vector(center)
        rings = []
        for r, z_off in profile_rz:
            ring = []
            for k in range(sides):
                a = 2.0 * math.pi * k / sides + math.pi * 0.5
                q = c + ax * z_off + (u * math.cos(a) + v * math.sin(a)) * r
                ring.append((q.x, q.y, q.z))
            rings.append(ring)
        if closed_profile:
            rings.append(rings[0])
        self.loft_rings(rings, game_mat, tile, closed_ring=True, cap0=False, cap1=False, smooth=smooth)

    def box(
        self,
        center: tuple[float, float, float],
        size: tuple[float, float, float],
        game_mat: str,
        tile: str,
        bevel: float = 0.0,
        rot_car: tuple[float, float, float] | None = None,
        smooth: bool = True,
    ) -> None:
        mi = self.mat(game_mat)
        sx, sy, sz = size
        mat = Matrix.Diagonal((sx, sz, sy, 1.0))
        ret = bmesh.ops.create_cube(self.bm, size=1.0, matrix=mat)
        verts = ret["verts"]
        edges = list({e for v in verts for e in v.link_edges})
        faces = list({f for v in verts for f in v.link_faces})
        for f in faces:
            f.material_index = mi
            f.smooth = smooth
        if bevel > 0.0:
            b = min(bevel, min(sx, sy, sz) * 0.42)
            res = bmesh.ops.bevel(self.bm, geom=edges, offset=b, offset_type="OFFSET", segments=1,
                                  profile=0.5, affect="EDGES", clamp_overlap=True)
            verts = [v for v in (set(verts) | set(res.get("verts", []))) if v.is_valid]
            faces = list({f for v in verts for f in v.link_faces if f.is_valid} | {f for f in res.get("faces", []) if f.is_valid})
        if rot_car is not None:
            rx, ry, rz = rot_car
            rot_m = Matrix.Rotation(-rx, 4, "X") @ Matrix.Rotation(-rz, 4, "Y") @ Matrix.Rotation(ry, 4, "Z")
            bmesh.ops.transform(self.bm, matrix=rot_m, verts=verts)
        bmesh.ops.translate(self.bm, vec=v_c2b(*center), verts=verts)
        for f in faces:
            if f.is_valid:
                f.material_index = mi
                f.smooth = smooth
                self._set_poly_uv_box(f, tile)

    def framed_surface(
        self,
        pt_fn: Callable[[float, float], tuple[float, float, float]],
        out_dir: tuple[float, float, float],
        windows: Sequence[tuple[float, float, float, float, bool]],
        glass_mat: str,
        lod: int,
        u_range: tuple[float, float] = (0.0, 1.0),
        blackout_u_spans: Sequence[tuple[float, float]] = (),
        recess: float = 0.012,
        frit_frac_u: float = 0.035,
        frit_frac_t: float = 0.065,
        frame_mat: str = "skin",
        frame_tile: str = "paint",
    ) -> None:
        """Build a solid painted outer surface with TRUE cut window holes, 1.2 cm inward dark
        rubber reveals, dark ceramic frit borders, and curved glass set 1 cm deep inside!

        Each entry in `windows` is `(u0, u1, t0, t1, split_sash)`.
        """
        ua, ub = u_range
        od = Vector(out_dir).normalized()

        # Collect sorted unique cut stations along u and t
        u_set = {ua, ub}
        t_set = {0.0, 1.0}
        for w0, w1, t0, t1, _ in windows:
            u_set.add(clamp(w0, ua, ub))
            u_set.add(clamp(w1, ua, ub))
            t_set.add(clamp(t0, 0.0, 1.0))
            t_set.add(clamp(t1, 0.0, 1.0))
        for ba, bb in blackout_u_spans:
            u_set.add(clamp(ba, ua, ub))
            u_set.add(clamp(bb, ua, ub))

        u_cuts = sorted(u_set)
        t_cuts = sorted(t_set)

        # Subdivide wide spans on LOD0 for crisp curved reflections
        def refine(vals: list[float], max_step: float) -> list[float]:
            out = [vals[0]]
            for v in vals[1:]:
                prev = out[-1]
                span = v - prev
                if span > max_step:
                    n = int(math.ceil(span / max_step))
                    for k in range(1, n):
                        out.append(prev + span * k / n)
                if v - out[-1] > 1e-4:
                    out.append(v)
            return out

        u_step = (ub - ua) * (0.24 if lod == 0 else (0.75 if lod == 1 else 2.5))
        t_step = 0.36 if lod == 0 else 1.2
        u_grid = refine(u_cuts, u_step)
        t_grid = refine(t_cuts, t_step)

        def in_window(um: float, tm: float) -> bool:
            for w0, w1, t0, t1, _ in windows:
                if w0 < um < w1 and t0 < tm < t1:
                    return True
            return False

        def in_blackout(um: float, tm: float) -> bool:
            if not (0.04 < tm < 0.94):
                return False
            for ba, bb in blackout_u_spans:
                if ba < um < bb:
                    return True
            return False

        # 1. Outer solid painted frame grid (every cell outside window holes!)
        for iu in range(len(u_grid) - 1):
            u0, u1 = u_grid[iu], u_grid[iu + 1]
            um = 0.5 * (u0 + u1)
            for it in range(len(t_grid) - 1):
                t0, t1 = t_grid[it], t_grid[it + 1]
                tm = 0.5 * (t0 + t1)
                if in_window(um, tm):
                    continue
                is_blk = in_blackout(um, tm)
                mat_c = "plain" if is_blk else frame_mat
                tile_c = "chassis" if is_blk else frame_tile
                p00 = pt_fn(u0, t0)
                p10 = pt_fn(u1, t0)
                p11 = pt_fn(u1, t1)
                p01 = pt_fn(u0, t1)
                self.quad(p00, p10, p11, p01, mat_c, tile_c, out_dir, smooth=True)

        # 2. For each window opening: 1.2 cm inward dark rubber reveal + dark frit border + 1 cm recessed glass!
        for w0, w1, t0, t1, split_sash in windows:
            # Use exact u_grid knots inside [w0, w1] so reveal & glass follow curved roof brow 100% watertight!
            u_span = [u for u in u_grid if w0 - 1e-5 <= u <= w1 + 1e-5]
            if len(u_span) < 2:
                u_span = [w0, w1]
            elif lod == 0 and len(u_span) == 2 and (w1 - w0) > (ub - ua) * 0.25:
                u_span = [w0, 0.5 * (w0 + w1), w1]
            nt_w = 2 if lod == 0 else 1

            def inset_pt(u: float, t: float, d: float) -> tuple[float, float, float]:
                px, py, pz = pt_fn(u, t)
                return (px - od.x * d, py - od.y * d, pz - od.z * d)

            # Inward dark rubber reveal walls around all 4 edges (LOD0 only; saves ~200 tris on LOD1!)
            if lod == 0 and recess > 0.002:
                # Bottom & top reveals matching exact outer frame knots!
                for t_e, r_dir in ((t0, (0.0, 1.0, 0.0)), (t1, (0.0, -1.0, 0.0))):
                    r_pts = [
                        [pt_fn(uk, t_e) for uk in u_span],
                        [inset_pt(uk, t_e, recess) for uk in u_span],
                    ]
                    self.grid(r_pts, "plain", "chassis", smooth=False, out_dir=r_dir)
                # Left & right reveals
                for u_e, sgn in ((w0, 1.0), (w1, -1.0)):
                    r_pts = [
                        [pt_fn(u_e, t0 + (t1 - t0) * k / nt_w) for k in range(nt_w + 1)],
                        [inset_pt(u_e, t0 + (t1 - t0) * k / nt_w, recess) for k in range(nt_w + 1)],
                    ]
                    pa = Vector(pt_fn(w0, 0.5 * (t0 + t1)))
                    pb = Vector(pt_fn(w1, 0.5 * (t0 + t1)))
                    edir = (pb - pa).normalized() * sgn
                    self.grid(r_pts, "plain", "chassis", smooth=False, out_dir=(edir.x, edir.y, edir.z))

            # Dark ceramic frit border + curved recessed glass (LOD0 gets explicit frit frame; LOD1/2 lean glass)
            depth = recess if lod <= 1 else 0.004
            if lod == 0 and frit_frac_u > 0.001:
                du = (w1 - w0) * frit_frac_u
                dt = (t1 - t0) * frit_frac_t
                wu_a, wu_b = w0 + du, w1 - du
                wt_a, wt_b = t0 + dt, t1 - dt
                u_in = [wu_a + (wu_b - wu_a) * (uk - w0) / max(w1 - w0, 1e-5) for uk in u_span]
                # Curved bottom & top dark frit strips matching u_span knots!
                self.grid([[inset_pt(uk, t0, depth) for uk in u_span],
                           [inset_pt(ui, wt_a, depth) for ui in u_in]], "plain", "chassis", smooth=True, out_dir=out_dir)
                self.grid([[inset_pt(ui, wt_b, depth) for ui in u_in],
                           [inset_pt(uk, t1, depth) for uk in u_span]], "plain", "chassis", smooth=True, out_dir=out_dir)
                self.quad(inset_pt(w0, t0, depth), inset_pt(wu_a, wt_a, depth),
                          inset_pt(wu_a, wt_b, depth), inset_pt(w0, t1, depth),
                          "plain", "chassis", out_dir, smooth=True)
                self.quad(inset_pt(wu_b, wt_a, depth), inset_pt(w1, t0, depth),
                          inset_pt(w1, t1, depth), inset_pt(wu_b, wt_b, depth),
                          "plain", "chassis", out_dir, smooth=True)
                g_pts = [
                    [inset_pt(ui, wt_a + (wt_b - wt_a) * it / nt_w, depth) for it in range(nt_w + 1)]
                    for ui in u_in
                ]
            else:
                g_pts = [
                    [inset_pt(uk, t0 + (t1 - t0) * it / nt_w, depth) for it in range(nt_w + 1)]
                    for uk in u_span
                ]
            self.grid(g_pts, glass_mat, "interior", smooth=True, out_dir=out_dir)

            # Optional horizontal aluminum split-sash bar (e.g. school bus passenger windows!)
            if split_sash and lod <= 1:
                tm = t0 + (t1 - t0) * 0.56
                dt_s = (t1 - t0) * 0.035
                self.quad(
                    inset_pt(w0, tm - dt_s, depth * 0.55),
                    inset_pt(w1, tm - dt_s, depth * 0.55),
                    inset_pt(w1, tm + dt_s, depth * 0.55),
                    inset_pt(w0, tm + dt_s, depth * 0.55),
                    "plain", "chassis", out_dir, smooth=False,
                )

    def finish(self, origin_car: tuple[float, float, float] | None = None) -> bpy.types.Object:
        bmesh.ops.remove_doubles(self.bm, verts=self.bm.verts, dist=1e-5)
        if origin_car is not None:
            bmesh.ops.translate(self.bm, vec=-v_c2b(*origin_car), verts=self.bm.verts)
        mesh = bpy.data.meshes.new(self.name)
        self.bm.to_mesh(mesh)
        self.bm.free()
        for mname in self.mats:
            mat = bpy.data.materials.get(mname) or bpy.data.materials.new(mname)
            mesh.materials.append(mat)
        obj = bpy.data.objects.new(self.name, mesh)
        self.col.objects.link(obj)
        if origin_car is not None:
            obj.location = v_c2b(*origin_car)
        return obj


# =============================================================================
# WHEELS (KEEP GOOD TYRES & RIMS + ADD DOUBLE REAR WHEELS FOR SCHOOL BUS!)
# =============================================================================

def _add_single_tyre_and_rim(
    m: TrafficMesh,
    spec: CarSpec,
    hub: tuple[float, float, float],
    side: int,
    lod: int,
    x_shift: float = 0.0,
    with_rim: bool = True,
    deep_dish: bool = False,
) -> None:
    h = float(side)
    cx, cy, cz = hub[0] + h * x_shift, hub[1], hub[2]
    c_pos = (cx, cy, cz)
    r = spec.tyre_r
    rr = spec.rim_r
    hw = spec.tyre_w * 0.5

    if lod == 3:
        n_c = 5
        ring_in = [(cx - h * hw * 0.88, cy - r * math.cos(2 * math.pi * k / n_c), cz + r * math.sin(2 * math.pi * k / n_c)) for k in range(n_c)]
        ring_out = [(cx + h * hw * 0.88, cy - r * math.cos(2 * math.pi * k / n_c), cz + r * math.sin(2 * math.pi * k / n_c)) for k in range(n_c)]
        m.loft_rings([ring_in, ring_out], "tyre", "tyre", closed_ring=True, cap0=False, cap1=with_rim, smooth=True)
        return

    if lod == 2:
        n_c = 6
        prof = [(r * 0.84, -hw * 0.88), (r, -hw * 0.62), (r, hw * 0.62), (rr, hw * 0.84)]
        m.revolved([(rad, x * h) for rad, x in prof], c_pos, (1.0, 0.0, 0.0), "tyre", "tyre", sides=n_c, smooth=True, closed_profile=False)
        if with_rim:
            ring_rim = [(cx + h * hw * 0.82, cy - rr * math.cos(2 * math.pi * k / n_c), cz + rr * math.sin(2 * math.pi * k / n_c)) for k in range(n_c)]
            m.loft_rings([ring_rim, [(cx + h * hw * (0.28 if deep_dish else 0.72), cy, cz)] * n_c], "plain", "chrome", closed_ring=True, cap0=False, cap1=False, smooth=True)
        return

    if lod == 1:
        n_c = 7 if spec.school_bus else 8
        hw_eff = hw * (1.75 if (spec.dual_rear_wheels and deep_dish) else 1.0)
        tyre_prof = [(rr, -hw_eff * 0.78), (r, -hw_eff * 0.74), (r, hw * 0.74), (rr, hw * 0.80)]
        m.revolved([(rad, x * h) for rad, x in tyre_prof], c_pos, (1.0, 0.0, 0.0), "tyre", "tyre", sides=n_c, smooth=True, closed_profile=False)
        if not with_rim:
            return
        dish_in = hw * (-0.05 if deep_dish else 0.44)
        rim_prof = [(rr + 0.004, hw * 0.80), (rr - 0.020, dish_in)]
        m.revolved([(rad, x * h) for rad, x in rim_prof], c_pos, (1.0, 0.0, 0.0), "plain", "chrome", sides=n_c, smooth=True, closed_profile=False)
        back_ring = [(cx + h * dish_in, cy + (rr - 0.020) * math.cos(2 * math.pi * k / n_c), cz + (rr - 0.020) * math.sin(2 * math.pi * k / n_c)) for k in range(n_c)]
        hub_ring = [(cx + h * (dish_in + 0.14 * hw), cy + rr * 0.28 * math.cos(2 * math.pi * k / n_c), cz + rr * 0.28 * math.sin(2 * math.pi * k / n_c)) for k in range(n_c)]
        m.loft_rings([back_ring, hub_ring], "plain", "chassis", closed_ring=True, cap0=False, cap1=False, smooth=False)
        spokes = spec.rim_spokes
        for k in range(spokes):
            a = 2.0 * math.pi * k / spokes
            ca, sa = math.cos(a), math.sin(a)
            ty, tz = -sa, ca
            w0, w1 = rr * 0.13, rr * 0.10
            r0, r1 = rr * 0.20, rr - 0.014
            xf0 = dish_in + 0.20 * hw if deep_dish else hw * 0.64
            xf1 = dish_in + 0.36 * hw if deep_dish else hw * 0.78
            m.quad(
                (cx + h * xf0, cy + r0 * ca - w0 * ty, cz + r0 * sa - w0 * tz),
                (cx + h * xf0, cy + r0 * ca + w0 * ty, cz + r0 * sa + w0 * tz),
                (cx + h * xf1, cy + r1 * ca + w1 * ty, cz + r1 * sa + w1 * tz),
                (cx + h * xf1, cy + r1 * ca - w1 * ty, cz + r1 * sa - w1 * tz),
                "plain", "chrome", (h, 0.0, 0.0), smooth=True,
            )
        return

    # LOD0: tuned wheel segment counts so every vehicle stays comfortably <= 6000 tris!
    n_c = 8 if (spec.dual_rear_wheels and not with_rim) else (
        10 if spec.school_bus else (12 if spec.kind == "suv" else 14)
    )
    tyre_prof = [
        (rr - 0.008, -hw * 0.76),
        (rr + 0.025, -hw * 0.96),
        (r - 0.016, -hw * 0.92),
        (r, -hw * 0.58),
        (r, hw * 0.58),
        (r - 0.016, hw * 0.92),
        (rr + 0.025, hw * 0.96),
        (rr - 0.008, hw * 0.76),
    ]
    m.revolved([(rad, x * h) for rad, x in tyre_prof], c_pos, (1.0, 0.0, 0.0), "tyre", "tyre", sides=n_c, smooth=True, closed_profile=True)
    if not with_rim:
        return

    dish_in = hw * (-0.08 if deep_dish else 0.42)
    rim_prof = [(rr + 0.004, hw * 0.80), (rr - 0.014, hw * 0.83), (rr - 0.020, dish_in)]
    m.revolved([(rad, x * h) for rad, x in rim_prof], c_pos, (1.0, 0.0, 0.0), "plain", "chrome", sides=n_c, smooth=True, closed_profile=False)
    back_prof = [(rr - 0.020, dish_in - hw * 0.14), (0.015, dish_in - hw * 0.10)]
    m.revolved([(rad, x * h) for rad, x in back_prof], c_pos, (1.0, 0.0, 0.0), "plain", "chassis", sides=8, smooth=False, closed_profile=False)

    spokes = spec.rim_spokes
    hub_r = rr * 0.32
    xf_in = (dish_in + hw * 0.16) if deep_dish else (hw * 0.62)
    xf_out = (dish_in + hw * 0.28) if deep_dish else (hw * 0.74)
    xb = dish_in
    for k in range(spokes):
        a = 2.0 * math.pi * k / spokes
        ca, sa = math.cos(a), math.sin(a)
        ty, tz = -sa, ca
        wf = rr * 0.115
        wb = wf * 0.74
        r0 = hub_r * 0.84
        r1 = rr - 0.014
        ring0 = [
            (cx + h * xf_in, cy + r0 * ca - wf * ty, cz + r0 * sa - wf * tz),
            (cx + h * xf_in, cy + r0 * ca + wf * ty, cz + r0 * sa + wf * tz),
            (cx + h * xb,    cy + r0 * ca + wb * ty, cz + r0 * sa + wb * tz),
            (cx + h * xb,    cy + r0 * ca - wb * ty, cz + r0 * sa - wb * tz),
        ]
        ring1 = [
            (cx + h * xf_out, cy + r1 * ca - wf * 0.78 * ty, cz + r1 * sa - wf * 0.78 * tz),
            (cx + h * xf_out, cy + r1 * ca + wf * 0.78 * ty, cz + r1 * sa + wf * 0.78 * tz),
            (cx + h * xb,     cy + r1 * ca + wb * 0.80 * ty, cz + r1 * sa + wb * 0.80 * tz),
            (cx + h * xb,     cy + r1 * ca - wb * 0.80 * ty, cz + r1 * sa - wb * 0.80 * tz),
        ]
        m.loft_rings([ring0, ring1], "plain", "chrome", closed_ring=True, cap0=False, cap1=False, smooth=True)

    cap_prof = [(hub_r, xf_in - hw * 0.04), (hub_r * 0.82, xf_in + hw * 0.12), (0.005, xf_in + hw * 0.14)]
    m.revolved([(rad, x * h) for rad, x in cap_prof], c_pos, (1.0, 0.0, 0.0), "plain", "chrome", sides=8, smooth=True, closed_profile=False)


def _build_wheel(
    spec: CarSpec,
    name: str,
    hub: tuple[float, float, float],
    side: int,
    lod: int,
    col: bpy.types.Collection,
) -> bpy.types.Object:
    m = TrafficMesh(name, col)
    is_dual = spec.dual_rear_wheels and name in ("wheel_rl", "wheel_rr")
    if is_dual and lod == 0:
        # Outer tyre + deep-dished heavy commercial steel rim + inner twin tyre!
        _add_single_tyre_and_rim(m, spec, hub, side, lod, x_shift=0.0, with_rim=True, deep_dish=True)
        _add_single_tyre_and_rim(m, spec, hub, side, lod, x_shift=-(spec.tyre_w + 0.045), with_rim=False, deep_dish=False)
    elif is_dual and lod <= 2:
        # Wide dual-width barrel on LOD1 & LOD2 (matches twin rear footprint cleanly within budget!)
        _add_single_tyre_and_rim(m, spec, hub, side, lod, x_shift=0.0, with_rim=True, deep_dish=True)
    else:
        _add_single_tyre_and_rim(m, spec, hub, side, lod, x_shift=0.0, with_rim=True, deep_dish=False)
    return m.finish(origin_car=hub)


# =============================================================================
# SHARED CLOSED-SHELL LOWER FLANK + WHEEL WELL + DOOR GAP BUILDER
# =============================================================================

def _build_flank_span(
    m: TrafficMesh,
    spec: CarSpec,
    z_start: float,
    z_end: float,
    axles: Sequence[float],
    lod: int,
    rocker_y: float | None = None,
    with_arches: bool = True,
    y_top_override: Callable[[float], float] | None = None,
) -> tuple[float, float]:
    """Build smooth left & right lower body flanks between `z_start` and `z_end` with wheel arches
    cut cleanly into the shell, rolled arch lips, and closed dark wheelhouse tubs.
    Returns `(arch_r_hi, arch_f_lo)` for cladding/running-board spans.
    """
    ry = spec.rocker_y if rocker_y is None else rocker_y
    ny_flank = (4 if spec.school_bus else 6) if lod == 0 else (2 if lod == 1 else 1)
    n_arc = (8 if spec.school_bus else 10) if lod == 0 else (4 if lod == 1 else 2)
    nz_seg = (2 if spec.school_bus else 4) if lod == 0 else 1

    ar = spec.arch_r
    # Exact semicircular arch opening spanning [az - ar, az + ar] above arch_cy,
    # dropping cleanly straight down to rocker_y at az +/- ar (ZERO triangular notch!).
    z_pts_meta: list[tuple[float, float]] = [(z_start, ry)]  # (z, y_lo)

    def add_lin(a: float, b: float, n: int) -> None:
        if b <= a + 0.015:
            return
        for k in range(1, n + 1):
            z_pts_meta.append((a + (b - a) * k / n, ry))

    sorted_axles = sorted([az for az in axles if z_start + 0.05 < az < z_end - 0.05]) if with_arches else []
    cur_z = z_start
    for az in sorted_axles:
        a_lo = max(cur_z + 0.02, az - ar)
        a_hi = min(z_end - 0.02, az + ar)
        seams = [sz for sz in spec.door_seams_z if cur_z + 0.05 < sz < a_lo - 0.05] if lod == 0 else []
        for sz in sorted(seams):
            add_lin(cur_z, sz, max(1, nz_seg // 2))
            cur_z = sz
        add_lin(cur_z, a_lo, max(1, nz_seg // 2))
        # Upper semicircle around wheel opening (ang from pi -> 0), anchoring k=0 and k=n_arc
        # cleanly at rocker_y so z increases strictly monotonically with ZERO vertical normal crease!
        for k in range(n_arc + 1):
            ang = math.pi * (1.0 - k / n_arc)
            za = clamp(az + ar * math.cos(ang), a_lo, a_hi)
            ya = ry if k in (0, n_arc) else max(ry, spec.arch_cy + ar * math.sin(ang))
            z_pts_meta.append((za, ya))
        cur_z = a_hi

    seams_tail = [sz for sz in spec.door_seams_z if cur_z + 0.05 < sz < z_end - 0.05] if lod == 0 else []
    for sz in sorted(seams_tail):
        add_lin(cur_z, sz, max(1, nz_seg // 2))
        cur_z = sz
    add_lin(cur_z, z_end, max(1, nz_seg // 2))

    # Keep stations strictly increasing in z so smooth flank shading has zero degenerate vertical folds.
    clean_meta = [z_pts_meta[0]]
    for zm, ym in z_pts_meta[1:]:
        pz, _ = clean_meta[-1]
        if zm > pz + 0.008:
            clean_meta.append((zm, ym))
    if abs(clean_meta[-1][0] - z_end) > 0.004:
        clean_meta.append((z_end, ry))
    else:
        clean_meta[-1] = (z_end, clean_meta[-1][1])

    # Denser vertical samples near sill bevel & upper shoulder bevel for silky 3-6 cm highlights!
    if ny_flank == 6:
        y_fracs = [0.0, 0.12, 0.36, 0.64, 0.84, 0.94, 1.0]
    elif ny_flank == 4:
        y_fracs = [0.0, 0.20, 0.60, 0.90, 1.0]
    elif ny_flank == 2:
        y_fracs = [0.0, 0.82, 1.0]
    else:
        y_fracs = [0.0, 1.0]

    for h in (-1.0, 1.0):
        flank_pts: list[list[tuple[float, float, float]]] = []
        for z, y_lo_raw in clean_meta:
            y_top = y_top_override(z) if y_top_override is not None else spec.belt_y(z)
            y_lo = min(y_lo_raw, y_top - 0.06)
            row = []
            for f in y_fracs:
                y = y_lo + (y_top - y_lo) * f
                x = spec.flank_x(y, z, with_flare=(lod <= 1))
                if f == 0.0 and y_lo <= ry + 0.008:
                    x -= 0.020
                row.append((h * x, y, z))
            flank_pts.append(row)
        m.grid(flank_pts, "skin", "paint", smooth=True, out_dir=(h, 0.0, 0.0))

        # Deep dark wheelhouse tubs + inner backing walls + dark arch lip rim (LOD0 & LOD1)
        if lod <= 1:
            for az in sorted_axles:
                in_x = max(0.32, spec.half_track - (spec.tyre_w * 1.95 if (spec.dual_rear_wheels and az < 0) else spec.tyre_w * 0.82))
                well_pts: list[list[tuple[float, float, float]]] = []
                # Sweep from rocker_y up to semicircle and back down to rocker_y!
                arch_ring_zy = [(az - (ar - 0.005), ry)]
                for k in range(n_arc + 1):
                    ang = math.pi * k / n_arc
                    arch_ring_zy.append((az - (ar - 0.005) * math.cos(ang), max(ry, spec.arch_cy + (ar - 0.005) * math.sin(ang))))
                arch_ring_zy.append((az + (ar - 0.005), ry))
                for x_mode in (0, 1):
                    row = []
                    for z, y in arch_ring_zy:
                        x = in_x if x_mode == 0 else (spec.flank_x(y, z, with_flare=True) - 0.006)
                        row.append((h * x, y, z))
                    well_pts.append(row)
                m.grid(well_pts, "plain", "chassis", smooth=True, out_hint=(h * spec.half_track, spec.arch_cy - 0.14, az))
                if lod == 0:
                    fan = [[(h * in_x, spec.arch_cy, az) for _ in range(len(arch_ring_zy))], well_pts[0]]
                    m.grid(fan, "plain", "chassis", smooth=False, out_dir=(h, 0.0, 0.0))
                    # Dark plastic wheel-arch surround moulding on SUV / estate / van / bus
                    if spec.cladding_y > ry + 0.04 or spec.school_bus:
                        rim_pts = [[], []]
                        for k in range(n_arc + 1):
                            ang = math.pi * k / n_arc
                            y0 = max(ry, spec.arch_cy + (ar - 0.003) * math.sin(ang))
                            z0 = az - (ar - 0.003) * math.cos(ang)
                            y1 = max(ry, spec.arch_cy + (ar + 0.045) * math.sin(ang))
                            z1 = az - (ar + 0.045) * math.cos(ang)
                            rim_pts[0].append((h * (spec.flank_x(y0, z0, with_flare=True) + 0.006), y0, z0))
                            rim_pts[1].append((h * (spec.flank_x(y1, z1, with_flare=True) + 0.005), y1, z1))
                        m.grid(rim_pts, "plain", "plastic_trim", smooth=True, out_dir=(h, 0.15, 0.0))

    # Closed underbody floor pan
    m.quad(
        (-spec.half_w * 0.86, ry + 0.015, z_start + 0.06),
        ( spec.half_w * 0.86, ry + 0.015, z_start + 0.06),
        ( spec.half_w * 0.86, ry + 0.015, z_end - 0.06),
        (-spec.half_w * 0.86, ry + 0.015, z_end - 0.06),
        "plain", "chassis", (0.0, -1.0, 0.0),
    )

    arch_r_hi = (spec.axle_r + ar + 0.02) if (spec.axle_r in sorted_axles) else z_start
    arch_f_lo = (spec.axle_f - ar - 0.02) if (spec.axle_f in sorted_axles) else z_end
    return arch_r_hi, arch_f_lo


def _add_door_gaps_and_handles(m: TrafficMesh, spec: CarSpec, lod: int) -> None:
    """Crisp dark recessed door shut lines (vertical seams + lower sill door gap) and sculpted
    door handles sitting inside dark recessed finger cups."""
    if lod > 0:
        return
    y_fracs = [0.0, 0.15, 0.40, 0.68, 0.88, 1.0]
    for h in (-1.0, 1.0):
        # Vertical door shut lines following exact flank curve
        seams = list(spec.door_seams_z)
        for sz in seams:
            # On van, sliding door rear seam (-0.92) is ONLY on right side (+X)!
            if spec.panel_van and h < 0 and sz < 0.0:
                continue
            # On school bus, folding entry door is ONLY on right side (+X)!
            if spec.school_bus and h < 0:
                continue
            y_top = spec.belt_y(sz) - 0.012
            y_lo = spec.rocker_y + 0.025
            for az in (spec.axle_r, spec.axle_f):
                dz_a = abs(sz - az)
                if dz_a < spec.arch_r + 0.03:
                    y_a = spec.arch_cy + math.sqrt(max(0.0, (spec.arch_r + 0.03) ** 2 - dz_a * dz_a))
                    y_lo = max(y_lo, y_a)
            if y_top <= y_lo + 0.08:
                continue
            seam_pts = []
            for dz in (-0.0045, 0.0045):
                row = []
                for f in y_fracs:
                    y = y_lo + (y_top - y_lo) * f
                    x = spec.flank_x(y, sz + dz, with_flare=False) + 0.006
                    row.append((h * x, y, sz + dz))
                seam_pts.append(row)
            m.grid(seam_pts, "plain", "chassis", smooth=False, out_dir=(h, 0.0, 0.0))

        # Horizontal lower door-bottom shut line spanning strictly between the wheel arches!
        side_seams = [sz for sz in seams if not (spec.panel_van and h < 0 and sz < 0.0) and not (spec.school_bus and h < 0)]
        if len(side_seams) >= 2:
            z0 = max(min(side_seams), spec.axle_r + spec.arch_r + 0.04)
            z1 = min(max(side_seams), spec.axle_f - spec.arch_r - 0.04)
            if z1 > z0 + 0.25:
                y_bot = spec.rocker_y + (0.09 if spec.cladding_y == 0 else (spec.cladding_y - spec.rocker_y) + 0.015)
                h_pts = []
                for iz in range(5):
                    z = z0 + (z1 - z0) * iz / 4.0
                    row = []
                    for dy in (-0.004, 0.004):
                        x = spec.flank_x(y_bot + dy, z, with_flare=False) + 0.006
                        row.append((h * x, y_bot + dy, z))
                    h_pts.append(row)
                m.grid(h_pts, "plain", "chassis", smooth=False, out_dir=(h, 0.0, 0.0))

        # Sculpted door handles in dark recessed finger cups!
        for hz in spec.handle_z:
            if spec.panel_van and h < 0 and hz < 0.0:
                continue
            if spec.school_bus and h < 0:
                continue
            hx = spec.flank_x(spec.handle_y, hz, with_flare=False)
            # Dark finger recess pocket
            m.box((h * (hx + 0.003), spec.handle_y, hz), (0.010, 0.052, 0.135), "plain", "chassis")
            # Sculpted pull bar standing slightly proud
            h_tile = "chrome" if spec.bumper_style == "chrome" else ("paint" if spec.bumper_style == "painted" else "plastic_trim")
            h_mat = "skin" if h_tile == "paint" else "plain"
            m.box((h * (hx + 0.018), spec.handle_y + 0.004, hz), (0.018, 0.024, 0.145), h_mat, h_tile, bevel=0.005)


# =============================================================================
# VEHICLE-SPECIFIC FACES, BACKS & BUMPERS (EACH KIND HAS ITS OWN IDENTITY!)
# =============================================================================

def _add_bumper_with_gap(
    m: TrafficMesh,
    y_bot: float,
    y_top: float,
    half_w: float,
    plan_fn: Callable[[float], float],
    sgn: float,
    mat: str,
    tile: str,
    lod: int,
    protrude: float = 0.075,
    top_pad: bool = False,
    skid_plate: bool = False,
    fog_lamps: bool = False,
    step_cutout: bool = False,
) -> None:
    """Sculpted curved wrap-around bumper with a crisp recessed shadow channel above it."""
    nx = 8 if lod == 0 else (3 if lod == 1 else 2)
    y_c = 0.5 * (y_bot + y_top)
    hh = 0.5 * (y_top - y_bot)
    # Recessed dark shadow groove directly above bumper top so bumper never merges flat into nose/tail!
    if lod == 0:
        g_pts = [[], []]
        for ix in range(nx + 1):
            u = -1.0 + 2.0 * ix / nx
            x = u * (half_w * 0.96)
            zp = plan_fn(x)
            g_pts[0].append((x, y_top - 0.004, zp - sgn * 0.008))
            g_pts[1].append((x, y_top + 0.024, zp - sgn * 0.008))
        m.grid(g_pts, "plain", "chassis", smooth=False, out_dir=(0.0, 0.0, sgn))

    rings = []
    if lod == 0:
        prof = [
            (-hh, -0.055),
            (-hh * 0.80, protrude * 0.78),
            (-hh * 0.30, protrude),
            ( hh * 0.62, protrude * 0.96),
            ( hh, protrude * 0.40),
            ( hh, -0.050),
        ]
    elif lod == 1:
        prof = [(-hh, -0.04), (-hh * 0.55, protrude), (hh * 0.75, protrude * 0.94), (hh, -0.04)]
    else:
        prof = [(-hh, protrude * 0.85), (hh * 0.80, protrude * 0.90), (hh, -0.03)]
    for ix in range(nx + 1):
        u = -1.0 + 2.0 * ix / nx
        x = u * half_w
        zp = plan_fn(x)
        step_in = (-0.032 * (1.0 - smoothstep(0.24, 0.34, abs(u)))) if (step_cutout and lod == 0) else 0.0
        rings.append([(x, y_c + dy, zp + sgn * (dz + step_in)) for dy, dz in prof])
    m.loft_rings(rings, mat, tile, closed_ring=(lod <= 1), cap0=(lod == 0), cap1=(lod == 0), smooth=True)

    # Molded black top step pad on chrome/rugged bumpers (LOD0)
    if top_pad and lod == 0:
        p_rings = []
        for ix in range(nx + 1):
            u = -1.0 + 2.0 * ix / nx
            x = u * (half_w * 0.92)
            zp = plan_fn(x)
            p_rings.append([
                (x, y_top - 0.004, zp + sgn * (protrude * 0.88)),
                (x, y_top + 0.014, zp + sgn * (protrude * 0.74)),
                (x, y_top + 0.014, zp - sgn * 0.030),
                (x, y_top - 0.004, zp - sgn * 0.030),
            ])
        m.loft_rings(p_rings, "plain", "plastic_trim", closed_ring=True, cap0=True, cap1=True, smooth=True)

    # Lower silver off-road skid plate (SUV front)
    if skid_plate and lod <= 1:
        z0 = plan_fn(0.0) + sgn * (protrude * 0.85)
        m.box((0.0, y_bot + hh * 0.40, z0), (half_w * 0.88, hh * 0.70, 0.032), "plain", "chrome", bevel=0.006 if lod == 0 else 0.0)

    # Recessed fog lamp pods in front bumper corners (LOD0)
    if fog_lamps and lod == 0:
        for h in (-1.0, 1.0):
            xf = h * half_w * 0.72
            zf = plan_fn(xf) + sgn * (protrude * 0.94)
            m.box((xf, y_c + 0.01, zf - sgn * 0.006), (0.15, 0.085, 0.030), "plain", "chassis", bevel=0.008)
            m.box((xf, y_c + 0.01, zf + sgn * 0.008), (0.095, 0.052, 0.014), "light_white", "headlamp", bevel=0.004)


def _add_recessed_grille(
    m: TrafficMesh,
    spec: CarSpec,
    x_hw: float,
    y0: float,
    y1: float,
    plan_fn: Callable[[float], float],
    lod: int,
    style: str,
) -> None:
    """True 4-5 cm deep recessed radiator grille with surround bezel, dark core, and kind-specific bars/slats."""
    ym = 0.5 * (y0 + y1)
    gh = y1 - y0
    if gh < 0.06:
        return
    z_front = plan_fn(0.0) + 0.022
    z_deep = z_front - 0.048
    n_x = 4 if lod == 0 else 2

    # 1. Deep dark radiator mesh core recessed 4.8 cm inside the nose!
    core_pts = []
    for ix in range(n_x + 1):
        u = -1.0 + 2.0 * ix / n_x
        x = u * (x_hw * 0.94)
        zc = plan_fn(x) - 0.026
        core_pts.append([(x, y0 + 0.012, zc), (x, y1 - 0.012, zc)])
    m.grid(core_pts, "plain", "grille", smooth=False, out_dir=(0.0, 0.0, 1.0))

    # 2. 3D bevelled grille surround frame enclosing the recessed cavity (LOD0 only; LOD1/2 stay lean!)
    s_tile = "chrome" if style in ("pickup", "saloon", "estate") else "plastic_trim"
    if lod == 0:
        frame_rings = []
        # Outer bevelled ring -> inner cavity depth ring (8-point octagon for automotive trapezoid/hex!)
        cham = 0.055 if style in ("estate", "saloon", "van") else 0.025
        pts_2d = [
            (-x_hw + cham, y0), (x_hw - cham, y0),
            (x_hw, y0 + cham), (x_hw, y1 - cham),
            (x_hw - cham, y1), (-x_hw + cham, y1),
            (-x_hw, y1 - cham), (-x_hw, y0 + cham),
        ]
        r_out, r_lip, r_in, r_deep = [], [], [], []
        for px, py in pts_2d:
            zp = plan_fn(px)
            r_out.append((px * 1.04, ym + (py - ym) * 1.06, zp - 0.008))
            r_lip.append((px * 1.02, ym + (py - ym) * 1.02, zp + 0.026))
            r_in.append((px * 0.94, ym + (py - ym) * 0.91, zp + 0.022))
            r_deep.append((px * 0.92, ym + (py - ym) * 0.89, zp - 0.028))
        m.loft_rings([r_out, r_lip, r_in, r_deep], "plain", s_tile, closed_ring=True, cap0=False, cap1=False, smooth=True)

    # 3. Vehicle-specific grille bars/louvres sitting cleanly inside the recessed pocket!
    if lod == 0:
        if style == "saloon":
            # 3 slim sleek horizontal slats + dark lower bumper mouth
            for frac in (0.28, 0.52, 0.76):
                yb = y0 + gh * frac
                m.box((0.0, yb, plan_fn(0.0) + 0.008), (x_hw * 1.82, 0.014, 0.022), "plain", "chrome", bevel=0.003)
        elif style == "estate":
            # Bold single chrome wing bar across hexagonal recessed mesh
            m.box((0.0, ym, plan_fn(0.0) + 0.014), (x_hw * 1.80, 0.028, 0.024), "plain", "chrome", bevel=0.005)
            m.box((0.0, ym, plan_fn(0.0) + 0.020), (0.12, 0.060, 0.016), "plain", "plastic_trim", bevel=0.004)
        elif style == "suv":
            # Rugged 5-slot vertical off-road grille bars!
            for k in range(5):
                xv = -x_hw * 0.74 + x_hw * 1.48 * k / 4.0
                m.box((xv, ym, plan_fn(xv) + 0.012), (0.042, gh * 0.88, 0.036), "plain", "plastic_trim", bevel=0.006)
        elif style == "pickup":
            # Classic bold twin horizontal chrome truck bars + vertical backing ribs
            for frac in (0.34, 0.66):
                yb = y0 + gh * frac
                m.box((0.0, yb, plan_fn(0.0) + 0.014), (x_hw * 1.84, 0.030, 0.028), "plain", "chrome", bevel=0.005)
            for xv in (-x_hw * 0.45, 0.0, x_hw * 0.45):
                m.box((xv, ym, plan_fn(xv) - 0.006), (0.020, gh * 0.86, 0.024), "plain", "chassis")
        elif style == "van":
            # 3 heavy stepped commercial dark slats
            for frac in (0.24, 0.50, 0.76):
                yb = y0 + gh * frac
                m.box((0.0, yb, plan_fn(0.0) + 0.010), (x_hw * 1.84, 0.024, 0.030), "plain", "plastic_trim", bevel=0.004)
        elif style == "bus":
            # Tall commercial vertical bus radiator bars!
            for k in range(7):
                xv = -x_hw * 0.80 + x_hw * 1.60 * k / 6.0
                m.box((xv, ym, plan_fn(xv) + 0.006), (0.026, gh * 0.88, 0.030), "plain", "chrome", bevel=0.004)
            m.box((0.0, ym, plan_fn(0.0) + 0.014), (x_hw * 1.82, 0.028, 0.026), "plain", "chassis")


def _add_sculpted_headlamps(
    m: TrafficMesh,
    spec: CarSpec,
    x_in: float,
    x_out: float,
    y0: float,
    y1: float,
    plan_fn: Callable[[float], float],
    lod: int,
    stacked: bool = False,
    round_pod: bool = False,
    swept: bool = False,
) -> None:
    """3D recessed headlamp housings with dark bezel, distinct projector/amber elements, and clear outer lens."""
    ym = 0.5 * (y0 + y1)
    hh = y1 - y0
    for h in (-1.0, 1.0):
        if round_pod:
            # Classic school bus fender-mounted round headlamp in black bezel + amber turn signal beside it
            xc = h * (0.5 * (x_in + x_out))
            zc = plan_fn(xc) + 0.015
            rad = min(hh * 0.44, 0.105)
            if lod == 2:
                m.quad((xc - rad, ym - rad, zc + 0.01), (xc + rad, ym - rad, zc + 0.01),
                       (xc + rad, ym + rad, zc + 0.01), (xc - rad, ym + rad, zc + 0.01),
                       "light_white", "headlamp", (0.0, 0.0, 1.0))
                continue
            m.box((xc, ym, zc - 0.010), (rad * 2.5, rad * 2.4, 0.045), "plain", "plastic_trim", bevel=0.012 if lod == 0 else 0.0)
            m.revolved([(0.005, -0.018), (rad * 0.78, -0.012), (rad, 0.014)], (xc, ym, zc), (0.0, 0.0, 1.0),
                       "light_white", "headlamp", sides=12 if lod == 0 else 6, closed_profile=False)
            xa = h * (abs(xc) + rad * 1.35)
            m.box((xa, ym, zc - 0.006), (0.085, 0.085, 0.032), "light_green", "taillamp", bevel=0.008 if lod == 0 else 0.0)
            continue

        z_in = plan_fn(x_in) + 0.022
        z_out = plan_fn(x_out) + 0.014
        # Swept-back outer top corner on saloon / estate / van
        y1_out = y1 + (0.035 if swept else 0.0)
        y0_out = y0 + (0.020 if swept else 0.0)

        # Dark recessed housing bucket + perimeter bezel frame (LOD0 only; LOD1/2 stay lean!)
        if lod == 0:
            depth = 0.038
            p_out = [
                (h * x_in, y0, z_in), (h * x_out, y0_out, z_out),
                (h * x_out, y1_out, z_out), (h * x_in, y1, z_in),
            ]
            p_in = [(p[0], p[1], p[2] - depth) for p in p_out]
            # Perimeter bezel walls around pocket
            m.loft_rings([p_out, p_in], "plain", "chassis", closed_ring=True, cap0=False, cap1=False, smooth=False)
            # Dark backing plate
            m.quad(p_in[0], p_in[1], p_in[2], p_in[3], "plain", "chassis", (h * 0.2, 0.0, 1.0))

        # Reflector chambers sitting cleanly inside the housing (1.4 cm behind outer lens!)
        z_ref_in = z_in - 0.012
        z_ref_out = z_out - 0.012
        if stacked:
            # Work pickup / van: upper main white beam + lower horizontal amber turn bar!
            ys = y0 + hh * 0.30
            ys_o = y0_out + (y1_out - y0_out) * 0.30
            m.quad((h * x_in, ys, z_ref_in), (h * x_out, ys_o, z_ref_out),
                   (h * x_out, y1_out, z_ref_out), (h * x_in, y1, z_ref_in),
                   "light_white", "headlamp", (h * 0.2, 0.0, 1.0))
            m.quad((h * x_in, y0, z_ref_in), (h * x_out, y0_out, z_ref_out),
                   (h * x_out, ys_o, z_ref_out), (h * x_in, ys, z_ref_in),
                   "light_green", "taillamp", (h * 0.2, 0.0, 1.0))
        else:
            # Saloon / estate / SUV: inner 72% white projector beam + outer 28% amber turn chamber!
            xm = x_in + (x_out - x_in) * 0.72
            zm = z_ref_in + (z_ref_out - z_ref_in) * 0.72
            y0m = y0 + (y0_out - y0) * 0.72
            y1m = y1 + (y1_out - y1) * 0.72
            m.quad((h * x_in, y0, z_ref_in), (h * xm, y0m, zm),
                   (h * xm, y1m, zm), (h * x_in, y1, z_ref_in),
                   "light_white", "headlamp", (h * 0.2, 0.0, 1.0))
            m.quad((h * xm, y0m, zm), (h * x_out, y0_out, z_ref_out),
                   (h * x_out, y1_out, z_ref_out), (h * xm, y1m, zm),
                   "light_green", "taillamp", (h * 0.35, 0.0, 1.0))

        # Clear outer polycarbonate lens flush with front fascia (LOD0 & LOD1)
        if lod <= 1:
            m.quad((h * (x_in - 0.008), y0 - 0.004, z_in + 0.008),
                   (h * (x_out + 0.008), y0_out - 0.004, z_out + 0.008),
                   (h * (x_out + 0.008), y1_out + 0.004, z_out + 0.008),
                   (h * (x_in - 0.008), y1 + 0.004, z_in + 0.008),
                   "hud_glass", "headlamp", (h * 0.25, 0.0, 1.0))


def _add_sculpted_taillamps(
    m: TrafficMesh,
    spec: CarSpec,
    x_in: float,
    x_out: float,
    y0: float,
    y1: float,
    plan_fn: Callable[[float], float],
    lod: int,
    vertical: bool = False,
) -> None:
    """3D recessed taillamp housings with dark gasket surround, ruby-red brake/tail, amber turn, and clear cover."""
    hh = y1 - y0
    for h in (-1.0, 1.0):
        z_in = plan_fn(x_in) - 0.018
        z_out = plan_fn(x_out) - 0.012
        if lod == 0:
            depth = 0.030
            p_out = [
                (h * x_out, y0, z_out), (h * x_in, y0, z_in),
                (h * x_in, y1, z_in), (h * x_out, y1, z_out),
            ]
            p_in = [(p[0], p[1], p[2] + depth) for p in p_out]
            m.loft_rings([p_out, p_in], "plain", "chassis", closed_ring=True, cap0=False, cap1=False, smooth=False)

        zr_in, zr_out = z_in + 0.008, z_out + 0.008
        if vertical:
            # Tall vertical truck / van / SUV corner lamp: top 55% red, mid 25% amber, bottom 20% red
            ym1 = y0 + hh * 0.24
            ym2 = y0 + hh * 0.50
            m.quad((h * x_out, ym2, zr_out), (h * x_in, ym2, zr_in),
                   (h * x_in, y1, zr_in), (h * x_out, y1, zr_out),
                   "light_red", "taillamp", (h * 0.2, 0.0, -1.0))
            m.quad((h * x_out, ym1, zr_out), (h * x_in, ym1, zr_in),
                   (h * x_in, ym2, zr_in), (h * x_out, ym2, zr_out),
                   "light_green", "taillamp", (h * 0.2, 0.0, -1.0))
            m.quad((h * x_out, y0, zr_out), (h * x_in, y0, zr_in),
                   (h * x_in, ym1, zr_in), (h * x_out, ym1, zr_out),
                   "light_red", "taillamp", (h * 0.2, 0.0, -1.0))
        else:
            # Wide horizontal saloon / estate wrap-around lamp: upper 66% ruby red + lower 34% amber
            ys = y0 + hh * 0.34
            m.quad((h * x_out, ys, zr_out), (h * x_in, ys, zr_in),
                   (h * x_in, y1, zr_in), (h * x_out, y1, zr_out),
                   "light_red", "taillamp", (h * 0.2, 0.0, -1.0))
            m.quad((h * x_out, y0, zr_out), (h * x_in, y0, zr_in),
                   (h * x_in, ys, zr_in), (h * x_out, ys, zr_out),
                   "light_green", "taillamp", (h * 0.2, 0.0, -1.0))

        if lod <= 1:
            m.quad((h * (x_out + 0.006), y0 - 0.004, z_out - 0.008),
                   (h * (x_in - 0.006), y0 - 0.004, z_in - 0.008),
                   (h * (x_in - 0.006), y1 + 0.004, z_in - 0.008),
                   (h * (x_out + 0.006), y1 + 0.004, z_out - 0.008),
                   "hud_glass", "taillamp", (h * 0.2, 0.0, -1.0))


def _add_plate_pocket(
    m: TrafficMesh,
    spec: CarSpec,
    y_c: float,
    z_surf: float,
    sgn: float,
    lod: int,
) -> None:
    """Alaska number plate sitting inside a subtle dark recessed licence-plate pocket."""
    if lod > 1:
        return
    pw, ph = 0.155, 0.078
    plate_tile = f"plate_{spec.plate_slot}"
    if lod == 0:
        m.box((0.0, y_c, z_surf - sgn * 0.004), (pw * 2.25, ph * 2.25, 0.016), "plain", "chassis")
    zp = z_surf + sgn * 0.008
    if sgn > 0:
        m.quad((-pw, y_c - ph, zp), (pw, y_c - ph, zp), (pw, y_c + ph, zp), (-pw, y_c + ph, zp),
               "plain", plate_tile, (0.0, 0.0, 1.0), flip_u=True)
    else:
        m.quad((pw, y_c - ph, zp), (-pw, y_c - ph, zp), (-pw, y_c + ph, zp), (pw, y_c + ph, zp),
               "plain", plate_tile, (0.0, 0.0, -1.0), flip_u=True)


def _add_closed_roof(m: TrafficMesh, spec: CarSpec, lod: int) -> None:
    """Crowned body-colour (`skin`) roof with smooth 4-6 cm rounded shoulders joining side/front/rear greenhouse watertight!"""
    nx = 8 if lod == 0 else (2 if lod == 1 else 2)
    nz = 6 if lod == 0 else (2 if lod == 1 else 1)
    roof_pts: list[list[tuple[float, float, float]]] = []
    for iz in range(nz + 1):
        fz = iz / nz
        row = []
        for ix in range(nx + 1):
            # Cluster outer samples near u = +/-1 for crisp 4-6 cm rounded roof shoulders!
            u_lin = -1.0 + 2.0 * ix / nx
            u = math.copysign(abs(u_lin) ** 0.85, u_lin) if nx >= 4 else u_lin
            z_rear = spec.gh_rear_top_z_at(u)
            z_front = spec.gh_front_top_z(u)
            z = z_rear + (z_front - z_rear) * fz
            rw = spec.roof_half_w(z)
            x = u * rw
            row.append((x, spec.roof_y(x, z), z))
        roof_pts.append(row)
    m.grid(roof_pts, "skin", "paint", smooth=True, out_dir=(0.0, 1.0, 0.0))


def _add_mirrors_and_wipers(m: TrafficMesh, spec: CarSpec, lod: int) -> None:
    if lod <= 1:
        mz = spec.hood_rear_z - (0.34 if not spec.school_bus else 0.30)
        my = spec.waist_y + (0.08 if not spec.school_bus else 0.14)
        for h in (-1.0, 1.0):
            mx0 = spec.flank_x(spec.waist_y, min(mz, spec.hood_rear_z - 0.05), with_flare=False)
            mx = mx0 + (0.14 if not spec.school_bus else 0.25)
            m_tile = "paint" if spec.bumper_style == "painted" else "plastic_trim"
            m_mat = "skin" if spec.bumper_style == "painted" else "plain"
            m.box((h * (mx0 + 0.05), my - 0.025, mz), (0.11, 0.032, 0.042), "plain", "plastic_trim")
            m.box((h * mx, my + 0.02, mz),
                  (0.145 if not spec.school_bus else 0.11, 0.095 if not spec.school_bus else 0.32, 0.072),
                  m_mat, m_tile, bevel=0.014 if lod == 0 else 0.0)
            m.quad((h * (mx + 0.045), my - 0.02, mz - 0.038), (h * (mx - 0.045), my - 0.02, mz - 0.038),
                   (h * (mx - 0.045), my + 0.06, mz - 0.038), (h * (mx + 0.045), my + 0.06, mz - 0.038),
                   "visor", "chrome", (0.0, 0.0, -1.0))
    if lod == 0:
        for u0, u1 in ((-0.74, -0.06), (0.04, 0.72)):
            p0 = spec.windscreen_pt(u0, 0.10)
            p1 = spec.windscreen_pt(u1, 0.13)
            pm = spec.windscreen_pt(0.5 * (u0 + u1), 0.115)
            pivot = spec.windscreen_pt(u0 + 0.32, 0.03)
            m.tube([(pivot[0], pivot[1] + 0.008, pivot[2] + 0.018), (pm[0], pm[1] + 0.010, pm[2] + 0.022)], 0.008, "plain", "chassis", sides=5)
            m.tube([(p0[0], p0[1] + 0.006, p0[2] + 0.016), (p1[0], p1[1] + 0.006, p1[2] + 0.016)], 0.009, "plain", "chassis", sides=5)


def _add_interior_cabin(m: TrafficMesh, spec: CarSpec, lod: int) -> None:
    """Interior dashboard, steering wheel, seats, headrests, floor, and rear bulkhead visible through dark glass."""
    if lod > 1:
        return
    in_w = (spec.half_w - 0.18) * 2.0
    dash_z = spec.hood_rear_z - 0.24
    dash_y = spec.waist_y - 0.04
    m.box((0.0, dash_y - 0.08, dash_z), (in_w * 0.92, 0.26, 0.38), "plain", "interior", bevel=0.022 if lod == 0 else 0.0)
    if lod == 1:
        # Lean cabin floor & front seats on LOD1 (driver & passenger nodes sit cleanly on top!)
        z_back = spec.cab_rear_z if spec.kind == "work_pickup" else spec.roof_rear_z
        m.quad((-in_w * 0.45, spec.rocker_y + 0.16, z_back + 0.12), (in_w * 0.45, spec.rocker_y + 0.16, z_back + 0.12),
               (in_w * 0.45, spec.rocker_y + 0.16, spec.hood_rear_z - 0.12), (-in_w * 0.45, spec.rocker_y + 0.16, spec.hood_rear_z - 0.12),
               "plain", "chassis", (0.0, 1.0, 0.0))
        return
    m.box((spec.driver_x, dash_y + 0.05, dash_z - 0.05), (0.36, 0.12, 0.22), "plain", "chassis")

    sw_pos = (spec.driver_x, spec.driver_y + 0.38, spec.driver_z + 0.42)
    if lod == 0:
        m.revolved([(0.175, -0.016), (0.175, 0.016), (0.145, 0.016), (0.145, -0.016)],
                   sw_pos, (0.0, -0.35, 0.93), "plain", "chassis", sides=10, smooth=True, closed_profile=True)
    else:
        m.box(sw_pos, (0.34, 0.34, 0.04), "plain", "chassis", rot_car=(0.35, 0.0, 0.0))

    seat_ys = spec.driver_y + 0.24
    front_xs = (spec.driver_x,) if spec.school_bus else (spec.driver_x, -spec.driver_x)
    for sx in front_xs:
        m.box((sx, seat_ys, spec.driver_z - 0.14), (0.44, 0.50, 0.13), "plain", "interior", rot_car=(-0.18, 0.0, 0.0))
        m.box((sx, seat_ys + 0.34, spec.driver_z - 0.19), (0.23, 0.16, 0.10), "plain", "interior")

    if spec.school_bus:
        n_rows = 3 if lod == 0 else 2
        for k in range(n_rows):
            rz = spec.roof_rear_z + 0.85 + (spec.driver_z - 1.15 - (spec.roof_rear_z + 0.85)) * k / max(n_rows - 1, 1)
            for hs in (-1.0, 1.0):
                m.box((hs * 0.72, spec.floor_y + 0.65, rz), (0.76, 0.72, 0.14), "plain", "interior")
        # Raised passenger floor deck at 0.90 m!
        m.box((0.0, spec.floor_y, 0.5 * (spec.roof_rear_z + spec.hood_rear_z)),
              (in_w * 0.94, 0.08, spec.hood_rear_z - spec.roof_rear_z - 0.20), "plain", "chassis")
    elif not spec.panel_van:
        # Rear row bench (saloon, estate, SUV, AND two-row work_pickup cab!)
        rz = spec.driver_z - (0.78 if spec.kind == "work_pickup" else 0.84)
        m.box((0.0, seat_ys, rz), (in_w * 0.82, 0.48, 0.14), "plain", "interior", rot_car=(-0.16, 0.0, 0.0))
        for hs in (-1.0, 1.0):
            m.box((hs * abs(spec.driver_x), seat_ys + 0.30, rz - 0.04), (0.22, 0.14, 0.10), "plain", "interior")
        z_back = spec.cab_rear_z if spec.kind == "work_pickup" else spec.roof_rear_z
        m.box((0.0, spec.rocker_y + 0.14, 0.5 * (z_back + spec.hood_rear_z)),
              (in_w * 0.90, 0.06, max(0.8, spec.hood_rear_z - z_back - 0.25)), "plain", "chassis")
    else:
        # Van bulkhead behind cab seats + dark cargo floor
        m.box((0.0, spec.waist_y + 0.20, spec.driver_z - 0.42), (in_w * 0.94, 1.40, 0.06), "plain", "chassis")
        m.box((0.0, spec.rocker_y + 0.18, 0.5 * (spec.tail_z + spec.hood_rear_z)),
              (in_w * 0.92, 0.06, spec.hood_rear_z - spec.tail_z - 0.30), "plain", "chassis")


# =============================================================================
# SPECIALIZED BUILDERS FOR SCHOOL BUS, DELIVERY VAN, WORK PICKUP, & CARS
# =============================================================================

def _build_school_bus(spec: CarSpec, lod: int, col: bpy.types.Collection) -> bpy.types.Object:
    """Conventional Type-C school bus:
    - 10.60 m long, 2.44 m wide, 3.02 m roof, 0.90 m floor line, 1.00 m wheels under dark arches
    - Narrower short blunt nose with stepped front fenders, vertical bar grille, round fender headlamps
    - Windows strictly in the upper half (1.92..2.68 m) with 8-9 framed bays + split sash bars
    - 3 bold black steel rubbing rails along both sides
    - Right-side folding entry door with recessed stepwell & tall split glass
    - Flat vertical back with framed recessed emergency exit door, hinges, handle, and upper/lower windows
    - Overhead 8-way warning flashers, roof clearance lights, folded stop arm
    """
    m = TrafficMesh("body", col)
    glass_mat = "canopy_glass" if lod <= 1 else "visor"

    # 1. Passenger box lower hull (tail_z .. hood_rear_z) with rear wheel arch cut in!
    z_tail = spec.tail_plan_z(spec.flank_x(spec.waist_y, spec.tail_z, with_flare=False))
    _build_flank_span(m, spec, z_tail, spec.hood_rear_z, [spec.axle_r], lod, rocker_y=spec.rocker_y)

    # Dark lower steel chassis rails + under-floor skirt visible under the 0.66 m skirt / 0.90 m floor!
    if lod <= 1:
        for h in (-1.0, 1.0):
            m.box((h * 0.46, spec.rocker_y - 0.10, -0.75), (0.14, 0.20, 8.80), "plain", "chassis")
        # Stepwell drop cleanly BEHIND the front axle (+3.25 m) under the right-side entry door (+X, z = 1.65..2.46)!
        m.box((spec.half_w - 0.24, 0.46, 2.06), (0.42, 0.36, 0.82), "plain", "chassis")

    # 2. Narrower short blunt engine hood (z = hood_rear_z .. nose_z) + stepped front fenders over 1.0 m wheels!
    hw_h = spec.bus_hood_half_w()
    nz_h = 5 if lod == 0 else (3 if lod == 1 else 2)
    nx_h = 6 if lod == 0 else (4 if lod == 1 else 2)
    # Hood top crown
    hood_pts = []
    for iz in range(nz_h + 1):
        z = spec.hood_rear_z + (spec.nose_z - spec.hood_rear_z) * iz / nz_h
        row = []
        for ix in range(nx_h + 1):
            u = -1.0 + 2.0 * ix / nx_h
            x = u * hw_h * (1.0 - 0.06 * smoothstep(spec.hood_rear_z, spec.nose_z, z))
            zn = min(z, spec.nose_plan_z(x))
            row.append((x, spec.hood_y(x, zn), zn))
        hood_pts.append(row)
    m.grid(hood_pts, "skin", "paint", smooth=True, out_dir=(0.0, 1.0, 0.12))

    # Hood vertical side panels + closed front cowl step (connects narrow hood to wide bus body!)
    for h in (-1.0, 1.0):
        hs_pts = []
        for iz in range(nz_h + 1):
            z = spec.hood_rear_z + (spec.nose_z - spec.hood_rear_z) * iz / nz_h
            xh = hw_h * (1.0 - 0.06 * smoothstep(spec.hood_rear_z, spec.nose_z, z))
            zn = min(z, spec.nose_plan_z(xh))
            yt = spec.hood_y(xh, zn)
            hs_pts.append([(h * xh, spec.rocker_y + 0.10, zn), (h * xh, yt, zn)])
        m.grid(hs_pts, "skin", "paint", smooth=True, out_dir=(h, 0.0, 0.0))

        # Cowl bulkhead step bridging narrow hood (x = hw_h) out to wide bus body (x = half_w) at hood_rear_z!
        w_body = spec.flank_x(spec.waist_y, spec.hood_rear_z, with_flare=False)
        m.quad((h * hw_h, spec.rocker_y, spec.hood_rear_z), (h * w_body, spec.rocker_y, spec.hood_rear_z),
               (h * w_body, spec.waist_y, spec.hood_rear_z), (h * hw_h, spec.waist_y, spec.hood_rear_z),
               "skin", "paint", (0.0, 0.0, 1.0))

        # Stepped curved front fenders arching tightly over the 1.00 m front wheels (`axle_f = +3.25 m`)!
        f_arc = 6 if lod == 0 else (3 if lod == 1 else 0)
        ar = spec.arch_r
        z_f0 = spec.hood_rear_z
        z_f1 = spec.nose_z - 0.08
        f_outer = []
        f_top = []
        x_f_out = spec.half_w - 0.04
        if f_arc == 0:
            # Lean LOD2 stepped fender box matching exact silhouette
            f_outer = [
                [(h * x_f_out, spec.rocker_y + 0.04, z_f0), (h * (x_f_out - 0.04), 1.24, z_f0)],
                [(h * (x_f_out - 0.04), spec.rocker_y + 0.04, z_f1), (h * (x_f_out - 0.08), 1.18, z_f1)],
            ]
            f_top = [
                [(h * (x_f_out - 0.04), 1.24, z_f0), (h * hw_h, 1.26, z_f0)],
                [(h * (x_f_out - 0.08), 1.18, z_f1), (h * hw_h, 1.20, z_f1)],
            ]
        else:
            f_z_meta = [(z_f0, spec.rocker_y + 0.04)]
            a_lo_f = max(z_f0 + 0.02, spec.axle_f - ar)
            a_hi_f = min(z_f1 - 0.04, spec.axle_f + ar)
            for k in range(f_arc + 1):
                ang = math.pi * (1.0 - k / f_arc)
                za = clamp(spec.axle_f + ar * math.cos(ang), a_lo_f, a_hi_f)
                ya = (spec.rocker_y + 0.04) if k in (0, f_arc) else max(spec.rocker_y + 0.04, spec.arch_cy + ar * math.sin(ang))
                if za > f_z_meta[-1][0] + 0.008:
                    f_z_meta.append((za, ya))
            if z_f1 > f_z_meta[-1][0] + 0.008:
                f_z_meta.append((z_f1, spec.rocker_y + 0.04))
            for z, y_in in f_z_meta:
                t = clamp((z - z_f0) / max(z_f1 - z_f0, 0.2), 0.0, 1.0)
                y_crest = max(y_in + 0.14, 1.24 - 0.06 * t + 0.08 * math.sin(math.pi * t))
                x_cur = x_f_out - 0.04 * (t * t)
                f_outer.append([(h * x_cur, y_in, z), (h * x_cur, y_crest - 0.045, z), (h * (x_cur - 0.05), y_crest, z)])
                f_top.append([(h * (x_cur - 0.05), y_crest, z), (h * hw_h, y_crest + 0.02, z)])
        m.grid(f_outer, "skin", "paint", smooth=True, out_dir=(h, 0.15, 0.0))
        m.grid(f_top, "skin", "paint", smooth=True, out_dir=(0.0, 1.0, 0.0))
        # Front face of stepped fender (holds round headlamp pod!)
        x_ff = x_f_out - 0.04
        m.quad((h * hw_h, spec.rocker_y + 0.04, z_f1), (h * x_ff, spec.rocker_y + 0.04, z_f1),
               (h * (x_ff - 0.05), 1.18, z_f1), (h * hw_h, 1.20, z_f1),
               "skin", "paint", (0.0, 0.0, 1.0))
        # Dark deep front wheelhouse liner under fender!
        if lod <= 1:
            in_x = max(0.45, spec.half_track - spec.tyre_w * 0.85)
            wl = [[], []]
            for k in range(f_arc + 1):
                ang = 0.05 + (math.pi - 0.10) * k / f_arc
                yw = max(spec.rocker_y, spec.arch_cy + (ar - 0.008) * math.sin(ang))
                zw = spec.axle_f - (ar - 0.008) * math.cos(ang)
                wl[0].append((h * in_x, yw, zw))
                wl[1].append((h * (x_f_out - 0.01), yw, zw))
            m.grid(wl, "plain", "chassis", smooth=True, out_hint=(h * spec.half_track, spec.arch_cy - 0.12, spec.axle_f))
            if lod == 0:
                m.grid([[(h * in_x, spec.arch_cy, spec.axle_f) for _ in range(f_arc + 1)], wl[0]],
                       "plain", "chassis", smooth=False, out_dir=(h, 0.0, 0.0))

    # Front nose face of narrow engine hood
    nose_pts = []
    for ix in range(nx_h + 1):
        u = -1.0 + 2.0 * ix / nx_h
        x = u * (hw_h * 0.94)
        zn = spec.nose_plan_z(x)
        yt = spec.hood_y(x, zn)
        nose_pts.append([(x, spec.rocker_y + 0.08, zn), (x, yt, zn)])
    m.grid(nose_pts, "skin", "paint", smooth=True, out_dir=(0.0, 0.0, 1.0))

    # Front recessed vertical-bar grille + round fender headlamps + heavy black steel front bumper with gap!
    _add_bumper_with_gap(m, 0.46, 0.76, spec.half_w - 0.02, lambda x: spec.nose_z - 0.03 * (x / spec.half_w) ** 2,
                         1.0, "plain", "chassis", lod, protrude=0.11, top_pad=False)
    _add_recessed_grille(m, spec, hw_h * 0.76, 0.84, 1.38, spec.nose_plan_z, lod, "bus")
    _add_sculpted_headlamps(m, spec, hw_h + 0.04, spec.half_w - 0.12, 0.92, 1.16,
                            lambda x: spec.nose_z - 0.09, lod, round_pod=True)
    _add_plate_pocket(m, spec, 0.61, spec.nose_z + 0.11, 1.0, lod)

    # 3. Upper passenger box greenhouse: windows STRICTLY in upper half (`y = 1.92..2.68 m`)!
    _add_closed_roof(m, spec, lod)
    # Split 2-pane upright bus windscreen on LOD0/1, single framed pane on LOD2
    ws_wins = [(-0.90, -0.04, 0.08, 0.82, False), (0.04, 0.90, 0.08, 0.82, False)] if lod <= 1 else [(-0.90, 0.90, 0.08, 0.82, False)]
    m.framed_surface(spec.windscreen_pt, (0.0, 0.25, 0.96), ws_wins, glass_mat, lod, u_range=(-1.0, 1.0),
                     frit_frac_u=0.025, frit_frac_t=0.05)

    # Side upper passenger windows: 6 bays on LOD0, 3 on LOD1, 1 continuous framed band on LOD2!
    n_bays = 6 if lod == 0 else (3 if lod == 1 else 1)
    for h in (-1.0, 1.0):
        wins = []
        if lod == 2:
            wins.append((0.04, 0.96, 0.06, 0.80, False))
        elif h < 0:
            for k in range(n_bays):
                u0 = 0.03 + 0.92 * k / n_bays + 0.012
                u1 = 0.03 + 0.92 * (k + 1) / n_bays - 0.012
                wins.append((u0, u1, 0.06, 0.80, True))
        else:
            for k in range(n_bays - 1):
                u0 = 0.03 + 0.81 * k / (n_bays - 1) + 0.012
                u1 = 0.03 + 0.81 * (k + 1) / (n_bays - 1) - 0.012
                wins.append((u0, u1, 0.06, 0.80, True))
            wins.append((0.875, 0.922, 0.04, 0.80, False))
            wins.append((0.930, 0.975, 0.04, 0.80, False))
        m.framed_surface(lambda u, t, side=h: spec.side_gh_pt(side, u, t), (h, 0.08, 0.0),
                         wins, glass_mat, lod, u_range=(0.0, 1.0), frit_frac_u=0.045, frit_frac_t=0.065)

        # Right-side entry door lower glass panels with dark stairwell backing & rubber frame!
        if h > 0 and lod <= 1:
            for za, zb in ((1.72, 2.04), (2.10, 2.42)):
                xd = spec.flank_x(1.40, 0.5 * (za + zb), with_flare=False) + 0.005
                # Dark stairwell cavity behind the folding glass door + dark rubber perimeter seal
                m.quad((xd - 0.002, 1.03, za - 0.015), (xd - 0.002, 1.03, zb + 0.015),
                       (xd - 0.002, 1.86, zb + 0.015), (xd - 0.002, 1.86, za - 0.015),
                       "plain", "chassis", (1.0, 0.0, 0.0))
                m.quad((xd + 0.003, 1.06, za), (xd + 0.003, 1.06, zb),
                       (xd + 0.003, 1.83, zb), (xd + 0.003, 1.83, za),
                       glass_mat, "interior", (1.0, 0.0, 0.0))

    # 4. Flat vertical back (`z = tail_z`) with recessed emergency exit door + windows + twin round bus lamps!
    # Lower rear yellow bulkhead (`rocker_y .. waist_y`)
    nx_r = 6 if lod == 0 else 2
    rb_pts = []
    for ix in range(nx_r + 1):
        u = -1.0 + 2.0 * ix / nx_r
        w0 = spec.flank_x(spec.rocker_y, z_tail, with_flare=False) - 0.020
        w1 = spec.flank_x(spec.waist_y, z_tail, with_flare=False)
        zt0 = spec.tail_plan_z(u * w0)
        zt1 = spec.tail_plan_z(u * w1)
        rb_pts.append([(u * w0, spec.rocker_y, zt0), (u * w1, spec.waist_y, zt1)])
    m.grid(rb_pts, "skin", "paint", smooth=True, out_dir=(0.0, 0.0, -1.0))

    # Upper rear yellow wall with centered emergency exit door window + flanking rear corner windows!
    rear_wins = (
        [(-0.86, -0.52, 0.08, 0.78, False), (-0.34, 0.34, 0.06, 0.80, False), (0.52, 0.86, 0.08, 0.78, False)]
        if lod <= 1 else [(-0.84, 0.84, 0.08, 0.80, False)]
    )
    m.framed_surface(spec.rear_gh_pt, (0.0, 0.05, -1.0), rear_wins, glass_mat, lod, u_range=(-1.0, 1.0),
                     frit_frac_u=0.04, frit_frac_t=0.06)

    # Rear emergency exit door frame (shut lines, lower door window, hinges, vertical latch handle)!
    if lod <= 1:
        zt_c = spec.tail_plan_z(0.0) - 0.008
        # Door perimeter shut-line frame (`x = -0.46..+0.46, y = 0.90..2.66`)
        for xd in (-0.46, 0.46):
            m.box((xd, 1.78, zt_c), (0.016, 1.76, 0.016), "plain", "chassis")
        m.box((0.0, 0.90, zt_c), (0.94, 0.016, 0.016), "plain", "chassis")
        m.box((0.0, 2.66, zt_c), (0.94, 0.016, 0.016), "plain", "chassis")
        # Lower rectangular window in the emergency exit door (`y = 1.18..1.72`)
        m.box((0.0, 1.45, zt_c - 0.002), (0.74, 0.56, 0.014), "plain", "chassis")
        m.quad((0.33, 1.21, zt_c - 0.010), (-0.33, 1.21, zt_c - 0.010),
               (-0.33, 1.69, zt_c - 0.010), (0.33, 1.69, zt_c - 0.010),
               glass_mat, "interior", (0.0, 0.0, -1.0))
        # Hinges (right side) & handle (left side)
        if lod == 0:
            for yh in (1.16, 1.82, 2.44):
                m.box((0.48, yh, zt_c - 0.010), (0.055, 0.070, 0.028), "plain", "chassis")
            m.box((-0.38, 1.68, zt_c - 0.016), (0.032, 0.14, 0.028), "plain", "chrome", bevel=0.004)

    # Heavy black steel rear bumper with shadow gap + twin round bus brake/tail/turn lamps + plate + exhaust
    _add_bumper_with_gap(m, 0.50, 0.78, spec.half_w - 0.02, spec.tail_plan_z, -1.0,
                         "plain", "chassis", lod, protrude=0.095)
    for h in (-1.0, 1.0):
        zt = spec.tail_plan_z(h * 0.86) - 0.018
        if lod == 2:
            m.quad((h * 0.94, 1.12, zt), (h * 0.76, 1.12, zt), (h * 0.76, 1.62, zt), (h * 0.94, 1.62, zt),
                   "light_red", "taillamp", (0.0, 0.0, -1.0))
        else:
            m.box((h * 0.86, 1.56, zt), (0.17, 0.17, 0.030), "light_red", "taillamp", bevel=0.025 if lod == 0 else 0.0)
            m.box((h * 0.86, 1.32, zt), (0.15, 0.15, 0.030), "light_green", "taillamp", bevel=0.022 if lod == 0 else 0.0)
            m.box((h * 0.86, 1.08, zt), (0.14, 0.11, 0.028), "light_red", "taillamp", bevel=0.012 if lod == 0 else 0.0)
    _add_plate_pocket(m, spec, 0.96, spec.tail_plan_z(-0.78) - 0.012, -1.0, lod)
    if lod <= 1:
        m.tube([(spec.exhaust_x, spec.exhaust_y + 0.02, spec.tail_z + 0.35),
                (spec.exhaust_x, spec.exhaust_y, spec.tail_z - 0.05)], 0.048, "plain", "chrome", sides=8 if lod == 0 else 6)

    # 5. Three bold continuous black steel rubbing rails along both sides (at floor 0.94 m, seat 1.42 m, sill 1.88 m)!
    ar = spec.arch_r
    for h in (-1.0, 1.0):
        rail_ys = (0.94, 1.42, 1.88) if lod <= 1 else (0.96, 1.86)
        z_front_rail = 1.60 if h > 0 else (spec.hood_rear_z - 0.08)
        for yr in rail_ys:
            x_r = spec.flank_x(yr, 0.0, with_flare=False) + 0.018
            if yr < spec.arch_cy + ar + 0.04:
                segs = [(z_tail + 0.08, spec.axle_r - ar - 0.06),
                        (spec.axle_r + ar + 0.06, z_front_rail)]
            else:
                segs = [(z_tail + 0.08, z_front_rail)]
            for za, zb in segs:
                if zb <= za + 0.15:
                    continue
                if lod == 2:
                    m.quad((h * x_r, yr - 0.045, za), (h * x_r, yr - 0.045, zb),
                           (h * x_r, yr + 0.045, zb), (h * x_r, yr + 0.045, za),
                           "plain", "chassis", (h, 0.0, 0.0))
                else:
                    m.box((h * x_r, yr, 0.5 * (za + zb)), (0.036, 0.088, zb - za), "plain", "chassis")

    # 6. Overhead 8-way warning flashers (front + rear), 3 amber roof clearance lamps, folded stop arm!
    if lod <= 1:
        for z_end, out_z in ((spec.ws_top_z + 0.04, 1.0), (spec.roof_rear_z - 0.04, -1.0)):
            yl = spec.roof_edge_y - 0.05
            m.box((0.0, yl, z_end), (spec.half_w * 1.56, 0.19, 0.065), "plain", "chassis")
            for h in (-1.0, 1.0):
                m.box((h * 0.74, yl, z_end + out_z * 0.038), (0.145, 0.145, 0.026), "light_red", "taillamp")
                m.box((h * 0.52, yl, z_end + out_z * 0.038), (0.145, 0.145, 0.026), "light_green", "taillamp")
            if lod == 0:
                for xc in (-0.24, 0.0, 0.24):
                    m.box((xc, spec.roof_crown_y - 0.015, z_end + out_z * 0.025), (0.075, 0.048, 0.036), "light_green", "taillamp")
        xs = -(spec.flank_x(1.66, 2.02, with_flare=False) + 0.024)
        m.box((xs, 1.66, 2.02), (0.024, 0.36, 0.36), "light_red", "taillamp")

    _add_mirrors_and_wipers(m, spec, lod)
    _add_interior_cabin(m, spec, lod)
    return m.finish()


def _build_work_pickup_and_cap(spec: CarSpec, lod: int, col: bpy.types.Collection) -> tuple[bpy.types.Object, bpy.types.Object]:
    """True two-row crew-cab pickup + distinct pickup bed with tailgate + SEPARATE `bed_cap` part!"""
    m = TrafficMesh("body", col)
    glass_mat = "canopy_glass" if lod <= 1 else "visor"

    x_nose_c = spec.flank_x(spec.hood_front_y, spec.nose_z, with_flare=False)
    x_tail_c = spec.flank_x(spec.belt_y(spec.tail_z), spec.tail_z, with_flare=False)
    z_max = spec.nose_plan_z(x_nose_c)
    z_min = spec.tail_plan_z(x_tail_c)

    # ---- PART A: Front nose + TWO-ROW CREW CAB (`cab_rear_z .. z_max`) ----
    def pickup_y_top(z: float) -> float:
        if z >= spec.hood_rear_z:
            return spec.hood_y(spec.flank_x(spec.belt_y(z), z, with_flare=False), z)
        return spec.belt_y(z)
    _build_flank_span(m, spec, spec.cab_rear_z, z_max, [spec.axle_f], lod, y_top_override=pickup_y_top)

    # Curved pickup hood (exact match to flanks!)
    nx_top = 8 if lod == 0 else (3 if lod == 1 else 2)
    nz_hood = 5 if lod == 0 else 1
    hood_pts = []
    for iz in range(nz_hood + 1):
        fz = iz / nz_hood
        z_edge = spec.hood_rear_z + (z_max - spec.hood_rear_z) * fz
        w_edge = spec.flank_x(spec.belt_y(z_edge), z_edge, with_flare=False)
        row = []
        for ix in range(nx_top + 1):
            u = -1.0 + 2.0 * ix / nx_top
            x = u * w_edge
            z_rear = spec.gh_front_bot_z(u)
            z_front = spec.nose_plan_z(x)
            z = z_rear * (1.0 - fz) + z_front * fz
            row.append((x, spec.hood_y(x, z), z))
        hood_pts.append(row)
    m.grid(hood_pts, "skin", "paint", smooth=True, out_dir=(0.0, 1.0, 0.12))

    # Front nose fascia (watertight with flanks & hood, recessed slightly behind grille/headlamps!)
    ny_end = 4 if lod == 0 else 1
    nose_pts = []
    for ix in range(nx_top + 1):
        u = -1.0 + 2.0 * ix / nx_top
        hx, hy, hz = hood_pts[-1][ix]
        row = []
        for iy in range(ny_end + 1):
            f = iy / ny_end
            if iy == ny_end:
                row.append((hx, hy, hz))
            else:
                y = spec.rocker_y + (hy - spec.rocker_y) * f
                w_y = spec.flank_x(y, z_max, with_flare=False) - (0.020 if iy == 0 else 0.0)
                x = u * w_y
                zn = spec.nose_plan_z(x)
                in_pocket = (1.0 - smoothstep(0.45, 0.90, abs(u))) * smoothstep(0.25, 0.50, f) * (1.0 - smoothstep(0.85, 1.0, f))
                row.append((x, y, zn - 0.028 * in_pocket))
        nose_pts.append(row)
    m.grid(nose_pts, "skin", "paint", smooth=True, out_dir=(0.0, 0.0, 1.0))

    # Closed cab rear lower bulkhead (`cab_rear_z`, facing the 6 cm cab-to-bed gap!)
    if lod <= 1:
        w_cb0 = spec.flank_x(spec.rocker_y, spec.cab_rear_z, with_flare=False) - 0.020
        w_cb1 = spec.flank_x(spec.waist_y, spec.cab_rear_z, with_flare=False)
        m.quad((-w_cb0, spec.rocker_y, spec.cab_rear_z), (w_cb0, spec.rocker_y, spec.cab_rear_z),
               (w_cb1, spec.waist_y, spec.cab_rear_z), (-w_cb1, spec.waist_y, spec.cab_rear_z),
               "skin", "paint", (0.0, 0.0, -1.0))

    # Two-row crew cab greenhouse: body-colour roof + framed windscreen + 2 door windows per side + rear cab window!
    _add_closed_roof(m, spec, lod)
    m.framed_surface(spec.windscreen_pt, (0.0, 0.45, 0.89), [(-0.88, 0.88, 0.05, 0.88, False)],
                     glass_mat, lod, u_range=(-1.0, 1.0), frit_frac_u=0.03, frit_frac_t=0.05)
    for h in (-1.0, 1.0):
        # Rear row door window (0.14..0.46) + front row door window (0.54..0.90) on LOD0/1; 1 band on LOD2!
        cab_wins = [(0.14, 0.46, 0.04, 0.88, False), (0.54, 0.90, 0.04, 0.88, False)] if lod <= 1 else [(0.12, 0.90, 0.04, 0.88, False)]
        m.framed_surface(lambda u, t, side=h: spec.side_gh_pt(side, u, t), (h, 0.16, 0.0),
                         cab_wins, glass_mat, lod, u_range=(0.0, 1.0), blackout_u_spans=[(0.46, 0.54)] if lod <= 1 else ())
    if lod <= 1:
        m.framed_surface(spec.rear_gh_pt, (0.0, 0.10, -0.99), [(-0.74, 0.74, 0.10, 0.84, False)],
                         glass_mat, lod, u_range=(-1.0, 1.0))

    # Older work-pickup front face: chrome steel bumper with black top pad + gap, twin-bar chrome grille, stacked dual beams!
    by_f0, by_f1 = spec.rocker_y - 0.03, spec.rocker_y + 0.21
    bw_f = spec.flank_x(by_f1, z_max, with_flare=False)
    _add_bumper_with_gap(m, by_f0, by_f1, bw_f * 1.01, spec.nose_plan_z, 1.0, "plain", "chrome", lod,
                         protrude=0.085, top_pad=True)
    _add_recessed_grille(m, spec, bw_f * 0.54, by_f1 + 0.04, spec.hood_y(0.0, spec.nose_plan_z(0.0)) - 0.055, spec.nose_plan_z, lod, "pickup")
    x_hl_out = bw_f * 0.93
    hl_y1 = min(spec.hood_front_y - 0.04, spec.hood_y(x_hl_out, spec.nose_plan_z(x_hl_out)) - 0.018)
    _add_sculpted_headlamps(m, spec, bw_f * 0.58, x_hl_out, by_f1 + 0.14, hl_y1,
                            spec.nose_plan_z, lod, stacked=True)
    _add_plate_pocket(m, spec, 0.5 * (by_f0 + by_f1), spec.nose_plan_z(0.0) + 0.088, 1.0, lod)

    # ---- PART B: REAL PICKUP BED (`z_min .. bed_front_z`) WITH TAILGATE & 6 CM CAB GAP! ----
    _build_flank_span(m, spec, z_min, spec.bed_front_z, [spec.axle_r], lod)

    # Closed front bed bulkhead + inner bed floor (LOD0 & LOD1; covered by bed_cap at 70 m on LOD2)
    if lod <= 1:
        w_bf0 = spec.flank_x(spec.rocker_y, spec.bed_front_z, with_flare=False) - 0.020
        w_bf1 = spec.flank_x(spec.waist_y, spec.bed_front_z, with_flare=False)
        m.quad((-w_bf0, spec.rocker_y, spec.bed_front_z), (w_bf0, spec.rocker_y, spec.bed_front_z),
               (w_bf1, spec.waist_y, spec.bed_front_z), (-w_bf1, spec.waist_y, spec.bed_front_z),
               "skin", "paint", (0.0, 0.0, 1.0))
        m.box((0.0, spec.rocker_y + 0.14, 0.5 * (spec.cab_rear_z + spec.bed_front_z)), (1.10, 0.24, 0.16), "plain", "chassis")

        w_in = w_bf1 - 0.12
        m.quad((-w_in, spec.rocker_y + 0.26, z_min + 0.06), (w_in, spec.rocker_y + 0.26, z_min + 0.06),
               (w_in, spec.rocker_y + 0.26, spec.bed_front_z - 0.04), (-w_in, spec.rocker_y + 0.26, spec.bed_front_z - 0.04),
               "plain", "chassis", (0.0, 1.0, 0.0))
        for h in (-1.0, 1.0):
            m.quad((h * w_in, spec.rocker_y + 0.26, z_min + 0.06), (h * w_in, spec.rocker_y + 0.26, spec.bed_front_z - 0.04),
                   (h * w_in, spec.waist_y, spec.bed_front_z - 0.04), (h * w_in, spec.waist_y, z_min + 0.06),
                   "plain", "chassis", (-h, 0.0, 0.0))
            m.box((h * (w_bf1 - 0.055), spec.waist_y + 0.008, 0.5 * (z_min + spec.bed_front_z)),
                  (0.11, 0.022, spec.bed_front_z - z_min), "plain", "plastic_trim")

    # Closed rear bed end + sculpted recessed TAILGATE with crisp dark shut lines & tailgate handle!
    tail_pts = []
    for ix in range(nx_top + 1):
        u = -1.0 + 2.0 * ix / nx_top
        ew = 1.0 - u * u
        row = []
        for iy in range(ny_end + 1):
            f = iy / ny_end
            y = spec.rocker_y + (spec.waist_y - spec.rocker_y) * f
            w_y = spec.flank_x(y, z_min, with_flare=False) - (0.020 if iy == 0 else 0.0)
            x = u * w_y
            zt = spec.tail_plan_z(x)
            row.append((x, y, zt - 0.024 * math.sin(math.pi * f) * ew))
        tail_pts.append(row)
    m.grid(tail_pts, "skin", "paint", smooth=True, out_dir=(0.0, 0.0, -1.0))

    # Crisp dark tailgate shut lines + molded tailgate top cap + recessed tailgate handle!
    if lod <= 1:
        zt0 = spec.tail_plan_z(0.0) - 0.024
        tg_hw = x_tail_c * 0.74
        for h in (-1.0, 1.0):
            m.box((h * tg_hw, 0.5 * (spec.rocker_y + 0.24 + spec.waist_y), zt0), (0.014, spec.waist_y - spec.rocker_y - 0.24, 0.014), "plain", "chassis")
        m.box((0.0, spec.rocker_y + 0.24, zt0), (tg_hw * 2.0, 0.014, 0.014), "plain", "chassis")
        m.box((0.0, spec.waist_y + 0.008, zt0 + 0.03), (tg_hw * 2.02, 0.026, 0.085), "plain", "plastic_trim")
        m.box((0.0, spec.waist_y - 0.11, zt0 - 0.004), (0.24, 0.085, 0.022), "plain", "plastic_trim", bevel=0.006 if lod == 0 else 0.0)

    # Rear chrome step bumper with shadow gap + vertical truck corner taillamps + plate + exhaust
    by_r0, by_r1 = spec.rocker_y - 0.03, spec.rocker_y + 0.20
    bw_r = spec.flank_x(by_r1, z_min, with_flare=False)
    _add_bumper_with_gap(m, by_r0, by_r1, bw_r * 1.01, spec.tail_plan_z, -1.0, "plain", "chrome", lod,
                         protrude=0.085, top_pad=True, step_cutout=True)
    _add_sculpted_taillamps(m, spec, bw_r * 0.76, bw_r * 0.96, by_r1 + 0.08, spec.waist_y - 0.03,
                            spec.tail_plan_z, lod, vertical=True)
    _add_plate_pocket(m, spec, 0.5 * (by_r0 + by_r1) + 0.01, spec.tail_plan_z(0.0) - 0.062, -1.0, lod)
    if lod <= 1:
        m.tube([(spec.exhaust_x, spec.exhaust_y + 0.02, spec.tail_z + 0.35),
                (spec.exhaust_x, spec.exhaust_y, spec.tail_z - 0.04)], 0.032, "plain", "chrome", sides=8 if lod == 0 else 6)

    _add_door_gaps_and_handles(m, spec, lod)
    _add_mirrors_and_wipers(m, spec, lod)
    _add_interior_cabin(m, spec, lod)
    body_obj = m.finish()

    # ---- PART C: SEPARATE `bed_cap` TOPPER SHELL AS A PART OF ITS OWN! ----
    cap = TrafficMesh("bed_cap", col)
    if spec.bed_cap:
        z_cf = spec.bed_front_z - 0.02
        z_cr = z_min + 0.02
        z_tr_f = z_cf - 0.10
        z_tr_r = z_cr + 0.14
        y_b = spec.waist_y + 0.015
        y_e = spec.cap_roof_y - 0.065
        y_c = spec.cap_roof_y
        w_bot = spec.flank_x(spec.waist_y, z_cr, with_flare=False) - 0.008
        w_top = w_bot - spec.tumblehome * 0.92

        def cap_side_pt(h: float, u: float, t: float) -> tuple[float, float, float]:
            zb = z_cr + (z_cf - z_cr) * u
            zt = z_tr_r + (z_tr_f - z_tr_r) * u
            z = zb * (1.0 - t) + zt * t
            y = y_b * (1.0 - t) + y_e * t
            x = h * (w_bot * (1.0 - t) + w_top * t + 0.022 * t * (1.0 - t))
            return (x, y, z)

        def cap_rear_pt(u: float, t: float) -> tuple[float, float, float]:
            bow = 1.0 - u * u
            z = (z_cr - 0.015 * bow) * (1.0 - t) + (z_tr_r - 0.018 * bow) * t
            y = y_b * (1.0 - t) + (y_e + (y_c - y_e) * (1.0 - u * u)) * t
            w = w_bot * (1.0 - t) + w_top * t + 0.022 * t * (1.0 - t)
            return (u * w, y, z)

        def cap_front_pt(u: float, t: float) -> tuple[float, float, float]:
            z = z_cf * (1.0 - t) + z_tr_f * t
            y = y_b * (1.0 - t) + (y_e + (y_c - y_e) * (1.0 - u * u)) * t
            w = w_bot * (1.0 - t) + w_top * t + 0.022 * t * (1.0 - t)
            return (u * w, y, z)

        # Dark rubber bed-rail mounting gasket clearly marking cap-to-bed seam!
        if lod <= 1:
            for h in (-1.0, 1.0):
                m_g = [[(h * (w_bot + 0.006), y_b - 0.018, z_cr), (h * (w_bot + 0.006), y_b + 0.012, z_cr)],
                       [(h * (w_bot + 0.006), y_b - 0.018, z_cf), (h * (w_bot + 0.006), y_b + 0.012, z_cf)]]
                cap.grid(m_g, "plain", "chassis", smooth=False, out_dir=(h, 0.0, 0.0))

        # Framed fiberglass cap sides with recessed dark-framed sliding topper windows!
        for h in (-1.0, 1.0):
            cap.framed_surface(lambda u, t, side=h: cap_side_pt(side, u, t), (h, 0.15, 0.0),
                               [(0.12, 0.88, 0.14, 0.82, False)], glass_mat, lod, u_range=(0.0, 1.0),
                               frit_frac_u=0.04, frit_frac_t=0.08)

        # Closed cap front wall facing cab rear gap (LOD0/1; occluded at 70 m on LOD2)
        if lod <= 1:
            cap.framed_surface(cap_front_pt, (0.0, 0.05, 1.0), [(-0.62, 0.62, 0.18, 0.80, False)],
                               glass_mat, lod, u_range=(-1.0, 1.0))

        # Hinged rear topper liftgate with recessed dark-framed glass + T-handle + CHMSL!
        cap.framed_surface(cap_rear_pt, (0.0, 0.15, -0.98), [(-0.78, 0.78, 0.10, 0.84, False)],
                           glass_mat, lod, u_range=(-1.0, 1.0))
        if lod <= 1:
            cap.box((0.0, y_b + 0.08, z_cr - 0.022), (0.12, 0.032, 0.024), "plain", "chassis")
            cap.quad((0.13, y_e - 0.03, z_tr_r - 0.022), (-0.13, y_e - 0.03, z_tr_r - 0.022),
                     (-0.13, y_e + 0.01, z_tr_r - 0.022), (0.13, y_e + 0.01, z_tr_r - 0.022),
                     "light_red", "taillamp", (0.0, 0.0, -1.0))

        # Crowned painted topper roof meeting sides & ends watertight!
        nx_c = 6 if lod == 0 else (4 if lod == 1 else 2)
        nz_c = 4 if lod == 0 else 1
        c_roof = []
        for iz in range(nz_c + 1):
            fz = iz / nz_c
            row = []
            for ix in range(nx_c + 1):
                u = -1.0 + 2.0 * ix / nx_c
                bow = 1.0 - u * u
                zr = z_tr_r - 0.018 * bow
                zf = z_tr_f
                z = zr + (zf - zr) * fz
                row.append((u * w_top, y_e + (y_c - y_e) * (1.0 - abs(u) ** 2.2), z))
            c_roof.append(row)
        cap.grid(c_roof, "skin", "paint", smooth=True, out_dir=(0.0, 1.0, 0.0))

    cap_obj = cap.finish()
    return body_obj, cap_obj


def _build_body_closed_shell(spec: CarSpec, lod: int, col: bpy.types.Collection) -> bpy.types.Object:
    """Closed cross-section shell builder for saloon, estate, SUV, and delivery van."""
    m = TrafficMesh("body", col)
    glass_mat = "canopy_glass" if lod <= 1 else "visor"

    x_nose_c = spec.flank_x(spec.hood_front_y, spec.nose_z, with_flare=False)
    x_tail_c = spec.flank_x(spec.belt_y(spec.tail_z), spec.tail_z, with_flare=False)
    z_max = spec.nose_plan_z(x_nose_c)
    z_min = spec.tail_plan_z(x_tail_c)

    # 1. Lower hull flanks with cut wheel arches & deep wheelhouse liners (exact hood/trunk edge lockstep!)
    def car_y_top(z: float) -> float:
        if z >= spec.hood_rear_z:
            return spec.hood_y(spec.flank_x(spec.belt_y(z), z, with_flare=False), z)
        if spec.kind == "saloon" and z <= spec.trunk_front_z:
            return spec.trunk_lid_y(spec.flank_x(spec.belt_y(z), z, with_flare=False), z)
        return spec.belt_y(z)

    arch_r_hi, arch_f_lo = _build_flank_span(m, spec, z_min, z_max, [spec.axle_r, spec.axle_f], lod, y_top_override=car_y_top)

    # Optional lower plastic protective cladding (estate, SUV, van) + SUV running boards
    for h in (-1.0, 1.0):
        if spec.cladding_y > spec.rocker_y + 0.04 and lod <= 1:
            cl_pts = []
            for z in (arch_r_hi + 0.02, 0.5 * (arch_r_hi + arch_f_lo), arch_f_lo - 0.02):
                cl_pts.append([
                    (h * (spec.flank_x(spec.rocker_y + 0.01, z, with_flare=False) + 0.008), spec.rocker_y + 0.01, z),
                    (h * (spec.flank_x(spec.cladding_y, z, with_flare=False) + 0.008), spec.cladding_y, z),
                ])
            m.grid(cl_pts, "plain", "plastic_trim", smooth=True, out_dir=(h, 0.0, 0.0))
        if spec.running_boards and lod <= 1:
            m.box((h * (spec.half_w - 0.01), spec.rocker_y - 0.030, 0.5 * (arch_r_hi + arch_f_lo)),
                  (0.15, 0.046, (arch_f_lo - arch_r_hi) * 0.90), "plain", "plastic_trim", bevel=0.008)

    # 2. Curved hood + watertight front nose fascia (exact match to flanks & hood -> 0.000 mm seam!)
    nx_top = 8 if lod == 0 else (3 if lod == 1 else 2)
    nz_hood = 6 if lod == 0 else 1
    hood_pts = []
    for iz in range(nz_hood + 1):
        fz = iz / nz_hood
        z_edge = spec.hood_rear_z + (z_max - spec.hood_rear_z) * fz
        w_edge = spec.flank_x(spec.belt_y(z_edge), z_edge, with_flare=False)
        row = []
        for ix in range(nx_top + 1):
            u = -1.0 + 2.0 * ix / nx_top
            x = u * w_edge
            z_rear = spec.gh_front_bot_z(u)
            z_front = spec.nose_plan_z(x)
            z = z_rear * (1.0 - fz) + z_front * fz
            row.append((x, spec.hood_y(x, z), z))
        hood_pts.append(row)
    m.grid(hood_pts, "skin", "paint", smooth=True, out_dir=(0.0, 1.0, 0.15))

    ny_end = 4 if lod == 0 else 1
    nose_pts = []
    for ix in range(nx_top + 1):
        u = -1.0 + 2.0 * ix / nx_top
        hx, hy, hz = hood_pts[-1][ix]
        row = []
        for iy in range(ny_end + 1):
            f = iy / ny_end
            if iy == ny_end:
                row.append((hx, hy, hz))
            else:
                y = spec.rocker_y + (hy - spec.rocker_y) * f
                w_y = spec.flank_x(y, z_max, with_flare=False) - (0.020 if iy == 0 else 0.0)
                x = u * w_y
                zn = spec.nose_plan_z(x)
                # Subtle recess behind the grille/headlamp band so recessed grille & headlamps NEVER clip!
                in_pocket = (1.0 - smoothstep(0.45, 0.90, abs(u))) * smoothstep(0.25, 0.50, f) * (1.0 - smoothstep(0.85, 1.0, f))
                row.append((x, y, zn - 0.028 * in_pocket))
        nose_pts.append(row)
    m.grid(nose_pts, "skin", "paint", smooth=True, out_dir=(0.0, 0.0, 1.0))

    # 3. Rear trunk deck (saloon) + watertight rear transom fascia!
    tk_pts: list[list[tuple[float, float, float]]] = []
    if spec.kind == "saloon":
        nz_tk = 4 if lod <= 1 else 1
        for iz in range(nz_tk + 1):
            fz = iz / nz_tk
            z_edge = z_min + (spec.trunk_front_z - z_min) * fz
            w_edge = spec.flank_x(spec.belt_y(z_edge), z_edge, with_flare=False)
            row = []
            for ix in range(nx_top + 1):
                u = -1.0 + 2.0 * ix / nx_top
                x = u * w_edge
                z_r = spec.tail_plan_z(x)
                z_f = spec.gh_rear_bot_z_at(u)
                z = z_r * (1.0 - fz) + z_f * fz
                row.append((x, spec.trunk_lid_y(x, z), z))
            tk_pts.append(row)
        m.grid(tk_pts, "skin", "paint", smooth=True, out_dir=(0.0, 1.0, -0.10))
        if lod == 0:
            for h in (-1.0, 1.0):
                bx = h * x_tail_c * 0.72
                m.quad((bx - 0.005, spec.trunk_lid_y(bx, spec.tail_z + 0.06) + 0.005, spec.tail_z + 0.06),
                       (bx + 0.005, spec.trunk_lid_y(bx, spec.tail_z + 0.06) + 0.005, spec.tail_z + 0.06),
                       (bx + 0.005, spec.trunk_lid_y(bx, spec.trunk_front_z - 0.02) + 0.005, spec.trunk_front_z - 0.02),
                       (bx - 0.005, spec.trunk_lid_y(bx, spec.trunk_front_z - 0.02) + 0.005, spec.trunk_front_z - 0.02),
                       "plain", "chassis", (0.0, 1.0, 0.0))

    tail_pts = []
    for ix in range(nx_top + 1):
        u = -1.0 + 2.0 * ix / nx_top
        if tk_pts:
            tx, ty, tz = tk_pts[0][ix]
        else:
            tx, ty, tz = spec.rear_gh_pt(u, 0.0)
        row = []
        for iy in range(ny_end + 1):
            f = iy / ny_end
            if iy == ny_end:
                row.append((tx, ty, tz))
            else:
                y = spec.rocker_y + (ty - spec.rocker_y) * f
                w_y = spec.flank_x(y, z_min, with_flare=False) - (0.020 if iy == 0 else 0.0)
                x = u * w_y
                zt = spec.tail_plan_z(x)
                row.append((x, y, zt))
        tail_pts.append(row)
    m.grid(tail_pts, "skin", "paint", smooth=True, out_dir=(0.0, 0.0, -1.0))

    # 4. Closed upper greenhouse stitched WATERTIGHT to lower hull beltline!
    _add_closed_roof(m, spec, lod)

    # Windscreen (framed in body-colour A-pillars + roof header + cowl!)
    m.framed_surface(spec.windscreen_pt, (0.0, 0.50, 0.86), [(-0.88, 0.88, 0.05, 0.89, False)],
                     glass_mat, lod, u_range=(-1.0, 1.0), frit_frac_u=0.03, frit_frac_t=0.05)

    # Side greenhouse per vehicle kind (NO gaps, NO floating upper body, real solid frames!)
    for h in (-1.0, 1.0):
        if spec.panel_van:
            # Front cab door window ONLY (u = 0.76..0.95); rear 76% is ONE continuous closed painted panel!
            m.framed_surface(lambda u, t, side=h: spec.side_gh_pt(side, u, t), (h, 0.12, 0.0),
                             [(0.76, 0.955, 0.04, 0.80, False)], glass_mat, lod, u_range=(0.0, 1.0))
            # Stamped cargo panel stiffening crease + right-side sliding cargo door frame & rail!
            if lod <= 1:
                # Subtle stamped upper body belt trim line along cargo panel
                for zr in (spec.tail_z + 0.15,):
                    if h > 0:
                        # Sliding door upper & vertical shut lines + recessed sliding track channel!
                        x_tr = spec.flank_x(spec.waist_y, -1.6, with_flare=False) + 0.010
                        m.box((x_tr, spec.waist_y + 0.02, -1.72), (0.020, 0.036, 1.65), "plain", "chassis")
                        if lod == 0:
                            # Upper vertical seams of sliding door (`z = 0.48` and `-0.92`) up to roof rail!
                            for z_sd in (-0.92, 0.48):
                                u_sd = clamp((z_sd - spec.gh_rear_bot_z_at(1.0)) / (spec.gh_front_bot_z(1.0) - spec.gh_rear_bot_z_at(1.0)), 0.05, 0.92)
                                p0 = spec.side_gh_pt(1.0, u_sd, 0.0)
                                p1 = spec.side_gh_pt(1.0, u_sd, 0.82)
                                m.quad((p0[0] + 0.008, p0[1], p0[2] - 0.005), (p0[0] + 0.008, p0[1], p0[2] + 0.005),
                                       (p1[0] + 0.008, p1[1], p1[2] + 0.005), (p1[0] + 0.008, p1[1], p1[2] - 0.005),
                                       "plain", "chassis", (1.0, 0.0, 0.0))
                            # Horizontal top shut line of sliding door
                            pa = spec.side_gh_pt(1.0, 0.40, 0.82)
                            pb = spec.side_gh_pt(1.0, 0.69, 0.82)
                            m.quad((pa[0] + 0.008, pa[1] - 0.006, pa[2]), (pb[0] + 0.008, pb[1] - 0.006, pb[2]),
                                   (pb[0] + 0.008, pb[1] + 0.006, pb[2]), (pa[0] + 0.008, pa[1] + 0.006, pa[2]),
                                   "plain", "chassis", (1.0, 0.0, 0.0))
        elif spec.kind == "saloon":
            # 2-window sleek saloon greenhouse (LOD0/1); single framed band on LOD2
            wins = [(0.16, 0.47, 0.04, 0.88, False), (0.53, 0.90, 0.04, 0.88, False)] if lod <= 1 else [(0.16, 0.90, 0.04, 0.88, False)]
            m.framed_surface(lambda u, t, side=h: spec.side_gh_pt(side, u, t), (h, 0.22, 0.0),
                             wins, glass_mat, lod, u_range=(0.0, 1.0), blackout_u_spans=[(0.47, 0.53)] if lod <= 1 else ())
        else:
            # 3-window estate / SUV greenhouse (LOD0/1); single framed band on LOD2
            wins = (
                [(0.08, 0.29, 0.05, 0.86, False), (0.35, 0.60, 0.04, 0.88, False), (0.66, 0.92, 0.04, 0.88, False)]
                if lod <= 1 else [(0.08, 0.92, 0.04, 0.88, False)]
            )
            m.framed_surface(lambda u, t, side=h: spec.side_gh_pt(side, u, t), (h, 0.18, 0.0),
                             wins, glass_mat, lod, u_range=(0.0, 1.0), blackout_u_spans=[(0.60, 0.66)] if lod <= 1 else ())

    # Closed rear greenhouse face per vehicle kind (ZERO missing back on van!)
    if spec.panel_van:
        # TWO solid closed painted rear barn doors with TWO symmetric framed upper windows!
        barn_wins = [(-0.80, -0.10, 0.20, 0.84, False), (0.10, 0.80, 0.20, 0.84, False)]
        m.framed_surface(spec.rear_gh_pt, (0.0, 0.05, -1.0), barn_wins, glass_mat, lod, u_range=(-1.0, 1.0),
                         frit_frac_u=0.045, frit_frac_t=0.07)
        # Central vertical barn-door shut line from bumper all the way to roof + 4 corner hinges + rear handle!
        if lod <= 1:
            zt_c = spec.tail_plan_z(0.0) - 0.012
            m.box((0.0, 0.5 * (spec.rocker_y + 0.24 + spec.roof_edge_y - 0.06), zt_c),
                  (0.016, spec.roof_edge_y - spec.rocker_y - 0.30, 0.016), "plain", "chassis")
            m.box((0.12, spec.waist_y - 0.14, zt_c - 0.008), (0.032, 0.14, 0.028), "plain", "plastic_trim")
            if lod == 0:
                for h in (-1.0, 1.0):
                    for yh in (0.78, 1.88):
                        if yh > spec.waist_y:
                            t_h = clamp((yh - spec.waist_y) / max(spec.roof_edge_y - spec.waist_y, 0.2), 0.0, 1.0)
                            ph = spec.rear_gh_pt(h * 0.98, t_h)
                            xh, zh = ph[0], ph[2] - 0.014
                        else:
                            xh = h * (spec.flank_x(yh, z_min, with_flare=False) - 0.04)
                            zh = spec.tail_plan_z(xh) - 0.016
                        m.box((xh, yh, zh), (0.045, 0.068, 0.028), "plain", "chassis")
    else:
        # Saloon / Estate / SUV framed rear window
        m.framed_surface(spec.rear_gh_pt, (0.0, 0.28, -0.95), [(-0.82, 0.82, 0.06, 0.86, False)],
                         glass_mat, lod, u_range=(-1.0, 1.0), frit_frac_u=0.035, frit_frac_t=0.06)

    # 5. Vehicle-specific front & rear bumpers (with shadow gap!), recessed grilles, headlamps, taillamps, plates, exhaust!
    bump_mat = "skin" if spec.bumper_style == "painted" else "plain"
    bump_tile = "paint" if spec.bumper_style == "painted" else ("chrome" if spec.bumper_style == "chrome" else "plastic_trim")
    bh_f = 0.22 if spec.kind in ("saloon", "estate") else 0.25
    by_f0 = spec.rocker_y - 0.02
    by_f1 = by_f0 + bh_f
    bw_f = spec.flank_x(by_f1, z_max, with_flare=False)
    _add_bumper_with_gap(
        m, by_f0, by_f1, bw_f * 1.01, spec.nose_plan_z, 1.0, bump_mat, bump_tile, lod,
        protrude=0.078,
        top_pad=(spec.kind in ("suv", "van")),
        skid_plate=(spec.kind == "suv"),
        fog_lamps=(spec.kind in ("saloon", "estate", "suv")),
    )

    # Recessed front grille + sculpted headlamps per vehicle kind!
    gr_w_fac = 0.44 if spec.kind == "saloon" else (0.48 if spec.kind == "estate" else 0.52)
    gr_y0 = by_f1 + 0.035
    gr_y1 = spec.hood_y(0.0, spec.nose_plan_z(0.0)) - 0.055
    _add_recessed_grille(m, spec, bw_f * gr_w_fac, gr_y0, gr_y1, spec.nose_plan_z, lod, spec.grille_style)

    x_hl_out = bw_f * 0.92
    y_hood_corner = spec.hood_y(x_hl_out, spec.nose_plan_z(x_hl_out))
    hl_y1 = min(spec.hood_front_y - 0.04, y_hood_corner - 0.018)
    hl_y0 = max(by_f1 + 0.04, hl_y1 - (0.14 if spec.kind == "saloon" else (0.21 if spec.panel_van else 0.17)))
    _add_sculpted_headlamps(
        m, spec, bw_f * (gr_w_fac + 0.04), x_hl_out, hl_y0, hl_y1, spec.nose_plan_z, lod,
        stacked=spec.panel_van, swept=False,
    )
    _add_plate_pocket(m, spec, 0.5 * (by_f0 + by_f1), spec.nose_plan_z(0.0) + 0.082, 1.0, lod)

    # Rear bumper with shadow gap + vehicle-specific taillamps + rear plate + CHMSL + exhaust!
    by_r0 = spec.rocker_y - 0.02
    by_r1 = by_r0 + (0.22 if spec.kind in ("saloon", "estate") else 0.24)
    bw_r = spec.flank_x(by_r1, z_min, with_flare=False)
    _add_bumper_with_gap(
        m, by_r0, by_r1, bw_r * 1.01, spec.tail_plan_z, -1.0, bump_mat, bump_tile, lod,
        protrude=0.075, top_pad=(spec.kind in ("estate", "suv", "van")), step_cutout=spec.panel_van,
    )
    if spec.panel_van:
        # Tall vertical commercial van D-pillar taillamps!
        _add_sculpted_taillamps(m, spec, bw_r * 0.80, bw_r * 0.96, by_r1 + 0.14, spec.waist_y + 0.12,
                                spec.tail_plan_z, lod, vertical=True)
    elif spec.kind == "suv":
        _add_sculpted_taillamps(m, spec, bw_r * 0.72, bw_r * 0.95, by_r1 + 0.16, spec.waist_y - 0.02,
                                spec.tail_plan_z, lod, vertical=True)
    else:
        # Saloon & estate wide horizontal wrap-around taillamps!
        tl_y1 = spec.belt_y(spec.tail_z) - 0.045
        tl_y0 = tl_y1 - 0.18
        _add_sculpted_taillamps(m, spec, bw_r * 0.50, bw_r * 0.94, tl_y0, tl_y1,
                                spec.tail_plan_z, lod, vertical=False)

    # Rear plate pocket & tailgate/boot accent
    y_pr = by_r1 + (0.22 if not spec.panel_van else 0.34)
    _add_plate_pocket(m, spec, y_pr, spec.tail_plan_z(0.0) - 0.032, -1.0, lod)

    # Center High-Mounted Stop Lamp (CHMSL) + subtle roof spoiler on estate & SUV!
    if lod <= 1:
        cz_ch = spec.roof_rear_z - 0.022
        cy_ch = spec.roof_edge_y - 0.040
        if spec.kind in ("estate", "suv"):
            m.box((0.0, spec.roof_edge_y + 0.012, spec.roof_rear_z - 0.045),
                  (spec.roof_half_w(spec.roof_rear_z) * 1.88, 0.055, 0.14), "skin", "paint", bevel=0.012 if lod == 0 else 0.0)
        m.quad((0.14, cy_ch - 0.018, cz_ch), (-0.14, cy_ch - 0.018, cz_ch),
               (-0.14, cy_ch + 0.018, cz_ch), (0.14, cy_ch + 0.018, cz_ch),
               "light_red", "taillamp", (0.0, 0.0, -1.0))

    if lod <= 1:
        m.tube([(spec.exhaust_x, spec.exhaust_y + 0.02, spec.tail_z + 0.32),
                (spec.exhaust_x, spec.exhaust_y, spec.tail_z - 0.04)], 0.028, "plain", "chrome", sides=8 if lod == 0 else 6)

    # 6. Roof rails (estate) & steel expedition roof rack (SUV) — keep what is good!
    if spec.roof_rails and lod <= 2:
        z0, z1 = spec.roof_rear_z + 0.22, spec.ws_top_z - 0.16
        for h in (-1.0, 1.0):
            rx = spec.roof_half_w(0.0) * 0.84
            ry0 = spec.roof_y(rx, z0) + 0.048
            ry1 = spec.roof_y(rx, z1) + 0.048
            if lod == 2:
                m.box((h * rx, 0.5 * (ry0 + ry1), 0.5 * (z0 + z1)), (0.032, 0.045, z1 - z0), "plain", "chassis")
            else:
                m.tube([(h * rx, ry0 - 0.044, z0), (h * rx, ry0, z0 + 0.06), (h * rx, ry1, z1 - 0.06), (h * rx, ry1 - 0.044, z1)],
                       0.018, "plain", "chassis", sides=5 if lod == 0 else 4)

    if spec.roof_rack and lod <= 2:
        z0, z1 = spec.roof_rear_z + 0.18, spec.ws_top_z - 0.14
        rx = spec.roof_half_w(0.0) * 0.86
        ry_base = spec.roof_crown_y + 0.022
        ry_top = ry_base + 0.095
        if lod == 2:
            for h in (-1.0, 1.0):
                m.box((h * rx, ry_top, 0.5 * (z0 + z1)), (0.04, 0.08, z1 - z0), "plain", "chassis")
            for z_end in (z0, z1):
                m.box((0.0, ry_top, z_end), (rx * 2.0, 0.08, 0.04), "plain", "chassis")
        else:
            r_tube = 0.017
            sides = 5 if lod == 0 else 4
            for y_bar in ((ry_base, ry_top) if lod == 0 else (ry_top,)):
                for h in (-1.0, 1.0):
                    m.tube([(h * rx, y_bar, z0), (h * rx, y_bar, z1)], r_tube, "plain", "chassis", sides=sides)
                m.tube([(-rx, y_bar, z0), (rx, y_bar, z0)], r_tube, "plain", "chassis", sides=sides)
                m.tube([(-rx, y_bar, z1), (rx, y_bar, z1)], r_tube, "plain", "chassis", sides=sides)
            n_cb = 3 if lod == 0 else 1
            for k in range(n_cb):
                zc = z0 + (z1 - z0) * (k + 0.5) / n_cb
                m.tube([(-rx, ry_base, zc), (rx, ry_base, zc)], 0.014, "plain", "chassis", sides=4)
            for z_st in (z0 + 0.14, 0.5 * (z0 + z1), z1 - 0.14):
                for h in (-1.0, 1.0):
                    ys = spec.roof_y(rx, z_st)
                    m.box((h * rx, 0.5 * (ys + ry_top), z_st), (0.026, ry_top - ys, 0.036), "plain", "chassis")

    _add_door_gaps_and_handles(m, spec, lod)
    _add_mirrors_and_wipers(m, spec, lod)
    _add_interior_cabin(m, spec, lod)
    return m.finish()


def _build_body_lod3(spec: CarSpec, col: bpy.types.Collection) -> bpy.types.Object:
    """Ultra-lean <= 90 tri (total with 4 wheels + snow cap) LOD3 silhouette with exact proportions."""
    m = TrafficMesh("body", col)
    hw = spec.half_w * 0.96
    ry = spec.rocker_y
    by_f = spec.hood_front_y
    by_m = spec.waist_y
    by_r = spec.belt_y(spec.tail_z)

    def rect_ring(z: float, w: float, y0: float, y1: float) -> list[tuple[float, float, float]]:
        return [(-w * 0.94, y0, z), (w * 0.94, y0, z), (w, y1, z), (-w, y1, z)]

    hw_nose = spec.bus_hood_half_w() if spec.school_bus else (hw * 0.90)
    rings = [
        rect_ring(spec.tail_z, hw * 0.96, ry, by_r),
        rect_ring(spec.hood_rear_z, hw, ry, by_m),
        rect_ring(spec.nose_z, hw_nose, ry, by_f),
    ]
    for seg in range(2):
        r0, r1 = rings[seg], rings[seg + 1]
        m.quad(r0[3], r1[3], r1[0], r0[0], "skin", "paint", (-1.0, 0.0, 0.0))
        m.quad(r1[1], r1[2], r0[2], r0[1], "skin", "paint", (1.0, 0.0, 0.0))
        m.quad(r0[2], r1[2], r1[3], r0[3], "skin", "paint", (0.0, 1.0, 0.0))
    m.quad(rings[0][0], rings[0][1], rings[0][2], rings[0][3], "skin", "paint", (0.0, 0.0, -1.0))
    m.quad(rings[2][1], rings[2][0], rings[2][3], rings[2][2], "skin", "paint", (0.0, 0.0, 1.0))

    rw = spec.roof_half_w(0.0)
    gw = hw * 0.92
    z_gb = spec.trunk_front_z
    z_gf = spec.hood_rear_z
    z_tb = spec.roof_rear_z
    z_tf = spec.ws_top_z
    yb = spec.waist_y - 0.02
    yt = spec.roof_crown_y
    side_m = ("skin", "paint") if spec.panel_van else ("visor", "interior")
    m.quad((-gw, yb, z_gb), (-gw, yb, z_gf), (-rw, yt, z_tf), (-rw, yt, z_tb), side_m[0], side_m[1], (-1.0, 0.15, 0.0))
    m.quad((gw, yb, z_gf), (gw, yb, z_gb), (rw, yt, z_tb), (rw, yt, z_tf), side_m[0], side_m[1], (1.0, 0.15, 0.0))
    m.quad((-gw, yb, z_gf), (gw, yb, z_gf), (rw, yt, z_tf), (-rw, yt, z_tf), "visor", "interior", (0.0, 0.4, 1.0))
    m.quad((gw, yb, z_gb), (-gw, yb, z_gb), (-rw, yt, z_tb), (rw, yt, z_tb), side_m[0], side_m[1], (0.0, 0.25, -1.0))
    m.quad((-rw, yt, z_tb), (rw, yt, z_tb), (rw, yt, z_tf), (-rw, yt, z_tf), "skin", "paint", (0.0, 1.0, 0.0))

    ly_f = spec.rocker_y + (by_f - spec.rocker_y) * 0.62
    ly_r = spec.rocker_y + (by_r - spec.rocker_y) * 0.68
    lx = hw_nose * 0.66
    lxr = hw * 0.70
    for h in (-1.0, 1.0):
        m.quad((h * (lx - 0.14), ly_f - 0.07, spec.nose_z + 0.01),
               (h * (lx + 0.14), ly_f - 0.07, spec.nose_z + 0.01),
               (h * (lx + 0.14), ly_f + 0.07, spec.nose_z + 0.01),
               (h * (lx - 0.14), ly_f + 0.07, spec.nose_z + 0.01),
               "light_white", "headlamp", (0.0, 0.0, 1.0))
        m.quad((h * (lxr + 0.14), ly_r - 0.07, spec.tail_z - 0.01),
               (h * (lxr - 0.14), ly_r - 0.07, spec.tail_z - 0.01),
               (h * (lxr - 0.14), ly_r + 0.07, spec.tail_z - 0.01),
               (h * (lxr + 0.14), ly_r + 0.07, spec.tail_z - 0.01),
               "light_red", "taillamp", (0.0, 0.0, -1.0))
    return m.finish()


# =============================================================================
# DRIVER + PASSENGER (DARK SHAPE WITH LIGHT FACE BEHIND TINTED GLASS!)
# =============================================================================

def _add_person_silhouette(m: TrafficMesh, x: float, y: float, z: float, lod: int, hands_on_wheel: bool) -> None:
    """Seated dark winter coat silhouette with a clearly readable light face & dark knit cap/hair."""
    # Dark parka torso + shoulders
    m.box((x, y + 0.28, z - 0.02), (0.42, 0.44, 0.22), "plain", "driver",
          bevel=0.042 if lod == 0 else 0.0, rot_car=(-0.12, 0.0, 0.0))
    # Neck
    if lod == 0:
        m.box((x, y + 0.52, z - 0.01), (0.11, 0.08, 0.11), "plain", "driver_face")
    # Head: warm LIGHT face front + dark hair/beanie top & back!
    m.box((x, y + 0.64, z + 0.015), (0.165, 0.195, 0.155), "plain", "driver_face", bevel=0.036 if lod == 0 else 0.0)
    m.box((x, y + 0.72, z - 0.020), (0.180, 0.115, 0.195), "plain", "driver_hair", bevel=0.030 if lod == 0 else 0.0)
    if lod == 0:
        m.box((x, y + 0.64, z - 0.065), (0.175, 0.165, 0.070), "plain", "driver_hair", bevel=0.020)
    if hands_on_wheel and lod == 0:
        for sh in (-1.0, 1.0):
            m.tube([(x + sh * 0.20, y + 0.38, z + 0.04), (x + sh * 0.15, y + 0.38, z + 0.36)],
                   [0.052, 0.040], "plain", "driver", sides=5)


def _build_driver(spec: CarSpec, lod: int, col: bpy.types.Collection) -> bpy.types.Object:
    if lod >= 2:
        emp = bpy.data.objects.new("driver", None)
        col.objects.link(emp)
        return emp
    m = TrafficMesh("driver", col)
    _add_person_silhouette(m, spec.driver_x, spec.driver_y, spec.driver_z, lod, hands_on_wheel=True)
    return m.finish()


def _build_passenger(spec: CarSpec, lod: int, col: bpy.types.Collection) -> bpy.types.Object:
    if lod >= 2:
        emp = bpy.data.objects.new("passenger", None)
        col.objects.link(emp)
        return emp
    m = TrafficMesh("passenger", col)
    if spec.school_bus:
        riders = ((-0.74, 0.65), (0.74, -0.95), (-0.74, -2.85)) if lod == 0 else ((-0.74, 0.65),)
        for rx, rz in riders:
            _add_person_silhouette(m, rx, spec.floor_y + 0.60, rz, lod, hands_on_wheel=False)
    else:
        _add_person_silhouette(m, -spec.driver_x, spec.driver_y - 0.02, spec.driver_z - 0.04, lod, hands_on_wheel=False)
    return m.finish()


# =============================================================================
# THICK ROUNDED SNOW LID (10-20 CM WITH ORGANIC BROKEN OVERHANGING EDGE!)
# =============================================================================

def _build_snow_cap(spec: CarSpec, lod: int, col: bpy.types.Collection) -> bpy.types.Object:
    """Thick rounded 10-20 cm wind-drifted snow lid with a soft organic broken overhanging edge
    on roof, bonnet, and boot (keeping windscreen clear so frost + scraped patch read cleanly!).
    """
    m = TrafficMesh("snow_cap", col)

    def add_thick_lid(
        z0: float,
        z1: float,
        y_fn: Callable[[float, float], float],
        hw_fn: Callable[[float], float],
        depth: float,
        nx: int,
        nz: int,
        seed_off: float = 0.0,
    ) -> None:
        if z1 <= z0 + 0.22 or depth <= 0.02:
            return
        # Build a pillowy dome with a real thick rounded vertical rim (broken organic edge!)
        # Top surface + rounded perimeter skirt tucked 2 cm down over the edge!
        pts: list[list[tuple[float, float, float]]] = []
        # Profile rings along iz: extra edge rings at 0.06 & 0.94 give a plump 10-20 cm pillow lip!
        if nz >= 6:
            vz_list = [0.0, 0.06, 0.16, 0.34, 0.52, 0.70, 0.84, 0.94, 1.0]
        elif nz >= 3:
            vz_list = [0.0, 0.12, 0.50, 0.88, 1.0]
        else:
            vz_list = [0.0, 0.50, 1.0]

        if nx >= 6:
            vx_list = [0.0, 0.07, 0.18, 0.36, 0.50, 0.64, 0.82, 0.93, 1.0]
        elif nx >= 3:
            vx_list = [0.0, 0.14, 0.50, 0.86, 1.0]
        else:
            vx_list = [0.0, 0.50, 1.0]

        for iz, vz in enumerate(vz_list):
            z_base = z0 + (z1 - z0) * vz
            # Steep rounded pillow profile (rises rapidly from edge -> full 10-20 cm thickness!)
            ez = math.sin(math.pi * vz) ** 0.42
            row = []
            for ix, vx in enumerate(vx_list):
                u = -1.0 + 2.0 * vx
                ex = math.sin(math.pi * vx) ** 0.42
                on_edge = (ix in (0, len(vx_list) - 1)) or (iz in (0, len(vz_list) - 1))
                # Organic irregular broken edge waviness in plan view (+/- 3.5 cm)!
                edge_break = 0.032 * math.sin(5.4 * z_base + 3.1 * u + seed_off) + 0.018 * math.cos(11.3 * z_base - 4.7 * u + seed_off)
                hw = hw_fn(z_base) + 0.025 + edge_break
                x = u * hw
                z = z_base + (0.028 * math.sin(4.3 * u + seed_off) if iz in (0, len(vz_list) - 1) else 0.0)
                zc = clamp(z, z0, z1)
                xc = clamp(x, -hw_fn(zc), hw_fn(zc))
                y_surf = y_fn(xc, zc)
                if on_edge:
                    # Tuck broken outer edge cleanly down by 1.8 cm onto the body/gutter so lid looks solid & heavy!
                    y = y_surf - 0.018
                else:
                    lump = 1.0 + 0.14 * math.sin(3.3 * zc + 2.4 * u + seed_off) + 0.07 * math.cos(6.8 * zc - 3.9 * u)
                    y = y_surf + depth * min(ex, ez) * lump
                row.append((x, y, z))
            pts.append(row)
        m.grid(pts, "seat", "snow_cap", smooth=True, out_dir=(0.0, 1.0, 0.0))

    if lod == 3:
        rw = spec.roof_half_w(0.0) * 0.94
        z0, z1 = spec.roof_rear_z + 0.10, spec.ws_top_z - 0.10
        yt = spec.roof_crown_y + spec.snow_roof * 0.88
        m.quad((-rw, yt, z0), (rw, yt, z0), (rw, yt, z1), (-rw, yt, z1), "seat", "snow_cap", (0.0, 1.0, 0.0))
        return m.finish()

    if lod == 2:
        rw = spec.roof_half_w(0.0) * 0.94
        z0, z1 = spec.roof_rear_z + 0.08, spec.ws_top_z - 0.08
        yt = spec.roof_crown_y + spec.snow_roof * 0.88
        m.quad((-rw, yt, z0), (rw, yt, z0), (rw, yt, z1), (-rw, yt, z1), "seat", "snow_cap", (0.0, 1.0, 0.0))
        return m.finish()

    nx = 6 if lod == 0 else 2
    nz_r = 6 if lod == 0 else (2 if lod == 1 else 1)
    nz_h = 4 if lod == 0 else 1

    # 1. Roof thick rounded snow lid (for pickup: cab roof + bed cap roof!)
    if spec.kind == "work_pickup" and spec.bed_cap:
        add_thick_lid(spec.gh_rear_top_z + 0.03, spec.ws_top_z - 0.03, spec.roof_y,
                      lambda z: spec.roof_half_w(z) * 0.96, spec.snow_roof, nx=nx, nz=max(3, nz_r - 2), seed_off=0.5)
        w_cap = spec.flank_x(spec.waist_y, spec.tail_z, with_flare=False) - spec.tumblehome * 0.92
        add_thick_lid(spec.tail_z + 0.14, spec.bed_front_z - 0.08,
                      lambda x, z: spec.cap_roof_y - 0.055 * (abs(x) / max(w_cap, 0.2)) ** 2.2,
                      lambda z: w_cap * 0.96, spec.snow_roof * 1.05, nx=nx, nz=max(3, nz_r - 2), seed_off=2.1)
    else:
        add_thick_lid(spec.gh_rear_top_z + 0.04, spec.ws_top_z - 0.04, spec.roof_y,
                      lambda z: spec.roof_half_w(z) * 0.97, spec.snow_roof, nx=nx, nz=nz_r, seed_off=0.7)

    # 2. Bonnet thick rounded snow lid
    hw_h_fn = (lambda z: spec.bus_hood_half_w() * 0.94) if spec.school_bus else (
        lambda z: spec.flank_x(spec.belt_y(z), z, with_flare=False) * 0.93
    )
    add_thick_lid(spec.hood_rear_z + 0.05, spec.nose_z - 0.07, spec.hood_y, hw_h_fn,
                  spec.snow_hood, nx=nx, nz=nz_h, seed_off=1.9)

    # 3. Saloon boot thick rounded snow lid!
    if spec.kind == "saloon" and lod <= 1:
        add_thick_lid(spec.tail_z + 0.06, spec.trunk_front_z - 0.03, spec.trunk_lid_y,
                      lambda z: spec.flank_x(spec.belt_y(z), z, with_flare=False) * 0.92,
                      spec.snow_hood * 0.95, nx=nx, nz=max(3, nz_h), seed_off=3.4)

    return m.finish()


# =============================================================================
# COMPACT QUANTIZED GLB WRITER (MATCHING guns-models/src/glb.rs)
# =============================================================================

def _extract_mesh_primitives(obj: bpy.types.Object) -> tuple[float, dict[str, Any]]:
    me = obj.data
    me.calc_loop_triangles()
    uv_layer = me.uv_layers.active.data if me.uv_layers.active else None

    verts = me.vertices
    corner_normals = me.corner_normals
    max_abs = 1e-4

    pos_list: list[tuple[float, float, float]] = []
    nrm_list: list[tuple[float, float, float]] = []
    uv_list: list[tuple[float, float]] = []
    vmap: dict[tuple, int] = {}
    mat_indices: dict[str, list[int]] = {}

    for tri in me.loop_triangles:
        mat_idx = tri.material_index
        mname = me.materials[mat_idx].name.split(".", 1)[0] if mat_idx < len(me.materials) and me.materials[mat_idx] else "plain"
        idx_out = mat_indices.setdefault(mname, [])
        for li in tri.loops:
            vi = me.loops[li].vertex_index
            co = verts[vi].co
            gx, gy, gz = float(co.x), float(co.z), float(-co.y)
            max_abs = max(max_abs, abs(gx), abs(gy), abs(gz))
            cn = corner_normals[li].vector
            nx, ny, nz = float(cn.x), float(cn.z), float(-cn.y)
            nl = math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0
            nx, ny, nz = nx / nl, ny / nl, nz / nl
            if uv_layer is not None:
                u, v = uv_layer[li].uv
                uv = (float(u), float(1.0 - v))
            else:
                uv = (0.5, 0.5)
            key = (round(gx * 2000), round(gy * 2000), round(gz * 2000),
                   round(nx * 24), round(ny * 24), round(nz * 24),
                   round(uv[0] * 512), round(uv[1] * 512))
            idx = vmap.get(key)
            if idx is None:
                idx = len(pos_list)
                vmap[key] = idx
                pos_list.append((gx, gy, gz))
                nrm_list.append((nx, ny, nz))
                uv_list.append(uv)
            idx_out.append(idx)

    size_m = max_abs * 1.0001
    pos_i16 = np.clip(np.round(np.asarray(pos_list, dtype=np.float32) / size_m * 32767.0), -32767, 32767).astype("<i2")
    nrm_i8 = np.clip(np.round(np.asarray(nrm_list, dtype=np.float32) * 127.0), -127, 127).astype("<i1")
    uv_u16 = np.clip(np.round(np.clip(np.asarray(uv_list, dtype=np.float32), 0.0, 1.0) * 65535.0), 0, 65535).astype("<u2")
    prims = [(mname, np.asarray(idxs, dtype="<u2")) for mname, idxs in mat_indices.items() if idxs]
    return size_m, {"pos": pos_i16, "nrm": nrm_i8, "uv": uv_u16, "prims": prims}


def _write_glb(objs: list[bpy.types.Object], out_path: Path, share_rear_wheels: bool = True) -> int:
    bin_buf = bytearray()
    buffer_views: list[dict] = []
    accessors: list[dict] = []
    materials_out: list[dict] = []
    mat_idx_map: dict[str, int] = {}
    meshes_out: list[dict] = []
    nodes_out: list[dict] = []

    def get_mat(name: str) -> int:
        if name not in mat_idx_map:
            mat_idx_map[name] = len(materials_out)
            materials_out.append({"name": name})
        return mat_idx_map[name]

    def add_acc(raw: bytes, count: int, ctype: int, shape: str, target: int) -> int:
        while len(bin_buf) % 4:
            bin_buf.append(0)
        bv_idx = len(buffer_views)
        buffer_views.append({"buffer": 0, "byteOffset": len(bin_buf), "byteLength": len(raw), "target": target})
        bin_buf.extend(raw)
        accessors.append({"bufferView": bv_idx, "componentType": ctype, "count": count, "type": shape})
        return len(accessors) - 1

    total_tris = 0
    shared_wheel_mesh: dict[str, tuple[int, float, int]] = {}
    for obj in objs:
        nname = obj.name.split(".", 1)[0]
        node: dict[str, Any] = {"name": nname}
        loc = obj.location
        gl_t = [float(loc.x), float(loc.z), float(-loc.y)]
        if any(abs(v) > 1e-6 for v in gl_t):
            node["translation"] = [round(v, 5) for v in gl_t]
        if obj.type == "MESH" and len(obj.data.polygons) > 0:
            alias = ({"wheel_rl": "wheel_fl", "wheel_rr": "wheel_fr"}.get(nname) if share_rear_wheels else None)
            if alias is not None and alias in shared_wheel_mesh:
                m_idx, s_m, w_tris = shared_wheel_mesh[alias]
                node["mesh"] = m_idx
                node["extras"] = {"size": float(f"{s_m:.6g}")}
                total_tris += w_tris
            else:
                size_m, data = _extract_mesh_primitives(obj)
                attrs = {
                    "POSITION": add_acc(data["pos"].tobytes(), len(data["pos"]), 5122, "VEC3", 34962),
                    "NORMAL": add_acc(data["nrm"].tobytes(), len(data["nrm"]), 5120, "VEC3", 34962),
                    "TEXCOORD_0": add_acc(data["uv"].tobytes(), len(data["uv"]), 5123, "VEC2", 34962),
                }
                out_prims = []
                node_tris = 0
                for mname, idx_u16 in data["prims"]:
                    node_tris += len(idx_u16) // 3
                    out_prims.append({
                        "attributes": attrs,
                        "indices": add_acc(idx_u16.tobytes(), len(idx_u16), 5123, "SCALAR", 34963),
                        "material": get_mat(mname),
                    })
                total_tris += node_tris
                m_idx = len(meshes_out)
                node["mesh"] = m_idx
                node["extras"] = {"size": float(f"{size_m:.6g}")}
                meshes_out.append({"name": nname, "primitives": out_prims})
                if nname in ("wheel_fl", "wheel_fr"):
                    shared_wheel_mesh[nname] = (m_idx, size_m, node_tris)
        nodes_out.append(node)

    while len(bin_buf) % 4:
        bin_buf.append(0)
    gltf = {
        "asset": {"version": "2.0", "generator": "guns-only workshop/body/traffic_body.py"},
        "scene": 0,
        "scenes": [{"nodes": list(range(len(nodes_out)))}],
        "nodes": nodes_out,
        "meshes": meshes_out,
        "materials": materials_out,
        "bufferViews": buffer_views,
        "accessors": accessors,
        "buffers": [{"byteLength": len(bin_buf)}],
    }
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(json_bytes) % 4:
        json_bytes += b" "
    total_len = 12 + 8 + len(json_bytes) + 8 + len(bin_buf)
    header = struct.pack("<III", 0x46546C67, 2, total_len)
    jchunk = struct.pack("<II", len(json_bytes), 0x4E4F534A) + json_bytes
    bchunk = struct.pack("<II", len(bin_buf), 0x004E4942) + bytes(bin_buf)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(header + jchunk + bchunk)
    return total_tris


def assemble_vehicle(spec: CarSpec, lod: int) -> list[bpy.types.Object]:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    col = bpy.data.collections.new(spec.name)
    bpy.context.scene.collection.children.link(col)

    objs: list[bpy.types.Object] = []
    if lod == 3:
        objs.append(_build_body_lod3(spec, col))
    elif spec.school_bus:
        objs.append(_build_school_bus(spec, lod, col))
    elif spec.kind == "work_pickup":
        body_obj, cap_obj = _build_work_pickup_and_cap(spec, lod, col)
        objs.append(body_obj)
        objs.append(cap_obj)
    else:
        objs.append(_build_body_closed_shell(spec, lod, col))

    # 4 animated wheels pivoted at exact axle hubs (bottom touches exact Y = 0.000!)
    wheel_specs = [
        ("wheel_fl", (-spec.half_track, spec.tyre_r, spec.axle_f), -1),
        ("wheel_fr", ( spec.half_track, spec.tyre_r, spec.axle_f),  1),
        ("wheel_rl", (-spec.half_track, spec.tyre_r, spec.axle_r), -1),
        ("wheel_rr", ( spec.half_track, spec.tyre_r, spec.axle_r),  1),
    ]
    for wname, hub, side in wheel_specs:
        objs.append(_build_wheel(spec, wname, hub, side, lod, col))

    objs.append(_build_driver(spec, lod, col))
    objs.append(_build_passenger(spec, lod, col))
    objs.append(_build_snow_cap(spec, lod, col))

    if lod == 0:
        locs = {
            "loc_axle_f": (0.0, spec.tyre_r, spec.axle_f),
            "loc_axle_r": (0.0, spec.tyre_r, spec.axle_r),
            "loc_headlamp_l": (-spec.half_w * 0.72, spec.hood_front_y - 0.12, spec.nose_z),
            "loc_headlamp_r": ( spec.half_w * 0.72, spec.hood_front_y - 0.12, spec.nose_z),
            "loc_taillamp_l": (-spec.half_w * 0.80, spec.belt_y(spec.tail_z) - 0.14, spec.tail_z),
            "loc_taillamp_r": ( spec.half_w * 0.80, spec.belt_y(spec.tail_z) - 0.14, spec.tail_z),
        }
        for lname, pos in locs.items():
            emp = bpy.data.objects.new(lname, None)
            emp.location = v_c2b(*pos)
            col.objects.link(emp)
            objs.append(emp)

    return objs


# =============================================================================
# FAST 640x360 GREY-CLAY STUDIO PREVIEW & PAINTED PREVIEW
# =============================================================================

def _setup_studio_scene(res_x: int, res_y: int, samples: int) -> tuple[bpy.types.Object, bpy.types.Camera]:
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x = res_x
    scene.render.resolution_y = res_y
    scene.view_settings.view_transform = "AgX"

    world = bpy.data.worlds.new("StudioSky")
    scene.world = world
    world.use_nodes = True
    wn, wl = world.node_tree.nodes, world.node_tree.links
    wn.clear()
    wout = wn.new("ShaderNodeOutputWorld")
    bg = wn.new("ShaderNodeBackground")
    bg.inputs["Strength"].default_value = 0.22
    sky = wn.new("ShaderNodeTexSky")
    sky.sky_type = "MULTIPLE_SCATTERING"
    sky.sun_elevation = math.radians(28.0)
    sky.sun_rotation = math.radians(128.0)
    wl.new(sky.outputs["Color"], bg.inputs["Color"])
    wl.new(bg.outputs["Background"], wout.inputs["Surface"])

    bpy.ops.mesh.primitive_plane_add(size=45.0, location=(0.0, 0.0, 0.0))
    ground = bpy.context.active_object
    gmat = bpy.data.materials.new("_studio_ground")
    gmat.use_nodes = True
    gmat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.14, 0.15, 0.17, 1.0)
    gmat.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.85
    ground.data.materials.append(gmat)

    cam_d = bpy.data.cameras.new("Cam")
    cam = bpy.data.objects.new("Cam", cam_d)
    scene.collection.objects.link(cam)
    scene.camera = cam
    return cam, cam_d


def _render_clay(spec: CarSpec, out_dir: Path) -> None:
    """Fast 640x360 plain grey-clay renders from front quarter, side, and back quarter."""
    out_dir.mkdir(parents=True, exist_ok=True)
    for mat in bpy.data.materials:
        mat.use_nodes = True
        ns, ls = mat.node_tree.nodes, mat.node_tree.links
        ns.clear()
        out = ns.new("ShaderNodeOutputMaterial")
        bsdf = ns.new("ShaderNodeBsdfPrincipled")
        ls.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
        mn = mat.name.split(".", 1)[0]
        if mn == "canopy_glass":
            bsdf.inputs["Base Color"].default_value = (0.09, 0.10, 0.12, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.12
            if "Alpha" in bsdf.inputs:
                bsdf.inputs["Alpha"].default_value = 0.62
        elif mn == "hud_glass":
            bsdf.inputs["Base Color"].default_value = (0.75, 0.78, 0.82, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.08
            if "Alpha" in bsdf.inputs:
                bsdf.inputs["Alpha"].default_value = 0.22
        elif mn == "tyre":
            bsdf.inputs["Base Color"].default_value = (0.14, 0.14, 0.15, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.80
        elif mn == "skin":
            bsdf.inputs["Base Color"].default_value = (0.48, 0.49, 0.51, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.46
        else:
            bsdf.inputs["Base Color"].default_value = (0.28, 0.29, 0.31, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.58

    cam, cam_d = _setup_studio_scene(640, 360, samples=12)
    scene = bpy.context.scene
    snow_obj = bpy.data.objects.get("snow_cap")
    if snow_obj is not None:
        snow_obj.hide_render = True

    dist = max(5.8, spec.length * 1.48)
    h_tgt = spec.height * 0.46
    z_tgt = 0.5 * (spec.nose_z + spec.tail_z)
    for tag, eye_c in (
        ("clay_front34", ( dist * 0.74, h_tgt + spec.height * 0.26, z_tgt + dist * 0.78)),
        ("clay_side",    ( dist * 1.15, h_tgt + 0.06,               z_tgt)),
        ("clay_rear34",  (-dist * 0.74, h_tgt + spec.height * 0.26, z_tgt - dist * 0.78)),
    ):
        eb = v_c2b(*eye_c)
        tb = v_c2b(0.0, h_tgt, z_tgt)
        cam.location = eb
        cam.rotation_euler = (tb - eb).to_track_quat("-Z", "Y").to_euler()
        cam_d.lens = 48.0 if tag != "clay_side" else 50.0
        scene.render.filepath = str(out_dir / f"{spec.name}_{tag}.png")
        bpy.ops.render.render(write_still=True)


def _render_look(spec: CarSpec, atlas_color: Path, out_dir: Path) -> None:
    """Painted Cycles studio preview (front34, side, rear34 with snow lid) of LOD0."""
    out_dir.mkdir(parents=True, exist_ok=True)
    img = bpy.data.images.load(str(atlas_color)) if atlas_color.exists() else None
    paint_hex = spec.default_paint_hex.lstrip("#")
    pr, pg, pb = [(int(paint_hex[i:i + 2], 16) / 255.0) ** 2.2 for i in (0, 2, 4)]

    for mat in bpy.data.materials:
        mat.use_nodes = True
        ns, ls = mat.node_tree.nodes, mat.node_tree.links
        ns.clear()
        out = ns.new("ShaderNodeOutputMaterial")
        bsdf = ns.new("ShaderNodeBsdfPrincipled")
        ls.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
        mn = mat.name.split(".", 1)[0]
        if mn == "skin":
            bsdf.inputs["Base Color"].default_value = (pr, pg, pb, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.20
            bsdf.inputs["Metallic"].default_value = 0.24
            if "Coat Weight" in bsdf.inputs:
                bsdf.inputs["Coat Weight"].default_value = 1.0
                bsdf.inputs["Coat Roughness"].default_value = 0.04
        elif mn in ("canopy_glass", "hud_glass"):
            bsdf.inputs["Base Color"].default_value = (0.04, 0.06, 0.08, 1.0) if mn == "canopy_glass" else (0.9, 0.94, 0.98, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.04
            if "Alpha" in bsdf.inputs:
                bsdf.inputs["Alpha"].default_value = 0.50 if mn == "canopy_glass" else 0.22
        elif mn == "seat":
            bsdf.inputs["Base Color"].default_value = (0.86, 0.90, 0.95, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.85
        elif mn == "light_red":
            bsdf.inputs["Base Color"].default_value = (0.65, 0.02, 0.01, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.12
        elif mn == "light_green":
            bsdf.inputs["Base Color"].default_value = (0.85, 0.28, 0.02, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.12
        elif mn == "light_white":
            bsdf.inputs["Base Color"].default_value = (0.92, 0.93, 0.90, 1.0)
            bsdf.inputs["Roughness"].default_value = 0.08
            bsdf.inputs["Metallic"].default_value = 0.75
        elif img is not None:
            tex = ns.new("ShaderNodeTexImage")
            tex.image = img
            ls.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
            bsdf.inputs["Roughness"].default_value = 0.75 if mn == "tyre" else 0.45

    cam, cam_d = _setup_studio_scene(640, 360, samples=16)
    scene = bpy.context.scene
    dist = max(5.0, spec.length * 1.22)
    h_tgt = spec.height * 0.46
    snow_obj = bpy.data.objects.get("snow_cap")
    drv_obj = bpy.data.objects.get("driver")
    pax_obj = bpy.data.objects.get("passenger")
    for tag, eye_c, show_snow in (
        ("front34", ( dist * 0.74, h_tgt + spec.height * 0.28,  dist * 0.78), False),
        ("rear34",  (-dist * 0.74, h_tgt + spec.height * 0.28, -dist * 0.78), True),
    ):
        if snow_obj is not None:
            snow_obj.hide_render = not show_snow
        if drv_obj is not None:
            drv_obj.hide_render = show_snow
        if pax_obj is not None:
            pax_obj.hide_render = show_snow
        eb = v_c2b(*eye_c)
        tb = v_c2b(0.0, h_tgt, 0.0)
        cam.location = eb
        cam.rotation_euler = (tb - eb).to_track_quat("-Z", "Y").to_euler()
        cam_d.lens = 48.0
        scene.render.filepath = str(out_dir / f"{spec.name}_{tag}.png")
        bpy.ops.render.render(write_still=True)


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--layouts-dir", required=True)
    parser.add_argument("--out-dir", required=True)
    parser.add_argument("--vehicles", nargs="+", required=True)
    parser.add_argument("--look-dir", default="")
    parser.add_argument("--clay-dir", default="")
    parser.add_argument("--clay-only", action="store_true", help="Only build LOD0 and render grey clay (skip GLB writes)")
    args = parser.parse_args(argv)

    layouts_dir = Path(args.layouts_dir)
    out_dir = Path(args.out_dir)

    for name in args.vehicles:
        cfg = tomllib.loads((layouts_dir / f"{name}.toml").read_text())
        spec = CarSpec(cfg)
        if args.clay_only:
            objs = assemble_vehicle(spec, 0)
            tris = sum(len(o.data.polygons) * 2 for o in objs if o.type == "MESH")
            print(f"[traffic_body] {name:12s} clay lod0 approx tris={tris}")
            _render_clay(spec, Path(args.clay_dir or (ROOT / "core/target/traffic_clay")))
            continue

        counts = []
        sizes = []
        for lod in (0, 1, 2, 3):
            objs = assemble_vehicle(spec, lod)
            glb_path = out_dir / f"traffic_{name}_lod{lod}.glb"
            tris = _write_glb(objs, glb_path, share_rear_wheels=not spec.dual_rear_wheels)
            counts.append(tris)
            sizes.append(glb_path.stat().st_size / 1e3)
            if lod == 0 and args.clay_dir:
                _render_clay(spec, Path(args.clay_dir))
            if lod == 0 and args.look_dir:
                _render_look(spec, out_dir / "traffic_color.webp", Path(args.look_dir))
        print(f"[traffic_body] {name:12s}: tris={counts} (limits [6000,1500,400,90]) | kB={[round(s,1) for s in sizes]}")
        for lod, tris in enumerate(counts):
            limit = LOD_LIMITS[lod]
            assert tris <= limit, f"{name} lod{lod}: {tris} tris > limit {limit}"
    return 0


if __name__ == "__main__":
    idx = sys.argv.index("--") + 1 if "--" in sys.argv else len(sys.argv)
    raise SystemExit(main(sys.argv[idx:]))
