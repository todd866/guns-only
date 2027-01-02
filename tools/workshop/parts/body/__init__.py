"""Exterior vehicle body parts shelf for the workshop.

All builders author geometry in car-floor metres:
  +X  right
  +Y  up (0 = road contact under static tyres)
  +Z  forward

and convert cleanly to Blender axes (+X left, -Y forward, +Z up) so that
`tools/workshop/finish.py` exports glTF (+X left, +Y up, +Z forward) which
`guns-models` mirrors to exact car-floor axes (+X right, +Y up, +Z forward).
"""

from __future__ import annotations

from .surface import BodyMesh, c2b, v_c2b, flank_x, hood_y, roof_y, arch_cut_y, screen_pt, side_win_pt, rear_win_pt

__all__ = [
    "BodyMesh",
    "c2b",
    "v_c2b",
    "flank_x",
    "hood_y",
    "roof_y",
    "arch_cut_y",
    "screen_pt",
    "side_win_pt",
    "rear_win_pt",
]
