"""The workshop's shelf of real-scale cockpit & vehicle parts.

Usage inside Blender Python:
    from tools.workshop import parts
    objs = parts.make("round_gauge", lod="full", diameter_mm=80)
"""

from __future__ import annotations

from typing import Any, Callable

import bpy

from . import controls, instruments, larger, structure
from .common import MM, PartBuilder, recipe_material, set_role, transform_objects

PARTS: dict[str, Callable[..., list[bpy.types.Object]]] = {
    # Instruments
    "round_gauge": instruments.round_gauge,
    "mfd_screen": instruments.mfd_screen,
    "warning_strip": instruments.warning_strip,
    "digital_window": instruments.digital_window,
    "compass": instruments.compass,
    # Controls
    "toggle_switch": controls.toggle_switch,
    "rotary_selector": controls.rotary_selector,
    "knurled_knob": controls.knurled_knob,
    "pointer_knob": controls.pointer_knob,
    "push_button": controls.push_button,
    "lit_push_button": controls.lit_push_button,
    "thumb_wheel": controls.thumb_wheel,
    "circuit_breaker": controls.circuit_breaker,
    "cb_panel": controls.cb_panel,
    "ball_lever": controls.ball_lever,
    "t_handle": controls.t_handle,
    "guarded_handle": controls.guarded_handle,
    "key_switch": controls.key_switch,
    "slider_control": controls.slider_control,
    # Structure & fittings
    "rail_plate": structure.rail_plate,
    "blank_plate": structure.blank_plate,
    "vent_grille": structure.vent_grille,
    "louvre": structure.louvre,
    "grab_handle": structure.grab_handle,
    "hinge": structure.hinge,
    "rivet_row": structure.rivet_row,
    "screw": structure.screw,
    "bracket": structure.bracket,
    "tube_joint": structure.tube_joint,
    "stitched_edge": structure.stitched_edge,
    "panel_seam": structure.panel_seam,
    "hose_clamp": structure.hose_clamp,
    "wire_loom": structure.wire_loom,
    "speaker_grille": structure.speaker_grille,
    "map_pocket": structure.map_pocket,
    "fire_bottle": structure.fire_bottle,
    "seat_belt": structure.seat_belt,
    # Larger assemblies & cabin props
    "stick_grip": larger.stick_grip,
    "throttle_quadrant": larger.throttle_quadrant,
    "cyclic_collective": larger.cyclic_collective,
    "pedals": larger.pedals,
    "steering_wheel": larger.steering_wheel,
    "column_stalks": larger.column_stalks,
    "gear_lever": larger.gear_lever,
    "hand_brake": larger.hand_brake,
    "seat": larger.seat,
    "sun_visor": larger.sun_visor,
    "rearview_mirror": larger.rearview_mirror,
    "door_card": larger.door_card,
    "air_vent": larger.air_vent,
    "radio_unit": larger.radio_unit,
    "heater_controls": larger.heater_controls,
    "glove_box": larger.glove_box,
    "cup_holder": larger.cup_holder,
    "two_way_radio": larger.two_way_radio,
    "thermos": larger.thermos,
    "work_gloves": larger.work_gloves,
    "folded_map": larger.folded_map,
    "rubber_floor_mat": larger.rubber_floor_mat,
    "wiper_arm": larger.wiper_arm,
    "hanging_charm": larger.hanging_charm,
}


def make(part_name: str, lod: str = "full", **options: Any) -> list[bpy.types.Object]:
    """Instantiate a shelf part by name, returning its Blender mesh objects."""
    fn = PARTS.get(part_name)
    if fn is None:
        known = ", ".join(sorted(PARTS))
        raise KeyError(f"Unknown workshop part '{part_name}'. Available: {known}")
    return fn(lod=lod, **options)


def list_parts() -> list[str]:
    return sorted(PARTS.keys())


__all__ = [
    "MM",
    "PARTS",
    "PartBuilder",
    "list_parts",
    "make",
    "recipe_material",
    "set_role",
    "transform_objects",
]
