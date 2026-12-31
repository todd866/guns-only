title: Let the following tyres feel a fresh line on gravel
area: world
rank: 96
size: 2h
state: underway
needs: rally-traces
skills: rust lean
files: core/crates/guns-app/src/wheels/trail.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-app/src/wheels/sea.rs core/crates/guns-world/src/gravel.rs core/lean/Gravel.lean core/crates/guns-world/src/gravel_limits.rs
branch: native-rally-road
---

## Why

The tyres throw stones and draw tracks but the road feels just as
loose when a rear wheel follows the front or a second car follows
the first.

## Good looks like

Let a loaded rolling tyre compact loose gravel. Avoid giving a locked
rim the same benefit. Keep the existing packed line as the upper
limit on grip. Share the previous tick between the two local drivers.
Keep the ghost independent. Fade with the visible marks and leave
the surveyed road shape and suspension inputs alone.

## Prove it

Compare the index with a full search across cell boundaries and
evictions. Test a raised road, asphalt, slides and expired tracks.
Drive the second car on the first car's line. Compare stops from
72 km/h, repeat the stage with the ghost, check the generated
examples against the proof and run the full gate.

## Review

At 72 km/h the rally car stopped in 25.305 m on a fresh pair of
rolling tracks and 26.491 m after they faded. The companion read
more grip at each of its four tyres. A high-slip wheel left a visible
cut without a grip bonus. The spatial index agreed with the full
search across negative coordinates, overlapping marks and eviction.

The scripted stage and ghost matched at 165.04 s with 294 ticks of
overlapping brake and throttle and no resets. The previous run was
165.16 s. All 19 surface and trail checks, 18 active rally checks,
generated cases and the full gate passed.

The grip increase of up to 0.032 and drag reduction of up to 0.004
are handling choices. The effect follows local simulation history,
including the other couch player. It does not persist across sessions.
