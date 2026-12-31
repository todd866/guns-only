# Alyeska at speed

The target is a winter sports film shot on a real mountain. Keep the humour in the guests, the jobs and what happens on the way down. Give the snow, clothing and machinery real scale, weight and wear.

## Before showing a picture

Open the actual game frame at playing size, on its own. Describe the action, where the eye goes and what the player needs to see next. Check the weight and silhouette of the whole person against the equipment and terrain. Would the action make sense to someone who has never seen the game? Watch the seconds on either side of the frame, including the least convincing moment. Fix anything that makes the scene look unintentionally absurd before sharing it as a result.

For example, in the old heel turn at tick 980 the cuff enclosed the boot throughout the bend. From the chase camera the two legs still merged, a glove vanished and the board looked shorter than the boot. That picture failed. Use crops and geometry checks to diagnose a problem after the first look. Compare against the intended action as well as the previous version.

## First playable shot

Start on a board at Refinery Park in low winter sun. Watch a heel edge take weight, ride the first lip, grab Indy and land. Repeat on skis, then from the helmet. In the foreground the glove compresses on the edge. The board cuts through the corduroy and throws a short fan of powder. Beyond the landing, spruce stands break up the run and the inlet separates the valley from the far wall. The rider, lip and landing must be easy to pick out without the overlay.

