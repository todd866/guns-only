# Guns Only core

Everything that is not a platform shell, in Rust, with its rules modelled in Lean. The shells in
`../apps` pass input in and hand over a surface and an audio buffer. They contain no game.

| Crate | What it owns |
| --- | --- |
| `guns-core` | Deterministic maths, input types, and `Frame`: the one thing the presentation reads |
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

## Working without a graphics card

`./gpu-env COMMAND` runs a command on a software device. For example:

    cargo build --profile quick -p guns-tools
    ./gpu-env target/quick/guns shot /tmp/out.png 1280x720
