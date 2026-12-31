# Building vehicles around the player

A metre in the model is a metre on the road. Rust owns mass, suspension, wheel contact, flight response and time. Both platforms use the same model of motion. Verify changes against measured dimensions and handling references. A repeatable run only establishes that the simulation repeats. It does not establish that the simulation is accurate.

## From the seat

The game uses right, up and forward. The Blender review scenes use right, forward and up. The car floor is the origin under the centre of mass. Keep each wheel and needle pivot, the steering column and the driver eye in place. Compare the wheel centres with the axle, track and tyre dimensions in the scene. The flight model's eye must match the aircraft's loc_eye within a millimetre. The cockpit asset is relative to that eye.

From core, run `cargo run --locked --profile quick -p guns-tools --example seats -- OUT`. From the project root, use `blender -b --factory-startup -t 1 --python-exit-code 1 --python tools/art/seats.py -- OUT REVIEW.blend` with the same absolute OUT and a new output file. This builds paired TV and Mac scenes for each car plus the two jet interiors. The script checks six rays per car from the neutral eye to the horizon and the road 25 metres ahead. It compares the two rigs exactly.

Use the generated file as an editable reference. The game does not read this file. Model permanent procedural changes in guns-models or use the existing aircraft GLB path. An edited Blender file needs a reviewed export before the game sees it. Game lighting, dynamic instruments, head motion and flexible parts still need to be inspected in the renderer.

## One physical rig, two levels of detail

Keep cabin additions behind model_at. The TV and distant models retain their budgets. Close Mac detail may add up to 1,200 triangles per cabin part. Compare the same pose with `guns drive OUT 1280x720 seward cabin-tv` and `guns drive OUT 1280x720 seward cabin-mac`. Both captures use equal internal resolution to isolate scene detail. Measure frame time on hardware separately in solo and split screen.

Flight checks use the real airframe locator and project a point four seconds ahead in level flight, climbs, descents and both directions of bank. Test the actual split cameras as well. Never pitch the camera down to keep a ground partner in sight. The small map and bearing marker carry that information.

## Editing the Kodiak rear assembly

Blender 5.2 can round-trip the close pickup tail. From the repository root, create the editable scene once, then use only the second command after editing it. Choose a fresh path for a new scene. The build command recreates the scene from the script.

```sh
blender -b --factory-startup -t 1 --python-exit-code 1 -P tools/art/kodiak.py -- build /tmp/kodiak.blend
blender -b /tmp/kodiak.blend -t 1 --python-exit-code 1 -P tools/art/kodiak.py -- bake
```

Keep mesh objects in the Kodiak collection with a named material from the palette. Baking evaluates modifiers, preserves split normals, and changes coordinates from Blender to the driving rig. The mesh contains two little-endian u16 counts, five bytes per palette entry, ten bytes per vertex (three signed half-millimetre coordinates, three signed normal components, palette index) and u16 triangle indices. It is compiled into guns-models. Preserve the editable source of any changes alongside the bake.

The pickup uses this shell within 28 metres on TV and 52 metres on Mac, measured separately from each camera. The original body covers the distance. The 4,000 triangle close-body ceiling is provisional. The cab, glass, fenders, wheels and driver are separate meshes. Check frame time on a physical device with both trucks in both views before increasing the limit or applying it to other vehicles.

Run the guns-models tests and use `guns drive OUT 1152x648 seward kodiak` to compare the same chase, quarter and rear views. Check stop lights under braking as well. Keep the occupant, camera, wheels and collision geometry tied to the simulation.

## Fighter in the opening and dogfight

The fighter uses the circuit's cockpit and the existing exterior. The
forward sight projects the nose, velocity, pitch ladder, magnetic heading,
calibrated speed, altitude, load and gun cues from the current frame.
Padlock uses the selected aircraft. The front panel uses the same air
data and attitude. The moving cards use incidence and vertical velocity.
The engine strip uses model power and lever position. The left display
shows the actual aileron and stabilator travels from the actuators.
The right display rotates the compass card by magnetic heading. In a
fight the green rectangle marks the nearest runway threshold and the
amber diamond marks the other aircraft. Both use horizontal displacement
relative to the nose. The provisional range scale puts ten kilometres at
the outer ring. On approach the course and glide needles use runway geometry.

The model has no avionics startup, electrical faults, radio receiver,
radar search, fuel consumption or separate engine temperature and oil
systems. The keypad and small switch legends are artwork. The left page
does not switch to a gun camera. The two-engine outline and some control
geometry still reflect the exterior model. Check the actual displays at
both quality settings before release.
