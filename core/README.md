# Guns Only core

Everything that is not a platform shell, in Rust, with its rules modelled in Lean. The shells in
`../apps` pass input in and hand over a surface and an audio buffer. They contain no game.

| Crate | What it owns |
| --- | --- |
| `guns-core` | Deterministic maths, input types, and `Frame`: the one thing the presentation reads |
| `guns-world` | The terrain pack, and the height and slope of the ground, for the simulation and the picture alike |
| `guns-render` | The picture, through Metal on Apple devices and WebGPU in a browser |
| `guns-tools` | Pictures, film and playtests with no display |

## Conventions

- SI units and radians everywhere. Feet and knots exist only in `guns_core::units` and on the HUD.
- World axes: X east, Y up, Z north. Body axes: X right, Y up, Z forward. Both are left-handed:
  `right = up.cross(forward)`.
- The simulation takes steps of exactly 1/120 s and never reads a clock. It calls maths through
  `guns_core::math`, so every platform gets the same bits; Clippy rejects the platform versions.
- Nothing in the renderer, HUD, camera or sound may change the simulation.
- Models: glTF with +Z forward and +Y up. The loader mirrors X into the left-handed world.
- Shaders: put `FRAME_WGSL`, then `LIGHT_WGSL`, in front of your own source. Positions are relative
  to the eye. Lit surfaces use `sun_light`, `sky_light`, `sky_mirror` and `through_air`, so that all
  of them match the sky.

## The land

- `assets/world/world.gwp` holds the terrain. Its credits are in `ATTRIBUTION.md` beside it and must
  be shown in the game.
- `assets/scenery/scenery.gws` holds trees and buildings. `pack.py` beside it makes it from the
  scenery kit.
- Nothing on the land moves, so the motion of any pixel of it follows from its depth and the two
  cameras.
- `guns land all DIRECTORY` draws every named view; `guns land cost -` times them.

## Working without a graphics card

`./gpu-env COMMAND` runs a command on a software device. For example:

    cargo build --profile quick -p guns-tools
    ./gpu-env target/quick/guns shot /tmp/out.png 1280x720
