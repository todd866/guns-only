title: Read the slope from snow and shadow
area: world
rank: 67
size: 2h
state: done
branch: job/alpine-light
needs: alpine-polish
skills: rust, flight
files: core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl
---
## Why

Large flat triangles obscure the pitch of the run and make the inlet hard to distinguish from rock.

## Good looks like

Snow follows the contours across the whole slope. Cut trails and wooded slopes blend into the mountain. The inlet catches the sky.

## Prove it

Inspect the same park, powder, flight and split views. Recheck the browser on a graphics card.

## Done

On b2571e26, compared 18 renders before and after terrain culling, all byte-identical. Reviewed final snow, ridge, tree, park, machine, wing and split views. Two visibility tests, 14 resort tests and 16 snow physics tests passed. Mac release package and signature verified. Silent Apple Metal browser samples ran near 60 frames per second. Verified charter payment, pass redemption, lost stake, separate balances and chair return. The longer test dropped frames under heavy host load near the chair. Full gate lints and demo passed. Tests reproduced scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot failures also seen on the baseline.
