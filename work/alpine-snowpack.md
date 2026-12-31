title: Put the loaded edge into the snow
area: world
rank: 103
size: 3h
state: done
needs: alpine-art
skills: art, rust
files: core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-app/src/wheels/winter/spray.rs core/crates/guns-app/src/wheels/winter/spray/ core/crates/guns-render/src/alpine.rs core/crates/guns-tools/src/drive.rs tools/qa/alpine-snowpack.mjs apps/web/test-alpine.mjs docs/game/alyeska-art.md work/alpine-chase.md
---
## Why

At speed the track can look painted on and the centre of the wake obscures the contact patch.

## Good looks like

Make the channel and raised lip follow the loaded edge. Give groomed and churned snow distinct relief under side light. Thin the spray at the contact point and let the fan build behind it. Filter fine ridges by pixel footprint. Keep the snow in world space.

## Prove it

Use docs/game/alyeska-art.md. Review outside-ski, heel-edge and edge-view followed by the full carve reel. Compare straight, loaded, skidding and airborne frames with the contact telemetry. Check both weathers, two-player cost and stillness at rest.

## Done

08c90ccd and paired test 9ad764b2. Reviewed 15 matched 1080p views, 59 resort shots, both full turns and four skid stops. The outside ski cuts wider than its partner. Powder opens behind the yellow tail and old tracks catch side light. 249 winter, 20 snow physics, 11 renderer and 8 audio tests passed. All seven reference pictures matched. Web and Mac Release built. Silent Apple Metal 3 play checked both weathers, two controllers, take-off, landing, four scoring jumps and chair return. Moving p95 was 18.2 to 18.4 ms at 1366 by 768. Median opaque GPU time rose from 6.88 to 11.60 ms in paired snow. Apple TV unmeasured. Full gate passed lints and demo and repeated the baseline dogfight failures in scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
