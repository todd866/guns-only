title: Clear the bonnet view and break up the stripes on gravel
area: world
rank: 94
size: 1h
state: underway
needs: rally-tail
skills: graphics rust
files: core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-render/src/shaders/life/body.wgsl
branch: native-rally-road
---

## Why

The four lamps block the apex from the driving seat. In the hairpin four smooth stripes run the length of the bend.
The gravel beside them looks evenly raked to the edge of the road.

## Good looks like

Seat the four spots in the grille, clear of the slats. Keep the centre of each wheel path where the tyres find grip. Show
loose chips gathered to either side and washed across parts of the
line. Let the verge break into clumps. Reuse the existing filtered
textures and leave gravel airstrips alone.

## Prove it

Compare the same stage in the driver's seat and from behind the car.
Check the stones near the wheels from below the rear wing. Run the
full gate.

- drive OUT 960x540 seward panels rally night
- rally OUT 1152x648 cockpit
- rally OUT 1152x648
- rally OUT 960x540 chase contact

## Review

At 810 metres the four blue lamp backs used to hide the inside of
the bend. The cockpit now shows the gravel all the way down to the
bonnet. All four spots glow between the headlights at night. The
same stage run reached the finish in both views.

The chase view shows broken edges on the packed tracks and pale
stones between them. In a 145 by 143 pixel road patch starting at
(720,477) in the hairpin, mean absolute horizontal neighbour
difference rose from 5.98 to 6.82 on an eight-bit grey scale. No
new texture reads or triangles. The grip calculation is unchanged.

All 33 model tests and the full gate passed. Pictures were rendered
offscreen in software.
