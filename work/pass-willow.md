title: Grow willow in broken beds across the pass
area: world
rank: 95
size: 1h
state: underway
needs: gravel-diff
skills: graphics
files: core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/shaders/land/grass.wgsl core/crates/guns-render/src/shaders/land/land.wgsl core/crates/guns-render/src/shaders/land/north.wgsl
branch: native-driving-cadence
---

## Why

The same dots of orange repeat across the valley and the hillside
above the turn. Their colour changes more by branch than by stand.

## Good looks like

Give the landscape separate open runs of loose stone, low mats of
heath and taller willow beds. Tie autumn colour and ground shadows
to the same pattern, without another texture fetch or a new pass.

## Prove it

Replay Hatcher Pass, check the road edge and both switchbacks from
the seat and behind the car. Compare the five timing marks and the
triangle budget. Build the TV package and run the worker gate.

## Review

The first change left the valley floor nearly empty. The final
placement follows narrower streaks of the terrain sheet and fades
on exposed slopes. The ground and branches share a seasonal palette.
Slabs have a darker buried edge and broken shoulders. Their close
vertices start on the field faces and rise as detail comes in.

Inspected ten software captures from the driver's seat and chase
camera. Both showed the approach boards through the two switchbacks
and the start and finish gates. The two ghost runs matched at 12,
80, 810, 1510 and 3056 m for time, speed, gear and rpm. No new
texture samples or draws. The geometry budget test passed.

A nested mix of abstract floats failed validation before rendering.
The new GPU-free test reproduced it with a line number. After the
fix, both shaders passed for f16 and f32. The worker full gate and
unsigned tvOS Release build passed with 63 matching package files.
Device frame timing and smooth motion still need hardware evidence.
