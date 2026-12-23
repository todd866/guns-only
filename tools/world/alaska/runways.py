"""Step 8. Prints a row of guns_world::maps for each runway in place.py, to be compared with what is there by hand.

Some rows there were put right from the published airport directory: widths, numbers, and the parts at the ends that may
not be landed on.
"""
import re

import numpy as np

from frame import load
from place import RUNWAYS, VARIATION

strips = load("strips")
for name, middle, lit, paving in RUNWAYS:
    s = min(strips, key=lambda s: np.hypot(*((s["start"] + s["end"]) / 2 - middle)))
    d = s["end"] - s["start"]
    heading = np.degrees(np.arctan2(d[0], d[1])) % 360

    def off(end):
        """How far the number of an end is from the way the survey's line runs, in tens of degrees."""
        return abs((float(re.sub(r"\D", "", end)) - (heading - VARIATION) / 10 + 18) % 36 - 18)

    ends = [e.strip() for e in (s["ref"] or "18/36").split("/")]
    first, second = (f'"{e.zfill(2) if e.isdigit() else e}"' for e in sorted(ends, key=off))
    print(f'strip("{name}", [{first}, {second}], v3({s["start"][0]:.1f}, {s["level"]:.1f}, {s["start"][1]:.1f}), {heading:.2f}, {s["length"]:.0f}.0, {s["width"]:.1f}, Paving::{paving}, {str(lit).lower()}),')