Use the [winter tram view](https://www.alyeskaresort.com/aerial-tram-winter/) to check the relationship between the ridge, water, glacier and forest. Use the [local trail references](facts.md#winter-at-alyeska) to place landmarks. The game’s park lips, stunt line and crowds are fictional. Build original models and materials, with source and rights recorded for any external work.

Use `park.png` at 1920 × 1080. At fe99f8bd the three dark panels covered about 23% of the picture by bounding area. At 156740cc, the four park checks cover 8.14–8.66%. Keep the text readable at couch distance and the landing in view. Compare camera position and rider height before changing the lens.

## What still gives it away

Use 30dc288b as the current build. Start at playing size. In `outside-ski` the jacket now slopes from the collar to the upper arms. In `windup` the bag still looks rigid against it. In `park` the mitten merges with the knee and board. In `heel-edge` the loaded rail now casts a short shadow, but the boot, binding and cuff still read as one solid block. Beyond the landing the fine dark spruce distract from the grab. From the wing the upper lift terminal still looks like a red box on stilts.

### Getting past the blocky rider

Start from the [editable jacket](#editing-the-jacket). Compare it with the eight [fitting poses](#the-jacket-through-a-grab). Carry that process to the seat, knees, boot cuffs and pack. The hard cases are the bag resting on fabric, the loaded knee gathering the hem and the cuff touching the boot. Judge the back of the rider in a normal turn and the side during a grab. Keep the same joint, binding and hand targets.

### Order of work

Finish the first descent in low sun and fresh snow before carrying its materials, light and lettering to the rest of the resort. Check a photograph of the real slope for scale, light direction and colour. Make each comparison with the same run, camera and HUD. Start at playing size and speed. Use the enlarged frame to diagnose what caught the eye.

| Priority | Change | Acceptance shot |
| --- | --- | --- |
| 1 · [Rider model](../../work/alpine-shell-model.md) | The [jacket](#editing-the-jacket) now comes from Blender. Carry that fit through the pack and trousers. | Watch the straps and bag through a full Indy in both weathers, a ski turn and the occupied lift. |
| 2 · [Steel on snow](../../work/alpine-edge-light.md) | The [short shadow](#steel-on-snow) now follows each rail. Next, shape the padded boot collar and the folds that sit above the binding. | Compare the last loaded edge, take-off, flight and first contact from both cameras. Repeat on skis and in fresh snow. |
| 3 · [Hand on the board](../../work/alpine-grip-light.md) | Shape the padded glove around the edge. Use reflected light from snow to separate the cuff from the knee and a shadow to locate the fingers. | Hide the score. The moment of contact and the release should read from chase and helmet. Check a missed grab too. |
| 4 · [Forest in motion](../../work/alpine-fringe.md) | Blend subpixel tree tips into their own stand while keeping the breaks between groups. | Run all 120 frames of the wing approach. Check the worst five-frame flashes against the [bank measurements](#which-trees-flicker). |
| 5 · [Towers](../../work/alpine-towers.md) and [display](../../work/alpine-lift-display.md) | Build the roller assemblies and loading area to fit the occupied chair. Carry the trail lettering onto the lift. | Ride over two towers from each seat. Keep the swinging boots and landing ramp clear of the hardware and readouts. |
| 6 · [Village](../../work/alpine-frontage.md) | Give the lodge and service bay different profiles. Bank snow against walls and add tracks, a groomer, waiting guests and an operator. | Glide through the last gate on an ordinary day and in the event. Preserve the wind cues and the full landing circle. |

Keep the existing rig. Check the new garment against the current runtime geometry and measure what the export adds. The model directory already rounds to 22.0 MB against a 22 MB limit. Record the packaged byte cost of new art and what it replaces. Procedural shapes still cost code, vertex uploads and GPU time. Measure [both panes](../../work/alpine-wing-timing.md) through turns, take-off and landing, then repeat on the target hardware.

## When to move on

Judge the three shots below at game size and in motion. A change should be visible without zooming. At the first jump, watch the rider and the line in the snow together. A ski edge, its contact shadow, the cut and the spray should arrive together and separate at take-off. On the lift, follow the weight from the boot to the cable. On final, look for people reacting to a pilot before the landing. If a shot still looks like a prototype, identify the shape or movement that gives it away and fix that before spreading the treatment across other runs.

Reuse the rider skeleton and binding anchors in higher-detail models. Use editable source meshes for close work, baked normals for small surface relief and simpler silhouettes at distance. Give each material a distinct response to the same low sun. Judge steel next to the rubber grips, leather against the jacket and glazed ice against fresh snow. Keep the cameras and simulation ticks fixed between revisions, including the split-screen lap. Record p95 and p99 frame intervals alongside the [platform budgets](budgets.md).

## Three shots for art review

- **Refinery Park.** Track the outside ski into the lip and turn with the rider. Check the same grab at eye level. The ski base, sidewall and edge should still be distinguishable for the instant they pass the glove. Warm the sunward surfaces and keep the reflected light from the snow cool. Check the silhouette against the forest where the jacket falls into shade.
- **Ted’s Express.** Look past the hanging boots toward the next tower. Follow the suspension from the pads to the grip. Carry the same cable through the sheaves. At the load point, show depth between the waiting skiers, operator, ramp edge and banked snow. Inspect a complete boarding and unload from both seats.
- **Village approach.** Glide through the final gate toward the crowd. Use roofs, tracks, pedestrians and a parked groomer to establish scale. Preserve the circle and the view of the wind on the final approach. Watch the wing lose pressure and settle as the skis touch down. Look for repeated house fronts and sudden changes in tree size.

## Holding an edge

Watch a snowboard run straight before the first turn. At 6c873f03 the deck stayed flat until the first steering input. At 30dc288b the rider starts with light pressure on the heels, sits a little deeper and lifts the other rail. A traverse can load the other side. Releasing the controls leaves the rider on the last working edge. During a reversal, look for a short flat moment as the knees move across the board. A hard skid spreads the track across the base again.

The steering angle still drives the sidecut, grip and drag. At carving speed the visible deck now takes the full steering angle in radians. The light roll between turns comes from the ankles. It rises with support and speed, then eases away as the board unloads. In a straight 14 m/s glide on the test slope, the 6.4° roll puts the low edge 4 mm above the drawn surface and the free edge about 36 mm above it. These are animation targets. The extra roll does not ask the simulator for a turn.

```sh
./gpu-env target/quick/guns winter "$OUT/turns" 1280x720 carve
```

Frames 0000–0085 are skis. Frames 0086–0171 repeat the same three turns on a board. A frame covers five ticks. The roll changes sign near frames 0114 and 0144, at ticks 880 and 1030. The three banks measure 50.0°, 51.5° and 49.3° from the local snow plane. Check the outside edge, both boots and the hip together. Use the rendered pose to measure those angles. The contact values printed by the capture are sound inputs.

## Steel on snow

Start at the Christmas gate, then take the first right turn in Refinery Park. Swap the two builds at the same tick. At 6c873f03 the long cast shadow shows the direction of the sun but the base looks suspended. At 30dc288b look beside the right edge of each ski in `outside-ski`. Look to the left of the board in `heel-edge`. At the lip, watch the shade narrow and disappear. The old groove should stay where it was cut when the board starts to turn in the air.

From `core/`, capture both versions at the same dimensions. On a Mac omit `./gpu-env`.

```sh
./gpu-env target/quick/guns winter "$OUT/play" 1920x1080 composition
./gpu-env target/quick/guns winter "$OUT/boxes" 960x540 boxes
./gpu-env target/quick/guns winter "$OUT/stop" 960x540 runout
```

The translucent snow pass carries a separate strip under each posed base. Both edges sample the same triangles used to draw the snow. The clearance controls the shade across the base and the falloff beyond each edge. The tips turn up, the shovels narrow and the shadow fades. A change of direction or pressure moves the strip with the binding. The strips never go into the history of tracks or the mountain shadow map.

For normal piste riding, the rendered stance uses the same support plane as the stopped rider. Ease the adjustment out over the first 75 mm of a jump. The race, the pole targets and the camera still follow the simulation. Keep the original launch plane across the park lips. Test the actual break in grade on all four jumps, since the largest gap can fall between samples.

For the earlier 5cc58bdf reference, compare `ready`, `outside-ski`, `heel-edge` and `windup`. The jacket also changed between that build and 30dc288b. Use 6c873f03 to keep the jacket fixed. To isolate the short shadow, render 30dc288b again with just the strip opacity set to zero. At 1920 × 1080 measure the fall in 8-bit luma across each edge and the width at half the peak.

| View | Peak drop | Width | Opposite edge |
| --- | ---: | ---: | ---: |
| Near edge at rest | 57.0 | 3 px | Out of view |
| Outside ski | 27.4 | 5 px | 0.0 |
| Heel turn | 32.0 | 4 px | 0.0 |
| Board before the lip | 45.6 | 4 px | 8.0 |

The first airborne tick can retain a little shade where the base still skims the lip. Across all 40 mid-flight frames the strip changed zero pixels. The 160 approach and landing rows and all 236 jump readouts agreed with 6c873f03. The line in the snow changes sides under the boots. A small kink remains at the heel-to-toe transfer.

On the test slope, the level board added 96 contact vertices or 3,456 bytes. At 0.92 roll input it added 72 or 2,592 bytes. Both skis together added 120 or 4,320 bytes level and 132 or 4,752 bytes on edge. The count depends on clearance and the bends in the surface.

Run `snowpack` twice per build at 1366 × 768 in Chromium on Apple Metal, reversing the order. From 6c873f03 to 30dc288b the clear split turn went from 3,287,668 to 3,310,024 moving bytes per frame across the scene. The median time for the opaque pass went from 13.30 to 12.75 ms. The solo jump rose from 8.52 to 11.14 ms, with a spread of 3.02 ms between the new trials. This timer cannot isolate the translucent strip. The twelve timed park samples on the new build averaged 59.96 to 60.05 frames per second. The worst 95th percentile was 18.5 ms. Measure again on the television.

## Through the landing

Use 27c79f2d for the previous surface and 0e2cc485 for the first worn landing. Keep the newer capture driver on both sides. Repeat [start to switch](#from-start-to-switch), then capture the straight approach from `core/`.

```sh
./gpu-env target/quick/guns winter "$OUT/apron" 960x540 apron
```

Leave off `./gpu-env` on a Mac. Choose clear or storm, board or ski, and chase or helmet. Each view has twenty moments. For example, `clear-board-chase-04` is the first tick off the lip. In every run, 03 is the last loaded edge, 07 shows the grab, 12 is the last airborne tick, 13 the first contact, 14 and 15 the next two ticks, 16 the compressed pose and 19 the ride away. Start with the moving balance capture. The twenty pictures in a set follow the action. They are unevenly spaced.

| First feature, straight approach | Take-off tick | Contact tick | Time airborne |
| --- | ---: | ---: | ---: |
| Board, clear | 1186 | 1369 | 1.53 s |
| Skis, clear | 1177 | 1367 | 1.58 s |
| Board, storm | 1231 | 1404 | 1.44 s |
| Skis, storm | 1243 | 1411 | 1.40 s |

The rider approaches in a straight line, makes a half turn and grabs the nose or the left tip. The different line and skating stroke in `balance` bring the board back at tick 1356 instead. The capture checks edge contact, powder emission and impact sound between cameras at every step. Compare the printed rows across revisions.

The ridges flatten along the approach and break up on the landing. Look for old ski and board tracks, a cooler worn centre and windblown banks just inside the dye. The [worn snow](../../work/alpine-apron.md) is part of the material on each of the four park features. It simulates earlier traffic. The players leave separate fresh cuts and the game does not keep a history of guest tracks. A storm mutes the earlier tracks. Light from below picks out the glove and the sleeve. The shadow on a freshly cut groove takes its colour from the same source as the rider's shadow.

At the repository root, `node tools/qa/alpine-cuts.mjs` runs the actual shader's park curves as a WebGPU compute pass. It measures cross sections through each jump at three resolved scales and a fourth too coarse to show the marks. It checks both boundaries, the clear area beyond the lip, the area of the cuts and their combined centre. The 272 sections on Metal had less than 0.75 mm of centre shift and 0.015% change in area at constant pressure. A stationary profile cannot catch flicker during a descent.

The browser journey `node apps/web/test-alpine.mjs URL OUT snowpack` measures the turn at 5.7 to 8.04 seconds and logs `apron timing` from just after the brake check through the ride away at 12.8 seconds. That second window includes two copies of the canvas. Keep the same windows and the same copies on both sides.

Pause on frames 235, 246, 271 and 273 of `balance`. At 235 the centre of the lip has lost its parallel teeth while they remain at the margins. At 246 the rider's shadow has moved well to the right. The line between the gates is still visible past the glove. Watch the shadow meet the board and follow the fresh cut through the older grooves at 271 and 273. Check both shadows again in `pair`.

The 160 sampled rows matched the old build on both cameras and both kinds of snow. The second run, with the skating stroke, also matched over 320 pictures per camera. In the chase view, the median spread of light and dark snow on the approach rose from 10.6 to 19.7 on a scale of 255. In the air it rose from 12.2 to 22.0. This compares the 90th and 10th percentiles of 8 × 8 pixel means in the same clear patches over 34 approach and 20 airborne frames. The change shows up at playing size even after the individual grooves disappear.

### Timing the jump

In Chromium at 1366 × 768 on Metal, ride the same turn, brake and first jump on the two builds. Swap the order on the second run. This table shows the mean of each build's two opaque-pass medians, in milliseconds. The frame columns give the worst percentiles in either new jump sample, including the canvas copies. The turn and jump have different workloads.

| Riders | Turn, old → new | Jump, old → new | Jump p95 | Jump p99 |
| --- | ---: | ---: | ---: | ---: |
| Board | 13.11 → 12.39 | 12.42 → 11.27 | 18.4 | 18.6 |
| Board and skis | 12.81 → 13.14 | 13.11 → 12.42 | 18.4 | 18.6 |
| Board and skis in snow | 12.85 → 12.55 | 12.52 → 11.86 | 18.5 | 18.6 |

The new clear split turn was 0.72 ms slower in the first comparison and 0.07 ms faster in the second. The solo jump medians varied from 9.96 to 12.58 ms on the same build. Keep the [frame pacing check](../../work/alpine-wing-timing.md) open. One pass each in clear flight, storm flight and split flight averaged 59.93 to 60.00 fps on the new build. The worst p95 was 18.5 ms and the worst p99 was 18.7 ms. These browser comparisons do not measure the television.

The first report after loading the new park included an 865.8 ms gap, compared with 168.0 ms on the second launch. A separate resize from 1366 × 768 to 2200 × 1200 and back through portrait reported 467.8 ms. Keep startup and changes of surface size visible alongside the steady timings. The web transfer to the first resort picture grew by 955 bytes to 8,320,775. The change adds no new geometry, texture or upload.

The two four-jump runs finished 1,090–200 on a board and 1,000–200 on skis. Both recorded a win and 110 credits, then passed a tower. The flight through town reached eight of nine gates, spent 7.85 seconds on the cable, crossed back onto skis, launched again and landed 7.9 m from centre. The score was 1,679 with no falls. The crowd answered a second wave after 0.30 seconds. Look at the boxy spectators, empty boarding deck and thin square handrails on this return trip when reviewing the lift and village.

### Separating the forest from the rider

Look behind the trailing hand in `balance` at 246, then over the right marker in `ski-park`. There are three possible sources of the dark band. The terrain shader gives the far forest a minimum density even where there are no crowns. The overlapping outer groups use three faces per tree. Nearer spruces lose their outer branches between 20 and 32 tree heights from the eye. Check these separately before adding detail everywhere. Hold the camera, tree roots and sun fixed in `ski-close`, `ski-park`, `glide` and `upper-wing`. Reject a correction that moves a shadow as the wing banks or puts trees across the shoreline or a clearing.

In a separate 1280 × 720 software study, compare the same four views with the ground light changed, with an extra tier on the larger outer trees, and with both changes. At the park, measure the 820 × 54 strip starting at (395, 129). Letting snow through the gaps and shading each stand from one fixed shape raised mean brightness from 128.0 to 133.6 on a 255-point scale. The extra crown tier alone lowered it to 126.5. The combination reached 132.1. In the nearer strip of `ski-close`, 856 × 110 starting at (400, 181), the extra tier alone moved no pixels by more than five levels. It left the near triangles intact. These are experiments outside 0e2cc485. Take the lighting into motion tests first. Inspect the nearer branch transition independently before spending more triangles on the far crowns.

### How much haze the inlet can take

Compare the clear `park` shot at 1280 × 720 before changing the sky or tree meshes. In a software-rendered experiment outside 6c873f03, integrate a thin layer of mist along the view ray. Give it peak density at 95 m above sea level, tapering linearly to zero at −7.5 m and 505 m. Integrate the two linear segments analytically. Use the midpoint density for rays within 0.41 m of level. Keep the first 180 m clear, ease in to 920 m and cap the extra optical depth at `k × path / (path + 1120)`, where path is the density-weighted distance in metres. In fresh snow the renderer receives 0.86. Testing for less than 1 by mistake changes both storm shots. Apply the extra term only when the weather value is zero.

The table uses 8-bit luma in matched frames. Read the helmet at (579, 185) over 20 × 16 pixels, the spruce to its left at (482, 180) over 84 × 44 pixels and the inlet at (228, 95) over 196 × 14 pixels. Contrast within a patch is its standard deviation. The gap is the difference between the mean helmet and spruce brightness.

| Clear shot | Helmet to spruce gap | Spruce contrast | Inlet contrast |
| --- | ---: | ---: | ---: |
| Original | 77.99 | 31.19 | 8.21 |
| Strong layer, k = 0.435 | 88.76 | 23.73 | 5.12 |
| Light layer, k = 0.18 | 82.96 | 27.71 | 6.76 |

Reject the stronger layer. It flattens the water. The lighter version kept 82% of the inlet contrast. In the corrected trial the helmet and the landing sample at (173, 421) over 937 × 145 pixels matched the original exactly. Both full storm pictures matched byte for byte. In the 120-frame software flight described below, the bank’s median contrast span dropped from 90 to 84. In the strip along the tree tips the 99th percentile of the reversal measure fell from 9.31 to 8.21. The peak fell from 15.08 to 13.25 at the same tile (832, 232) on frame 78. The flash remains. Compare the lower flight, the shoreline and the cost on real hardware before adopting it. The atmospheric change is separate from the [tree geometry study](#which-trees-flicker).

### Lighting the far bank

Compare 0e2cc485 and c821fc37 with identical cameras. Keep f73e5171 for the longer comparison across the changes to the rider and snow. From `core/` run these for each build, changing `OUT` between runs. Leave off `./gpu-env` on a Mac.

```sh
./gpu-env target/quick/guns winter "$OUT/vista" 1920x1080 vista
./gpu-env target/quick/guns winter "$OUT/valley" 960x540 valley
```

From the newer tree run the checks below. The first needs Playwright and Chromium with WebGPU. The second uses NumPy and Pillow. Keep the full five seconds of uncompressed input for each flight.

```sh
node tools/qa/alpine-timber.mjs
python3 tools/qa/alpine-valley.py "$OLD/valley" "$NEW/valley"
```

The distant forest used to darken the ground even where there were no trees. Each stand now has one outline anchored to the slope. The edge facing the sun catches light. The snow behind it takes on the blue of the shaded snow nearby. In the shader test the equivalent of a 15 m crown casts a shadow of 20.5 m uphill and 31 m on the flat. Downhill it reaches the 41 m limit. All 843 sampled bright edges face the sun.

Near the clearing, the inner crown opens before the tips draw in. At the narrowest point the larger of the two scale factors is 0.961, up from 0.671. This measures the two shader inputs. The two meshes have different outlines. Check the actual shape in `ski-close`. Look for staggered tips on each tier and folds of snow carried across the branch joints.

At 1920 × 1080 compare the 812 × 80 strip starting at (992, 194) in `ski-park`. Mean 8-bit luma went from 129.68 to 135.08 and its standard deviation from 20.31 to 25.66. The snow between the crowns is easier to follow above the right marker. In the 135 × 410 patch of rider and track starting at (900, 420), every luma sample stayed the same. In `glide` the open cuts in the bank are clearer. In `upper-wing` the trees stop at the shore. Some crowns above the clearing still look triangular and the far rock has long streaks along the slope.

The moving camera reveals a cost. In the bank the gap between the 5th and 95th percentiles of luma rose from 79 to 90. The 99th percentile of the second difference over 8 × 8 squares rose from 2.06 to 2.42. Inspect frames 47 to 51 near (776, 208) and 85 to 89 near (800, 224). The broad snow shadows stay with the slope. A few tiny dark tips appear and vanish against the brighter gaps.

A second test follows the lower strip at x = 736…927 and y = 200…247. At each pixel it measures the part of a brightness change that reverses on the next frame. Pool the squared changes in each 8 × 8 square and take the square root. The 99th percentile rose from 7.94 to 8.96 and the peak from 11.26 to 13.95. At (821, 234) in frames 3 to 5, the levels went from 149, 102, 149 to 171, 102, 171. Check frames 9 and 78 too. A branch crossing a pixel can produce that signal. Review the footage as well.

### Which trees flicker

Repeat a short control on a software renderer. In each build, draw the flight normally, then omit just `fringe::plant` in `hill.rs`. Compare triples centred on frames 4, 9, 49, 78 and 87. Compute the 99th percentile from the pooled lower-strip squares across those five centres. These are selected peaks, so compare like with like.

| Build | All trees | Without the three-sided spires | Same five centres on Metal, all trees |
| --- | ---: | ---: | ---: |
| 0e2cc485 | 8.64 | 0.61 | 8.57 |
| c821fc37 | 10.10 | 0.95 | 9.87 |

Most of the local flashing comes from the spires against the brighter snow. They use a different draw path from the nearer instanced trees. In the [next forest test](../../work/alpine-fringe.md), keep the new gaps in the snow and check how much of a pixel the distant tips cover.

Two isolated trials blended the spires towards a blue-grey tint using projected width at 540 pixels high. Starting the blend at 3.3 pixels brought the five-centre reading to 9.29. Starting at 5.5 brought it to 8.89. Both reduced the brightness span in the strip from 91 to 88. In the wider treatment some groups fade into the snow. Neither trial is in c821fc37. Use the actual pane size and preserve the dark feet of the trees in the next study.

### What the forest costs

Run `node apps/web/test-alpine.mjs URL OUT treeline` and repeat with `snowpack`. Use silent audio and the same 1366 × 768 viewport for both builds. Change their order on the second trial. The table shows the median of the two opaque GPU pass medians in milliseconds, the higher frame interval percentiles in the new game and the median moving upload per frame in bytes.

| Shot | GPU, old → new | Frame p95 | Frame p99 | Upload, old → new |
| --- | ---: | ---: | ---: | ---: |
| Board turn | 13.76 → 13.30 | 18.5 | 18.6 | 1,282,256 → 1,279,504 |
| Board jump | 11.80 → 13.04 | 18.4 | 18.6 | 1,286,332 → 1,286,340 |
| Board and skis, turn | 13.07 → 12.52 | 18.4 | 18.6 | 2,836,232 → 2,836,660 |
| Board and skis, jump | 11.99 → 11.11 | 18.4 | 18.6 | 2,918,276 → 2,919,308 |
| Two in snow, turn | 12.52 → 12.78 | 18.2 | 18.6 | 2,995,736 → 2,996,014 |
| Two in snow, jump | 12.06 → 10.26 | 18.3 | 18.5 | 3,048,264 → 3,050,052 |
| Wing | 13.86 → 13.53 | 18.4 | 18.7 | 1,281,204 → 1,281,308 |
| Wing in snow | 9.04 → 13.47 | 18.4 | 18.6 | 1,237,804 → 1,238,232 |
| Wing and board | 13.14 → 12.65 | 18.2 | 18.6 | 2,459,064 → 2,462,688 |

On Metal the 18 new steady sections averaged 59.71 to 60.03 fps individually. The biggest GPU difference was the snowy wing. The two old medians were 12.98 and 5.11 ms, the two new ones 13.17 and 13.76 ms. Repeat that shot on an idle device before attributing a cost to the shader. The mountain and snow grid stayed at 27,868,788 and 9,823,608 bytes. The resort transfer grew by 977 bytes to 8,321,752. All 160 rows of edge, spray and landing readings matched the previous build. The first performance report of the first new wing run showed an 833 ms gap. The second run peaked at 151 ms. Keep startup and resize gaps separate from steady play.

## From start to switch

Use db4e67f2 for the old picture and 27c79f2d for the new one. For a matching baseline, keep the capture driver from the later revision in both builds. The chair and camera are unchanged. From `core/` run

```sh
./gpu-env target/quick/guns winter "$OUT/start" 1920x1080 composition
./gpu-env target/quick/guns winter "$OUT/line" 960x540 balance
./gpu-env target/quick/guns winter "$OUT/sun" 1920x1080 sunlight
```

In `ready` the old hint crossed the rider’s boots. The run and activity are now on two trail signs. The grab instructions sit beside the ticket on a wide screen. In a narrow pane or on touch, the ticket sits below the instructions. The signs and ticket stay clear of the interval from 25.9% to 65.7% down each pane. The controller, remote and touch inputs keep their previous actions.

At 16:9 the panel rectangles occupy about 23% of the solo start, down from 45%. In side-by-side play they occupy about 40% of each pane, down from 42%. The area includes the translucent parts of the panels. Watch both arms and the running base in `pair`, where the new lettering is easiest to judge at television distance.

Play both sequences at 24 fps. The 120 Hz simulation replays the same inputs for each camera. Frame zero is tick one. The helmet keeps the horizon steady during the spin.

| Frame | Inspection |
| --- | --- |
| 6 to 18 | Watch the foot push free and the arm open, then settle. Compare the rear glove to the pack at rest. |
| 134, 156 and 197 | Switch edges. Follow the outside glove past the thigh and the sleeve round the shoulder. Check the thin track under the board. |
| 235 to 248 | The nose rises into the closing hand. Check `windup` for the free arm and `clear-helmet-held` for the four fingertips curling back below the curved tip. |
| 249 to 270 | The hand releases as the board comes round. Check the silhouette against the dark trees and the opening of the trailing arm. |
| 271 to 289 | A right 180 with a nose grab pays 330 points. The new cut and spray start on contact at tick 1356. The pelvis and shoulders reach their lowest point 11 ticks later. The board rides out switch. |

The nose test measures the thumb above the deck and the returning fingertips below it across 146 ticks in each stance. The smallest gaps were 1.64 mm and 0.65 mm respectively. The sleeve used to cut through the base as it turned towards the lens. At 204 degrees the cuff now disappears behind the board with the palm. Their smallest measured clearance over the last 18 cm of the nose was 13.5 mm. These checks sample this grip in the helmet view. The reach is still quick, with up to 11.9 cm of elbow travel in one tick during the turn and release.

In matching 1080p captures, 50.61% of the pixels changed in `ready`, 0.83% in `windup`, 0.38% in `heel-edge` and 0.23% in `park`. In earlier passes the shift was 0.64% for the first rider refit in `park`, 0.17% for the equipment and 0.029% for the chair. This is why the next comparison starts with the whole slope. Pixel counts measure how much of the view changed. Inspect the motion to judge the effect.

## Riding Ted’s Express

Use db4e67f2 as the chair reference. It is a two-place game carrier sized for the two players. The silhouettes, rail travel and ramp geometry are original designs for play. They do not describe the machinery at the real resort.

From `core/`, with the same capture code in each build, run

```sh
./gpu-env target/quick/guns winter "$OUT/chairs" 1920x1080 chair-study
./gpu-env target/quick/guns winter "$OUT/terminals" 960x540 terminals
```

For the earlier game, use f73e5171 with the capture changes in `crates/guns-tools/src/drive.rs` from db4e67f2. Play the 168 frames at 24 fps. Frames 0–83 show the departure. The cut at 84 goes to the approach at the other end of the line. The capture measures arrival for each rider by skipping the other one. They both leave the chair on tick 32770. The two sequences bracket the moving bar. Use `chair-unload` for the last three metres over the snow.

| Picture | What to check |
| --- | --- |
| `chair-load`, `chair-close` | Check the raised bar and both hinge pins. The restraint drops from 8 to 20 m along the rope. At frame 42 it passes above the goggles. |
| `chair-tower`, `chair-sway` | The loaded boot stays in its binding. The free boot moves separately. Compare the two camera angles on the crossarm and 65 ticks later. |
| `chair-open`, `chair-unload` | The bar opens from 23 to 11 m before arrival, halfway at frame 126. The old flat platform cut through both boards. Follow the tails over the new sloping approach. |
| `chair-ski`, `chair-rack` | Turn from the side to the rear of the solo skier. Two clips carry the same poles and baskets used on the descent. The poles belong to the occupied seat. |
| `chair-helmet` | Looking uphill, the chair hardware stays out of the centre of the view. Inspect the wheels on the next support. |

The cable tangent sets the jaw angle while the bench swings around the grip. Keep the seat tops at local height zero and the suspension point 2.6 m above them. The pad centres are 0.48 m either side of the hanger. The steel tubes share radial normals through the bends. Their finish uses the existing 36-byte vertex and reflects a simplified sky, treeline and snow. The closest occupied chairs use the full model out to 32 m. An empty chair switches at 11 m. Look for changes of outline as one passes in the opposite direction.

The clearance test bounds the bar over four arcs using 481 samples plus 5 mm for the gaps between them. It compares those bounds with the actual passenger triangles for both seats, all three sports and eight poses including the largest excursions at the first tower. A separate test samples hanging equipment every twelve ticks over both decks on each open line. The tests cover the ride. Walking up, sitting down and standing to unload still need character animation.

At 960 × 540 in the first pane, track the red centre grip between the two dark sleeves. In the paired clips the visible grip moves from row 51 to 233.5 and back. The largest step was 6.5 pixels. The grip merges with the station roof under the upper banner in frame 12. Review frames 10 through 13 when revising the display.

In the 1366 × 768 hardware web run against f73e5171, each of the two chair samples averaged 60.00 fps. Frame intervals at p95 went from 18.5 to 18.2 ms after boarding and from 18.5 to 18.3 ms crossing the first tower. The median upload across both panes grew from 1,340,536 to 1,524,912 bytes and from 2,280,172 to 2,634,844 bytes respectively. Median opaque pass times changed from 7.54 to 9.04 ms and from 7.60 to 7.47 ms. The initial web transfer grew by 4,852 bytes. These measurements describe one run. Measure again on the target television hardware.

### The two passengers

Compare c821fc37 with d1b0052b. The earlier db4e67f2 frames also show the flat strip below the lens, with different trees in the distance. At normal size, first watch the blue goggles rise as the backrest moves. The amber goggles tip towards the pack as the chest catches up. The reactions use the two parts of the existing sway, including when a second player joins mid-ride. The hand, boot and seat constraints are unchanged.

From `core/`, add this to the two captures above.

```sh
./gpu-env target/quick/guns winter "$OUT/rollers" 1280x720 rollers
ALYESKA_STUDY="$OUT/poses" cargo test --locked --profile quick -p guns-app --lib winter::athlete::
```

Play the 96 frames at 24 fps. The first roller sound is on frame 25. Use `chair-sway` for the two profiles in the right pane. The blue lens sits over a longer bridge with a lower fleece edge. The amber lens has a rounded cheek and a higher collar. Both profiles start on the eleven gasket points. The strap meets the tabs at the sides of the lens and turns under the rear keeper.

For a check in the rendered picture, track the black upper rim in the front view. Use thirteen columns centred on x 397 for blue and x 240 for amber. In each column take the darkest row by the sum of RGB in rows 199–210 and 206–216 respectively. Compare the median row with the same frame at c821fc37. Blue first rises four pixels above the old position on frame 29. Amber first drops five pixels below on frame 39, about 0.42 s later. Both offsets average zero over the first and last ten frames. The moving reflection on the glass gives a less reliable measure of the head turn.

Each lower face and gaiter uses 318 triangles. The test checks opposite half-edges on uploaded positions, including under the neck and inside the helmet. Counting undirected edges alone missed two inward-facing caps during development. All four fitting exports have 161 distinct positions, 477 paired edges and no reversed joins on this surface. The four complete fitting poses use 321,084 bytes for neutral and heel, 337,932 for skis and 338,364 for the wing. Those figures describe the body study. The live draw includes other geometry and can repeat a rider across panes.

In helmet view the two-seat test looks sideways during the bar sweep and first crossing. It checks for the neighbour’s lens and the absence of the wearer’s lens in portrait, split and wide views. This complements the full passenger clearance test. It does not test standing up or walking off the chair.

In headless Chromium at 1366 × 768 on Apple Metal, compare c821fc37 and d1b0052b with the `chair` and `snowpack` journeys. Run the pair again in reverse order. The two loading samples on d1b0052b measured 18.6 and 18.2 ms at p95. The first missed the 18.5 ms goal. Crossing the rollers measured 18.3 ms both times. Each chair sample spans 99 frame intervals and includes a screenshot. Both runs completed four landings, rode together, changed views independently and returned to their starts. The recorded eye spacing on the shared bench was 0.96 m.

For turns and jumps, take the mean of the two run rates and report the higher of the two percentiles for each shot. The new build measured 59.98–60.02 fps across the six park shots. The largest p95 was 18.5 ms and the largest p99 was 18.7 ms. Startup and resizes are outside those samples. These are measurements on a development Mac. The television still needs a device run.

The initial web transfer grew from 8,321,752 to 8,323,955 bytes. Across the clear split turn the median moving upload rose from 2,836,064 to 3,057,304 bytes. In snow it rose from 2,996,200 to 3,218,188 bytes. [Count the visible heads](../../work/alpine-head-distance.md) in each pane and measure how much can be saved at distance before adding more close detail.

## Winter light

From `core/`, run the following with the same capture tool in both builds. For a comparison with 3e1a4f0e, take only the capture changes in `crates/guns-tools/src/drive.rs` from d8acd921 into the reference checkout. Use separate output paths.

```sh
./gpu-env target/quick/guns winter "$OUT/light" 1920x1080 sunlight
```

The camera follows one boarder from five ticks before take-off to 16 ticks before landing. It captures the same nose grab 70 ticks into the flight. In clear weather the first jump runs from tick 1186 to 1369. Fresh snow shifts those ticks to 1231 and 1404. Compare helmet and chase views in each weather. Look for a hard highlight on the helmet, a broad sheen on the warm leather and a soft edge on the folded sleeve. Follow the cuff seam past the board to check for crawling stitches. The hand and thumb now carry the palm material right around their tips.

In `glide-storm`, compare the upper right ridge to the sky. The old fog left a blue silhouette. The new ceiling and the distant snowfall share the same horizon colour. In the 1920 × 1080 frames, take the largest change between adjacent rows in any 8-bit RGB channel in each column of x = 1650…1819, y = 125…229. The median fell from 33 to 5. Near the blue gate (x = 1580…1689, y = 879…958), the difference between the 95th and 5th percentiles of mean RGB stayed at 142. Check the wing, lifts and other riders by eye as well. In clear air, compare the bank, water and ridge in `glide` and look for distant detail fading too early.

The material tags fit the existing 36-byte vertex. There are no additional textures or render passes. A rounded crown adds two triangles to each full-detail helmet. The finger pads and glove backs keep their previous triangle counts.

On the same 1366 × 768 hardware run, compare 3e1a4f0e and d8acd921 three times, swapping the order each time. Each run covered solo and split park, split park in snow, clear and snowy wing flight and a wing alongside a board. For d8acd921 the 18 steady samples averaged 59.93 to 60.04 fps individually. The highest p95 interval was 18.5 ms and the highest p99 was 18.7 ms. Storm wing p95 was 18.4, 18.0 and 18.2 ms. A separate resize produced a 200 ms gap.

The median moving upload across the three clear split park samples rose from 2,845,624 to 2,846,792 bytes. Median opaque GPU time in that view went from 7.67 to 14.48 ms, 12.98 to 12.65 ms and 12.39 to 12.52 ms. In split park with snow, the median of three GPU p95s rose from 13.37 to 15.53 ms. The machine was shared. Keep the [timing investigation](../../work/alpine-wing-timing.md) open for a comparison of CPU and GPU work at the same simulation ticks. Initial web transfer grew by 1,617 bytes to 8,308,687.

The asset check currently rounds the models folder to its 22 MB limit. Keep high resolution working files out of the runtime bundle. Prefer shared profiles, a small repeatable material pattern and existing packed channels. Compare the measured model size, initial web transfer and moving bytes separately. A reduction in moving geometry does not buy any extra download space.

## How it ships

1. **Prove one rider.** Use a close mesh for hands and sleeves and a fitted full body for chase view. The existing leg, hand and wing solvers drive both. Preserve the 120 Hz simulation and its tests. Check the actual posed meshes in the [Blender study](#chase-rider). Keep the [rigid part baking example](../../tools/rc/blender/bake_hero.py) for equipment. Test the contact points again on every change of shape.
2. **Prove one stretch of snow.** Light the slope, rider and airborne powder together. Review the same pass under a clear sky and in a storm. Keep the source editable. Bake expensive surface detail offline and load the winter assets with the resort. Keep a lower-detail version for the other pane and distant riders. Check the [asset budgets](budgets.md) before adding files.
3. **Prove the complete run.** Make the landing legible with the normal HUD enabled. Time both clear and storm runs on hardware. Get a visual review of the paired footage before expanding the treatment. A test count cannot decide whether clothing looks real.
4. **Carry the look across the mountain.** Next come the wing fabric and loaded cells, cable and chair hardware, snowmobile cockpit, groomer, bus and helicopter. Finish with guide clients, spectators, base buildings and the village landing. Each inherits the lighting and material rules from the first run.

## Priorities after the first park comparison

Use one downhill run as the test for the whole scene. Start on the ridge in clear weather, carve toward the flags, take the first jump and land looking into the valley. Repeat in storm light. Save the same passes with the camera on the rider and at eye level.

1. **Weight on the snow.** Treat the edge, shadow, cut and spray as one event. A pressed outside ski should leave the deeper channel. At the lip the contact shadow separates, the cut stops and loose snow falls away. At touchdown the knees load before the wake builds again.
2. **Valley depth.** Check the last full-size crowns against the shaded ground from above and from the lift. Preserve open lift lines and runouts. Separate the dark trees, reflective inlet and distant wall in a moving shot. Keep the nearest snow clear of the valley haze.
3. **Equipment and clothing.** Watch the ski bases rotate past the lens. Round the tips and edges, separate steel from wax and give the board its own graphic. Preserve the grip, binding and contact tests. In chase view, the same rider needs a jacket that folds across the shoulders, pants that compress over the boots and a pack that settles with the turn.
4. **Acceptance.** Compare matched captures, then play the full run. Look for gaps, sparkling edges, trees appearing suddenly and spray obscuring the landing. Measure the most expensive stretch with both players. Keep the [frame budgets](budgets.md) and report which hardware actually ran it.

## Hands in helmet view

Run `blender --background --factory-startup --python-exit-code 2 --python tools/winter/handwear.py -- OUT` at the repository root. Open the saved Blender scene to inspect the open hand and the palm on the pole. Each panel has an editable cage. The cross sections use millimetres, with the grip axis 50 mm ahead of the wrist. The reference and game share those measurements. Changing the study does not export a new game mesh.

The helmet uses the same shoulder, elbow, wrist and equipment targets as before. The close shell folds with the elbow and tucks inside the flared glove. The pattern runs around the arm and along its length. The shader uses these coordinates to light the folds and soften stitching as it gets smaller. Check the wrist in profile and watch the web between index finger and thumb when the hand closes. The chase and chair views use eight sections around the arm and a shared glove rim. The helmet has twelve sections and separate fingers.

From `core/`, append `hands` to the standard winter capture command for pole plants, edge changes, ski and board grabs and wing brakes. Use `fists` for the first and switch jumps. For a hardware comparison, run `node apps/web/test-alpine.mjs URL OUT hands` against each build on the same browser and machine. The test takes a moving sample on the approach, then captures a nose grab, release and landing. Verify the reported adapter. Compare the opaque pass, moving upload bytes and frame times separately.

## Can you read the nose grab?

From `core/`, run `./gpu-env target/quick/guns winter "$OUT/nose" 1280x720 nose film`. Leave off `./gpu-env` on a Mac. Watch both sequences at 30 fps. Cover the score. From the approach to the ride out, keep one eye on the landing. Can you see the rider lift the nose, catch it with the front hand and open the hand before straightening the board? Watch the rear arm and the space under the chin as the shoulder comes down. A camera swing that hides the landing fails the shot.

In the stills, compare the first lip with the second after a 180. Check the elbow, glove and two binding positions at 36, 56 and 136 ticks past each lip. The `miss` sequence lets go one tick short. The hand still meets the deck. Scoring needs 36 ticks. In the browser, play `grabs` and compare jumps one and four against the tail on two and Indy on three. From the project root, run `ALPINE_PAIR_NOSE=1 node apps/web/test-alpine.mjs URL OUT snowpack` for the narrow panes. Inspect both `pair-clear-tips.png` and `pair-snow-tips.png`. Can you tell the snowboarder’s nose grab from the skier’s tip grab without reading the labels? Check both riders through touchdown.

The profile test matches the chase mitten to the triangles in the full rider mesh and measures how much clears the rest of the rider and board. It samples all four lips with both riders, both entries and three aspect ratios. The contact test projects the actual thumb and finger pads against the end of the board in both cameras. Use these checks to locate a failure after looking at the whole shot.

## Which ski did the rider catch?

From `core/`, run `./gpu-env target/quick/guns winter "$OUT/skis" 1280x720 tips`. Omit `./gpu-env` on a Mac. The rider takes one jump straight and enters the next backwards after landing a 180. Compare the left, right and double from behind and through the goggles. Append `holds` for just the twelve held poses. Use `film` for the full motion of the left and double on jump one at 30 fps.

After a 1280×720 film pass, run `python3 tools/qa/alpine-film.py "$OUT/skis" "$OUT/replays"` from the project root. Use a new output directory. With FFmpeg and ffprobe on the path, this writes four silent clips and a nine-frame contact sheet for each. It checks all 552 source frames for gaps and consecutive duplicates, then verifies the frame count and playback rate of each clip. Watch the clips at normal speed first. Use each sheet to find the instant a joint pops or the next gate disappears.

Watch once with the score covered. In a single grab the rider lifts one tip into the glove and extends the other arm. Check that the free ski stays visible below the caught tip. In a double both hands close near the bindings. From straight behind, the jacket can hide the contact. Follow both pole shafts into the gloves, then check the same instant through the goggles. Keep the landing flags in sight as the skier releases.

Look at `switch-double-helmet-02-hold` as a whole. Both sleeves should lead to the outside edges of the skis with the landing between them. When the rider takes off backwards, the hands catch behind the heel brakes. The boots swing forward before the heels rise. On a forward entry the rider catches ahead of the toe pieces. During a 540 follow each hand relative to its own binding. A grip that slides from toe to heel when the skier turns through the fall line is a miss, even if the contact never breaks.

The chase test checks each mitten against the entire rider, both poles and both skis. It also compares the centre of the palm with the grip on the ski. A high visibility score can come from a knee bending backwards. Watch the whole sequence and check the motion of each joint relative to the chest through both directions of a 540. In the browser use `tipski` for the paid round and `ALPINE_PAIR_NOSE=1` with `snowpack` for the ski and board grabs side by side in clear weather and fresh snow.

## Can you read the Indy?

From `core/`, run `./gpu-env target/quick/guns winter "$OUT/indy" 1440x810 indy film`. Omit `./gpu-env` on a Mac. Omit `film` for just the 52 matched stills. Play `chase-%04d.png` and `helmet-%04d.png` at 30 fps. Both views use the same control sequence and compare the snow contact, skid, powder and landing signals on every step.

First watch the whole run at playing size with the score covered. Can you name the trick, see where the rider is looking and pick a landing? Follow both arms from shoulder to hand. Look for daylight between the free arm and the jacket, space for the reaching hand between the knees, and a board long enough to see both ends beyond the boots. Watch the release at normal speed. Reject a pose that only reads in a crop, or one that needs the trick label to explain it.

Watch frames 59–70 for the catch and 96–119 for the landing. Does the free arm balance the turn, or does the whole rider spin like a fixed figurine? The fingers should open while the knees are still tucked. Look for the board reaching down to the slope, the hips sinking **after** snow contact and the rider standing back up over the bindings. In helmet view, keep your eyes on the next gate through impact. Reject a camera that bobs as far as the hips.

Then compare the matching `first`, `switch` and `miss` pictures. In `02-touch` and `03-secure`, follow the thumb on the print and the fingers curling under the toe edge. The moving knee can briefly cross the hand during the spin. Compare the wrist in the adjoining frames before blaming the glove. In `08-open` and `09-clear`, the pads should part, clear the edge and leave the print clean. The 20-tick attempt ends one step short of a scored Indy. Its landing should still count.

The contact test projects each finger, the thumb and the distant mitten against the drawn board. It bounds the gap on each side of the laminate to 0–3 mm throughout the hold, with either foot forward and on switch entries. The visibility test counts the glove samples that survive the leg and equipment depth test across 648 views. It also checks both ski grips separately. Repeat `hands` and `snowpack` on the same graphics adapter when changing the near rig or the snow lighting.

## Skis and snowboard

In the two double grabs above, look down the skis from the bindings. The silver 180 on each black band gives the ski length in centimetres. The smaller 92 between two ticks gives the waist in millimetres. Both dimensions come from the [ski profile](../../core/crates/guns-app/src/wheels/winter/edge.rs). Compare the tip on a forward jump with the tail on a switch jump. The numerals should read upright on all four ends.

Check each ski in turn. The stripes line up but the scratches and grains of snow fall in different places. The foil catches the sun as the ski tilts. Check the same jump from behind and in a split view. The fine waist line should fade first as the skis recede, without sparkling or leaving a pale block. The equipment test checks the dimensions and compares the two meshes including the running edges. Only the print coordinates change.

At 13c7312c6, use `1680x944 tips` for the whole grab. Start with the landing flags and the other skiers. Both hands must leave a clear view of the run. Then compare `first-double-helmet-02-hold` with `switch-double-helmet-02-hold`. At the toe, look for a red index between two rows of ticks and a slotted screw beyond it. Behind the boot, the steel latch sits between two painted ears. The sleeve hides much of the ribbed lever during the grab. Watch it come back into view on release.

The index is a fixed marking. The latch and screw catch the sun, the housing has a softer sheen and the tread stays dull. A test that turns a sample straight into the reflection caught a white flash that erased the scale. Check the recess remains darker than the latch there. At a distance the strokes should merge without flickering.

Follow the dark patch under the catching glove through `01-reach`, `02-hold` and `03-open`. It should move with the hand and clear the ski before landing. Compare a single grab with a double. Each pane uses the four nearest reaching palms after the spin. The patch approximates how much light the hand blocks within 66 mm of its centre. It adds no triangles.

At 3e1a4f0e, run these shots from `core/` with the same inputs and camera as 2bc11b4e.

```sh
./gpu-env target/quick/guns winter "$OUT/detail" 1920x1080 lens
./gpu-env target/quick/guns winter "$OUT/grabs" 960x540 visor
```

The moving shot gives 64 frames each to board nose, board tail, left ski tip and right ski tip. Each picture advances five simulation steps. Compare `b-tail-35` with `visor-tail` and `s-right-20` with `visor-tip`. Read the narrow edge first. Follow a scratch through the turn to see whether it slips over the base or stays put. The double peak, colour bands and grind use distance across the deck and along its curved running surface. The top carries a separate coordinate that follows the sidecut. This lets the rolled shoulder catch light without bending the print. Only the closest equipment uses these materials. The distant models retain the cheaper colour blocks.

The near shells use the same running stations as the physics. Small cross sections round off the raised ends. The edge test banks the emitted triangles in 97 positions per sport. At every angle the lowest point and steel both stay 4 mm above the support plane. The toe, heel, boots and bindings keep their attachment points. During a skating push the empty step-in catches stay on the board.

For the tail grab, watch the tip of the thumb on the opposite side from the fingers. At the start of the reach the wrist is still low. The thumb opens farther until the pad clears the two rising sections of the tail. The test projects both meshes into board space through every fully held simulation step. Across 146 steps per stance the smallest measured separation was 0.72 mm and the largest was 1.06 mm. The camera cannot hide a failed contact from this test.

### How much changes at game size

Against 2bc11b4e the ski grab changes 5.69% of the 1920 × 1080 frame. Both helmets together change 2.94%. The park shot changes 0.17% and the empty chair view matches. The Blender study shows the catches and toe straps more clearly, but the hem still covers most of the ski boot as the leg folds. Check the cuff from the outside of the bent leg with the ski loaded before adding finer buckles.

In the four-pose export the skier goes from 2,153 triangles to 2,785 and the boarder from 2,065 to 2,629. These counts include the rider. The smaller models below 6.5% of the view retain their earlier geometry. The first web transfer grows by 6,021 bytes. There is no new texture file.

On one 1366 × 768 hardware comparison, the clear split park run moved a median 2,845,840 bytes per frame against 2,451,344, up 16.1%. The median opaque pass went from 12.85 to 13.70 ms. Both builds averaged 60 fps. In the snowy wing run the new frame interval was 18.6 ms at the 95th percentile, 0.1 ms over target. Keep the [timing check](../../work/alpine-wing-timing.md) open. For the next material pass, use one turn from the helmet and the same turn from behind to judge the change at both scales.

## Chase rider

The [chase outfit](../../work/alpine-chase.md) keeps the joints, pole plants, brake lines and binding targets from the existing rider. Each knee lifts its side of the jacket. In a tuck the lower folds stack along the angle between the pelvis and spine. The tail drops over the seat. The leg follows the boot into a gathered cuff. The palm shares all eight sleeve rim points and the thumb rolls over the finger pad. Both cameras use the same decision about which hand takes the edge.

Run the following from the root with an absolute output directory in `OUT`. The test exports the pose solver’s board stance, heel edge, loaded ski turn, wing harness and four jump poses. The regular test run keeps these meshes in memory.

```sh
(cd core && ALYESKA_STUDY="$OUT" cargo test --locked --profile quick -p guns-app --lib chase_fitting_poses)
blender --background --factory-startup --python-exit-code 2 --python tools/winter/chase.py -- "$OUT" "$OUT"
```

Open `alyeska-chase.blend` to inspect individual sections or use `alyeska-chase.png` for the four poses together. The pilot faces the camera to expose the strap path and the cheek seal. The canopy is omitted. Blender welds the exported triangles within each part and uses studio lights, inferred normals and the game’s dye colours. It does not reproduce the moving shader or feed changes back into the game. Use the [rest pattern](#editing-the-jacket) to change the shape and compare at game size.

In `outside-ski`, inspect the tail below the pack, then follow the welt into the glove. In `heel-edge` and `park`, watch the knee clear the front hem. Inspect both riders in `two-edges` and the seated hips in `chair-pair`. Use the `snowpack` journey for a moving two-player landing in both weathers. The narrowest helmet view caught an early cuff hiding too much of a board grab. Keep the visibility test through every 10° of the spin.

### Editing the jacket

The [rest pattern](../../tools/winter/shell.json) is the source. The [editor](../../tools/winter/shell.py) opens it as two meshes with named loops in Blender and bakes an integer millimetre table for the game. Use an absolute path for `OUT`. From the project root, check that the source, imported meshes and game agree before editing.

```sh
RUST=core/crates/guns-app/src/wheels/winter/athlete/tailor/pattern.rs
blender -b --factory-startup --python-exit-code 2 -P tools/winter/shell.py -- \
    --source tools/winter/shell.json --save "$OUT/Shell.blend" --check "$RUST"
```

Open `Shell.blend`. The origin is the hip. The axes point right, forward and up. Edit the vertices of Jacket or Sleeve in Edit Mode. The other arm mirrors the right one. Keep the objects at their original transforms and retain the edges, face order and loop counts. The first sleeve ring sits inside the torso. The binding from the last ring to the glove comes from the wrist solver. Save the scene and export it.

```sh
blender -b --disable-autoexec "$OUT/Shell.blend" --python-exit-code 2 -P tools/winter/shell.py -- \
    --write-source tools/winter/shell.json --rust "$RUST"
(cd core && ALYESKA_STUDY="$OUT/fitted" cargo test --locked --profile quick -p guns-app --lib winter::athlete::)
python3 tools/winter/sleeves.py "$BEFORE/fitted" "$OUT/fitted"
```

Use the same fitting export on the reference build for `$BEFORE/fitted`. The comparison follows three outer lines on each of sixteen shoulders from the hidden seam to the upper elbow. It checks the closed surface, the eight points under each shoulder and every point along the wrist. The angle is a turn between successive mesh edges, independent of the viewing direction. It says nothing about the range of motion of the joint.

The new cut uses one more loop over the shoulder and one fewer at the wrist. The outside keeps its volume as the inside folds into the crook. The first ring stays sewn to the chest as the shoulder blade rises. Both the cloth grain and the colour blocks reflect with the sleeve. The helmet camera still uses its own closer model.

From 5cc58bdf to 6c873f03 the median of the sixteen shoulder measurements fell from 68.01° to 38.35°. The sharpest turn among the 48 lines fell from 83.63° to 53.01°. No cuff point moved at the precision of the export. Both cuts use 134 triangles per sleeve. The complete chase outfit costs 359,424 bytes on a board, 376,272 on skis and 376,704 under the wing.

To test the route from an edit to a game frame, move all eight points in the Bicep group 9 mm towards the shoulder. Save and export twice. Compare both tables, capture `composition` and `chair-study` at 1920 × 1080, then move that group back and repeat. In the trial, the two exports agreed and the restored pattern matched the original byte for byte. The edit changed 1,137 pixels in `outside-ski`, confined to the arms, and 6,485 pixels in the two views in `chair-sway`. The two helmet views in `two-helmets` matched exactly.

Between 5cc58bdf and 6c873f03 the 236 pairs of frames still matched on speed, airtime, timer and score. All 160 landing rows matched. Clock the same 1366 × 768 Chromium shots twice per build on Apple Metal, reversing the order. The table uses the median of the two per-shot medians and the worse of the two frame percentiles. Upload includes the other moving objects in the scene. The static outfit counts above are identical on both builds.

| Shot | GPU median, ms | Median moving bytes per frame | New p95, ms | New p99, ms |
| --- | ---: | ---: | ---: | ---: |
| Board turn | 8.16 → 8.39 | 1,427,212 → 1,432,684 | 18.5 | 18.6 |
| Board jump | 8.09 → 8.29 | 1,437,000 → 1,437,128 | 18.5 | 18.7 |
| Board and skis, turn | 8.65 → 9.14 | 3,288,128 → 3,287,720 | 18.4 | 18.6 |
| Board and skis, jump | 8.42 → 8.29 | 3,370,532 → 3,371,500 | 18.1 | 18.6 |
| Pair in fresh snow, turn | 8.62 → 8.91 | 3,448,084 → 3,448,084 | 18.3 | 18.6 |
| Pair in fresh snow, jump | 8.45 → 8.36 | 3,501,096 → 3,500,796 | 18.3 | 18.6 |
| Pair after loading | 8.81 → 8.00 | 1,826,064 → 1,826,032 | 18.3 | 18.6 |
| Pair crossing the tower | 8.26 → 9.18 | 3,161,776 → 3,161,776 | 18.6 | 18.7 |

All six park windows averaged 60.00–60.03 fps across both trials. The tower crossing came in at 18.6 and 18.4 ms for p95 against an 18.5 ms target. The same view had GPU medians of 10.49 and 7.86 ms. Check the tower again when the hardware on the cable changes. These measurements exclude start-up and resizing. Apple TV needs its own timing run.

### The jacket through a grab

Compare d1b0052b with 5cc58bdf. Use the newer `guns-tools/src/drive.rs` in both builds. From `core/`, replay the first park jump, then inspect both stances after a half turn.

```sh
target/quick/guns winter "$OUT/jump" 1280x720 jacket
target/quick/guns winter "$OUT/switch" 1280x720 sighting
target/quick/guns winter "$OUT/turn" 1920x1080 composition
target/quick/guns winter "$OUT/chair" 1920x1080 chair-study
```

Run the fitting export above, then from the repository root run the extra sheet against the same folder of poses.

```sh
blender --background --factory-startup --python-exit-code 2 --python tools/winter/chase.py -- "$OUT" "$OUT" --jump
```

Read `clear-chase-%03d.png` at 24 fps. Substitute `storm` or `helmet` to change the weather or viewpoint. Frame 12 is the first airborne tick. The board lands between frames 48 and 49 in the clear, 46 and 47 in the storm. The capture tests the sound of edge contact on every 120 Hz step even when no frame is written. The rider holds Indy through a right 360. Follow the raised sleeve in the air, the trailing arm on release and the hood as the load settles. On the open chair the bag sits on the rider's lap. The hood folds up behind the neck instead.

The shoulder and elbow use the same sections as before. A gather closes on the inside of the bent arm. Wider folds and the seams at the shoulder fade by their projected width, separately from the fine threads. The collar is attached to the chest. The rear hem follows the pack and the lining turns up over the grab loop. In the fitting test, sample the interiors of both triangles in every strip, including the return under the hood. The first return cut through the handle during a sideways swing even though its ends cleared.

The first version at f126dcd4 left a regular zigzag across the hood in `outside-ski`. The next cut eases the overlap across several sections and lifts one side with the shoulder. Compare these at riding distance before zooming in.

The extra 355 triangles cost 38,340 bytes for each full outfit drawn. The board fitting pose uses 359,424 bytes, the skier 376,272 and the pilot 376,704. The eight poses in the two sheets each stay below 384 KiB. The sheets use the game geometry under studio lights. Judge the fabrics and the contact shadows in the game.

#### At riding distance

In the clear ski turn the hood now hangs onto the pack instead of leaving a bright block against the helmet. The pull along the upper arm reads best just before take-off. At maximum tuck the sleeve change is small and the glove still merges with the knee. On the chair the collar clears the bag. The corners of the shoulder and knee remain conspicuous in the overhead study.

The 236 pairs of frames matched in the speed, air, clock and score regions. All 160 `apron` rows matched, including the first contact sound and powder. The separate playable contest produced four landings and two tower crossings. On the open chair the bar crossed its midpoints at ticks 336 and 32362, and both riders unloaded at 32770.

In hardware Chromium at 1366 × 768, alternate d1b0052b and 5cc58bdf, then reverse the order. The table averages the two medians for each build. Each frame percentile is the worse of the two new samples. The six park windows ran at 59.99 to 60.01 fps. Short checks of a moving run exclude start-up and resizes. The browser logged individual gaps as high as 216.6 ms outside the timed results.

| View | Opaque GPU median, ms | Median moving bytes per frame | New p95, ms | New p99, ms |
| --- | ---: | ---: | ---: | ---: |
| Board turn | 11.73 → 12.35 | 1,354,240 → 1,433,656 | 18.4 | 18.6 |
| Board jump | 9.63 → 10.65 | 1,359,924 → 1,436,992 | 18.4 | 18.6 |
| Board and skis, turn | 12.09 → 11.63 | 3,058,292 → 3,287,720 | 18.3 | 18.5 |
| Board and skis, jump | 10.16 → 10.45 | 3,138,492 → 3,369,924 | 18.5 | 18.6 |
| Pair in snow, turn | 11.27 → 11.47 | 3,217,056 → 3,447,656 | 18.5 | 18.6 |
| Pair in snow, jump | 10.65 → 10.39 | 3,270,704 → 3,500,600 | 18.4 | 18.7 |
| Chair after loading | 8.26 → 8.91 | 1,672,896 → 1,826,336 | 18.4 | 18.6 |
| Chair over tower | 10.78 → 10.55 | 2,893,396 → 3,161,776 | 18.1 | 18.5 |

The initial web transfer rose from 8,323,955 to 8,326,461 bytes. Before increasing detail again, measure repeated draws of a full hood in both panes and in shadows. Keep the player and nearby passenger clear. The television still needs device measurements.

### Moving mesh cost at 15b48c0f

The board pose contains 2,065 triangles. Against 156740cc the arms and legs add 238 triangles, the jacket 32, the harness 28 and the head 100. With three 36-byte vertices per triangle the extra 398 triangles cost 42,984 bytes per full rider. All geometry comes from code. No model or texture file is added to the shipped game.

In one 1366 × 768 hardware browser comparison the median moving upload rose by 214,920 bytes on the solo park run and 515,808 bytes on the clear split run. The wing in snow measured 18.6 ms at the 95th percentile for frame intervals, 0.1 ms over target. Repeat on the same hardware and [reduce distant rider detail](../../work/alpine-distance.md) before expanding the equipment mesh. Track GPU time separately from frame intervals.

### Passing riders at 2bc11b4e

On public runs the camera estimates how much of the pane a standing 1.8 m rider would fill. It projects from the middle of the rider using the vertical field of view. Crouching cannot change this reference height. The two views can choose different models for the same guest. Neither player, the guided clients nor the race opponents use these reductions.

| Height in one pane | What stays visible | Ski triangles | Board triangles |
| --- | --- | ---: | ---: |
| Above 6.5% | Full rider and equipment | 2,153 | 2,065 |
| Through 6.5% | Simpler helmet, boots, bindings and decks, with both running edges and pole tips | 1,554 | 1,506 |
| Through 5% | Fewer jacket and pack panels, with the same anchor points | 1,169 | 1,121 |
| Through 3.8% | Continuous sleeves and trousers through the solved joints | 533 | 485 |

Run `./gpu-env target/quick/guns winter OUT 960x540 pass` from `core/`. The board waits for the left-hand skier, then catches up. Watch the skier and the pole shadow in frames 34, 55 and 85, then 211, 244 and 265 on the way back. Count from zero. At 24 fps the first picture is tick 75. Compare the same frames against a build with the previous traffic drawing code. The 1080-line outline test measures the extremes of the drawn vertices in 80 directions through each change. Check the moving colour and folds by eye too. In the first comparison the yellow centre of the goggle strap spread around the back of the head. Keep its endpoints aligned with the angular width of the close helmet stripe.

### What the smaller riders saved

On the 1366 × 768 hardware browser run, median moving geometry for a clear split descent fell from 3,480,896 to 2,450,776 bytes per frame against 15b48c0f. That is 29.6% less. In snow it fell from 3,643,848 to 2,612,664. The initial web transfer grew by 4,031 bytes. At the closest pass, the full frames matched from picture 265 through 281. Elsewhere the largest change was 200 pixels of a 960 × 540 frame.

The clear split run held 60 fps. Median time on the GPU for the opaque pass increased from 12.32 to 13.43 ms in that sample. The snowy wing run took 18.6 ms at the 95th percentile for frame intervals. The [follow-up timing check](../../work/alpine-wing-timing.md) covers run order and repeated crossings of the 18.5 ms goal. Check the hardware again after changing materials.

## Snow contact

The simulation supplies normal load, lateral force, edge angle, slip and the local snow depth. A clean carve follows the loaded steel. A skid sweeps the projected length of the blade. Track points sit on the drawn slope and carry their original pressure after the rider moves on. The translucent pass shades the compressed bed, raised shoulder and rider shadow. It does not change the terrain height. Chips are visible at release. The fine spray expands behind the last flat station of the equipment.

Grooming follows a fixed set of lines in mountain coordinates. The shader varies the cross-slope lighting with the teeth of each pass, older tracks and the loose snow between them. The landing wears through faster between the blue shoulders. Roll the camera and look along a track to check that fine ribs fade without popping.

Use the winter capture command from `core/` with these last arguments. Keep a new directory and the console log for each run.

| Capture | What to watch |
| --- | --- |
| `1920x1080 composition` | At tick 853 inspect the outside ski. At tick 980 compare the heel edge with the helmet view. Look for the cut meeting the tail and the shadow continuing across it. |
| `960x540 carve` | At 24 fps the first 86 frames follow skis and the next 86 follow a board. Each frame advances five ticks. Read the contact, skid, powder and landing channels beside the frame number. A clean loaded turn can have no skid at all. |
| `960x540 runout` | Watch a sideways stop on each base, then repeat riding switch. Check that the skid channel peaks before rest. Inspect both panes in the last four views. |

Run `node apps/web/test-alpine.mjs URL OUT snowpack` for the playable check. Two virtual standard controllers use the normal join and gear selection paths. Watch the same turns solo and with a second rider on skis, then repeat in fresh snow. The riders brake briefly and ride off the lip without a button jump. The test measures the approach before copying any frames. The GPU query covers the opaque pass. Check the frame intervals too, since those include the spray pass, simulation, browser and display scheduling. Only the local rider channels count toward the two-player assertion. Nearby traffic has separate stereo signals.

## Treeline and inlet

Compare f73e5171 with d8acd921 from the same point on Refinery Park. Look above the two orange markers in `ski-park`. The first line of trees used to end at a dark horizontal stripe. Small, fixed groups of spruce now overlap that boundary and thin out towards the inlet. Their roots follow the drawn triangles. The high bank uses aspect, elevation, local relief, slope and shelter to open up the snow. The distant texture fades separately along and across the hillside.

The near trees retain their previous locations. Sixteen spruce shapes have forked branches with snow folded over the ribs. The core of a crown uses at most 73 triangles, down from 83. The close branches use 610, down from 611. A temporary 526,338-byte grid collects cover from neighbouring trees at load time. It changes only the skylight channel and leaves single trees, open runs and cast shadows alone. The outer groups share the static mountain buffer and add no moving tree instances.

The following commands produce two matching sets of pictures with the quick build in `core/`. Repeat the captures in a checkout of the earlier revision with its own output directory. Use the Python environment from the web build.

```sh
./gpu-env target/quick/guns winter "$OUT/vista" 1920x1080 vista
./gpu-env target/quick/guns winter "$OUT/valley" 960x540 valley
python3 ../tools/qa/alpine-valley.py "$BEFORE/valley" "$OUT/valley"
```

The comparison tracks the far bank in x = 704…927, y = 136…231. It reports changes in 8-bit luma over 120 frames. In each 8 × 8 square it compares the two brightness changes around a frame. Inspect the three frames around the largest reversal, then watch the whole pass. Normal camera movement also changes brightness.

The spruce positions, height and width drive two kinds of shade. A well beneath the crown blocks skylight. A longer shadow follows the low sun and shortens where the ground rises. Both channels come from the same points on the drawn triangles. The static 1024 × 1024 RG8 texture occupies 2,796,202 bytes with its smaller levels. Both cameras share it. The tree line and distant snow breaks are art direction over the surveyed ground. They do not describe surveyed forest cover or routes.

Review `park`, `glide`, `chair-view` and `dual-tow` at 1920 × 1080. Append `valley` to the native winter capture command for the five-second wing pass. At 24 fps, watch the far bank, the tops of the spruce against the snow and the gap under each cable. Look for suddenly appearing trees or a line where the crowns end. In the `vista` set, check glades from both helmets and the reduced sight distance in storm light.

Run `node apps/web/test-alpine.mjs URL OUT treeline` for the moving comparison. Use `ALPINE_CANOPY=0` only for a reference build from before stand shade. The test leaves the camera above Mighty Mite in clear and storm light, then a second controller starts down Refinery. Check both active sports and the two viewports in the same render pass. All eleven texture levels should upload just once across these changes. The timestamp measures the opaque pass. Compare frame intervals separately.

### Forest comparison at f73e5171

The median span between the 5th and 95th percentiles of luma in the far bank rose from 49 to 81. The 95th percentile of absolute changes at a pixel rose from 2 to 7. The strongest tile reversal was at frame 70 near (816, 224). Small bright flecks changed around the trees. The line of trees stayed in place across frames 68 to 72. Check the finer detail for shimmer in motion.

The web transfer to the resort rose by 2,082 bytes to 8,310,769. The static mountain vertex buffer grew from 20,182,968 to 27,868,788 bytes. Index storage stayed at 9,823,608 bytes and the shade texture size did not change. Median moving uploads over three runs went from 1,290,340 to 1,284,868 bytes on a solo board and from 2,847,008 to 2,846,920 bytes for two riders in clear light.

In three paired 1366 × 768 browser runs on Metal, the new game’s 18 steady samples averaged 59.60 to 60.03 fps individually. The highest frame p95 was 18.5 ms and the highest p99 was 18.7 ms. A separate resize showed a 466.7 ms gap. The machine was shared and reported heavy thermal load. Apple TV is unmeasured.

The median of the three opaque GPU medians went from 12.78 to 12.65 ms for one board and 12.26 to 12.91 ms for clear split park. In snowy wing flight it rose from 7.80 to 12.52 ms. That increase was present in all three pairs, including the reversed order. The median of GPU p95s for that flight rose from 12.65 to 13.11 ms. Keep the [timing investigation](../../work/alpine-wing-timing.md) open. Compare the same ticks with and without the outer groups, then with and without the extra shading.

## Summit Dive

From `core/`, run `target/quick/guns winter OUT 1920x1080 powered pair remote`. Add `pad` for controller input or `movie` to capture a sequence at 24 frames per second. A custom input file replaces the clear-weather line in `crates/guns-tools/src/drive/summit.txt`. Its clock starts at one on the first airborne tick. A pair of tick numbers and a key name holds that key for the inclusive interval. A tick and a name save a still. A tick range and the word `movie` select part of the film. The `storm` option changes the wind. Use `target/quick/guns winter OUT 960x540 powered ../tools/qa/summit-storm.txt storm` to replay the windy line. The rider releases the last steering correction before contact while still holding the flare.

Check both edges of the landing lane. Make two copies of `summit.txt`. Append `7420 7649 LEFT` to one and `7420 7529 RIGHT` to the other. Run each through the clear-weather replay above with its own output folder. For a continuous approach append `7880 8839 movie` and pass `movie` as well. At a591d262 the left run lands on tick 8556 and the right on 8531. Both put the skis about 16 cm inside the stripe and finish through all eleven rings.

First read the approach without the guidance text. Can you pick out a clear route past the lift, touch down and ski through the flags? Follow both tips as the wing folds. A successful score can hide a roof over the stripe or a post inside the lane. The clearance test projects the triangles of the lift and building meshes onto the snow and checks a three-metre margin on each side of the marked route. It does not measure moving chairs or replace the flight check.

The browser journey is `node apps/web/test-alpine.mjs URL OUT powered` from the repository root. Give it the local web build. It checks the pass charge, pitch and roll views, first ski impact, crowd, one payout and return to the summit. It controls frame timestamps for reproducibility. Measure frame rate in a separate run at normal speed.

Compare the idle rotors, bright boost rings and banked foil from behind. In helmet view the approaching gate must stay clear. The outboard panels pivot at the cases. The toe lugs stay on the skis as the heels lift. Check the last four seconds before contact at full size. The fan lights should fade, the legs should lower, the knee bend should absorb the impact and both tracks should start on the snow. The timing stripe belongs to the snow shader so it cannot cover the ski tips. Listen for the fan, edge and applause in that order using the silent graph checks.

## Repeatable review

Keep the game revision, route, weather, tick, lens, resolution and build profile with every capture. Compare the same frame at native size and the same move at full speed, then at half speed for contact. Keep the ordinary playable HUD visible in the acceptance reel. A separate clean frame helps diagnose the art.

From `core/`, the standard `./gpu-env target/quick/guns winter OUT 1920x1080` set includes the following views. Use the same player and input script for both sides. Use a distinct output folder for each revision.

| Look at | Evidence |
| --- | --- |
| Edge, body and spray | `outside-ski`, `heel-edge`, `toe-edge`, `park` |
| Ski tip, board tail and topsheet | `visor-tip`, `visor-tail`, `edge-view` |
| Valley and scale | `glide`, `chair-view`, `arch`, `meadow` |
| Two players and warnings | `pair`, `two-helmets`, `dual-tow` |

Create a local review with `python3 tools/qa/alpine-art.py BEFORE REVISION Review.md` from the repository root. Add `--after AFTER --candidate NEW_REVISION` to pair matching frames. Use a fresh report name. The report checks framing dimensions and file identity. Review the result by eye.

Use the `carve` and `reel` modes for movement and the browser journeys in [Alyeska](alyeska.md#checking-a-change) for play. Inspect both split cameras and 390 × 844, 844 × 390, 1366 × 768, 1920 × 1080 and 2200 × 1200 frames. The last size crosses the current multisampling cutoff. Inspect thin poles and lift cables there.

Follow the [frame budgets](budgets.md#time). Target 60 fps with 95% of frames at or below 18.5 ms and 99% at or below 22 ms on the fanless Mac and Apple TV 4K. Record cold start, moving, split-screen and resize results separately. Record the renderer, memory, uploaded bytes, shading time and load cost. Software renders prove composition only. A stationary desktop browser sample leaves moving and television performance open.
