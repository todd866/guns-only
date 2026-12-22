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

Named pictures of aircraft, from the models in `~/.local/state/guns-only/assets/models` or `--models DIR`:

    ./gpu-env target/quick/guns jets chase /tmp/chase.png 1280x720 --detail 0

The scenes are `chase`, `pass`, `below`, `formation`, `far`, `roll`, `flame`, `cockpit-ahead`, `cockpit-left`,
`cockpit-back` and `cockpit-turn`. `exhaust`, `edge`, `crowd` and `high` are places where drawing has gone
wrong before. `steady` measures whether a far jet flickers or changes suddenly.

Textures take a quarter of the memory once packed. Run this again whenever a model's PNG files change:

    cargo build --profile quick -p guns-tools --features bake
    target/quick/guns bake MODELS OUT
    ./gpu-env target/quick/guns jets chase /tmp/chase.png 1280x720 --baked OUT

## Aircraft in the renderer

- Load with `renderer.jets.load` and `load_cockpit`. Until then the world is drawn without them. Give
  them packed textures wherever the device has `TEXTURE_COMPRESSION_ASTC`, and the PNG files elsewhere.
- In the cockpit seat, put the camera at `head::motion(jet).eye(jet, renderer.jets.eye(kind))`.
- Displays: draw into one texture laid out as `models::SCREENS` and hand it to
  `jets.show_on_displays` once.
- A pass that draws the ground adds `jets::ground_shadow_wgsl(group)` to its source, binds
  `jets.ground.group`, and multiplies sunlight by `jet_shadow(p)`.
- The pass that reads the finished scene looks it up at `shimmered(ndc)` from `SHIMMER_WGSL`.
