# Light on the flight display

In a dogfight, press V to switch between the open HUD and the fighter cockpit. The open view is the default. C or a click of the right stick takes you outside and back to your chosen seat. On a phone, pause and tap View to cycle through HUD, Cockpit and Chase. You can also press the View row in Settings. The arrows beside the row adjust field of view. The game remembers your choice.

In the cockpit the instrument sits on the glass. Turn your head to see past the frame. If the other aircraft is beyond the glass, a small chevron gives its direction relative to your nose. A lead circle that would cross the frame disappears. It never gets pinned to the edge. Padlock clears the panel and shows the relative position strip. Release it to come back to your chosen view.

## From the seat

In the fighter cockpit, roll with Left and Right and pull with Down. Hold the pull as you look across the turn with J or L. I looks up and K looks down. On a controller fly with the left stick and look with the right. In a dogfight, pull back and sweep the stick up to 45 degrees either way at the same distance from centre to roll while holding the load. Full back pressure is available without a second button. On a phone keep the first thumb down to steer and drag a second thumb to look. Release just the look control to face forward again. With head tracking on, turn your head back to centre instead. The stick stays live throughout.

To check the fighter instruments, hold K or pull the right stick down. On a phone keep the steering thumb on the screen and drag the second thumb down, then hold it there. Lift just that thumb to look ahead. With head tracking, nod down to see the panel and a little farther to read the dials. With mouse look, drag down about a third of the window height. The default camera settles on the centre stack. A fixed field of view disables this adjustment. Looking out over a wing still uses the wide view.

Run `target/quick/guns raptor target/instruments 852x393 1 phone instruments` to see the forward view, whole panel, close view and return in sequence.

With the camera off, press and drag on the cockpit with the mouse or trackpad. Move right by a quarter of the window to look over the right wing, or a little farther to see the tail. Move up to look above the canopy rail. Hold still to keep looking and release to return to the sight. The drag sends the same angles as a head turn, so the view opens out as you look away. A quarter of the width sends 0.3375 radians, about 19 degrees of head turn before the game amplifies it to about 91 degrees.

The [published Raptor HUD field](https://ftp.idu.ac.id/wp-content/uploads/ebook/tdg/ADNVANCED%20MILITARY%20PLATFORM%20DESIGN/F-22%20Raptor_%20America%27s%20Next%20Lethal%20War%20Machine.pdf#page=79) is 30 degrees across and 25 high. This describes the optical field. The position of the eye and the size of the supports in the game come from the game model. From the braced forward eye the upper edge is 433 mm forward and 104 mm up. The lower edge is 499 mm forward and 129 mm down. The narrow lower corners are 139 mm either side. These leave about 31.1 degrees across the narrow part and 28.0 degrees vertically for the projection.

With vertical camera field v and picture aspect a, a centred 30 degree span takes up tan(15°) / (a × tan(v/2)) of the screen width. At 16:9, the former 78 degree view gave it 19%. The new forward 42 degree view gives it 39%. The phone and TV use 39 degrees vertically. The pilot sees the aircraft and terrain at the same magnification as the display. The default view opens back out progressively between 10 and 58 degrees of manual look. A sustained automatic glance in free flight opens earlier so the lower rim can stay visible.

Use the arrows on the View row in Settings for a fixed base field. Returning to the normal value restores automatic scanning. Saved widths are respected. The open HUD and padlock keep their wider search view by default. When padlock takes over or lets go, the camera limits the change in projected size per second. The cockpit and world share the same projection. On the way back from a rear combat lock the headrest stays clear until the view crosses the wing.

Run `target/quick/guns raptor target/sweep 1366x768 1 sweep` from core to inspect the transition. The numbered frames bracket acquisition at 205 and release at 390. The log gives the vertical field at each sample.

In a dogfight, tap T, A on the pad, Lock on the phone or Play/Pause on the remote to keep the other aircraft in view. You can stay locked all the way through a turn. After the first pass, as the other aircraft and the moving circle both come back inside the forward glass, the circle reappears above the strip. The brackets give way as you line up. Look away from the nose and the strip and brackets keep working. You never get a firing circle over your shoulder.

The SA bar sits on the left in landscape, inside the touch controls. Read the canopy view at the top, attitude and heading in the middle, then air data and range. A tall phone uses the bottom edge to leave the controls clear.

### Procedure padlock

Press Shift-T or B on the pad to watch the current reference. T alone works away from a tower. At a tower, plain T still transmits. In the closed circuit lesson Space makes the gear call. A on the pad keeps its radio or photographer job when needed. With a phone or remote, pause and choose the named lock. The same row releases it. Sound remains in Settings. Hold the lock key while locked to check the nose, then release to look back. A short tap lets go. None of these inputs request camera access.

In the circuit the load readout changes to signed vertical speed on downwind, base and final. On an active final approach fly toward the white diamonds beside and below the attitude indicator. The scales use the game’s approach error limits. They are not a model of a radio receiver. In Closed the gear call becomes available once the wheels are down and locked. A late extension still counts against the lap.

On the way home the reference is the runway threshold. On initial it is the far end. In the break the view looks across the horizon into the turn until the landing aim point clears the shoulder. The strip keeps the runway bearing throughout. Follow that point on downwind, through base and onto final. At flare, touchdown or a go-around the pilot looks ahead again. These are game camera choices. On the low route the view follows the next point on the ground. At the flypast it follows the fair. On a photo pass it follows the photographer. The lead pilot can check the wingman. In trail the leader becomes available when the flight reports contact.

In the F-22 pilot view the square bracket keys dim and brighten the HUD. On every device, pause and open Settings, More, HUD Light. Left and right adjust it. On a phone the minus and plus signs do the same job. Press the setting itself to return to 60%. The ten settings run from 10% to 100% of drive. The game remembers the setting. The same dimmer controls the ring during padlock. The strip and brackets keep their own brightness.

Centre the moving circle on the aircraft. A broken circle means outside recommended range. In range it closes. A thicker, brighter circle is the cue for a shot. The small winged circle shows the direction of flight. The padlock reference, menus, phone controls and chase view have their own colours and are independent of the projector.

## What is modelled

The picture already contains the outside light reaching the viewer. A projector adds one narrow green band. A wavelength-selective combiner reflects that band towards the pilot and passes most of the surrounding spectrum. Background light still contributes inside a symbol. See the [combiner coating description](https://gandh.com/products/optical-coatings-and-filters/optical-coatings/hud-combiner-coating), [HUD optics and contrast](https://www.helitavia.com/avionics/TheAvionicsHandbook_Cap_4.pdf) and [HUD human factors](https://www.hilarispublisher.com/open-access/airline-headup-display-systems-human-factors-considerations-2162-6359-1000248.pdf).

The following are assumptions for a game display. They have no aircraft-specific calibration.

- The emitter has a Gaussian spectrum centred at 545 nm, 6 nm wide at half maximum.
- The reflector peaks at 83% at the same wavelength, with 18 nm width at half maximum. Transmission at each wavelength is 92% less the reflected fraction. The balance is loss.
- The model uses the [CIE 1931 two-degree observer](https://doi.org/10.25039/CIE.DS.xvudnb9b) under [CIE standard illuminant D65](https://doi.org/10.25039/CIE.DS.hjfjmt59). The two reference tables are from the International Commission on Illumination, 2019.
- Light spreads with a Gaussian standard deviation of 0.34 output pixels. This models the combined softness of the drawing and the screen. It is independent of the resolution used for terrain.
- Full drive represents three times the reference daylight luminance before reflection. Power varies with the square of the control setting. The brightest symbol gets full power, with ordinary lines at 54%. These choices set the range of the control on an ordinary display.

## From spectra to pixels

Run these from the repository root. The first run fetches two small public tables and checks their hashes. Subsequent runs work offline. The survey can also run in a CPU notebook with the script and the two tables alone.

    python3 tools/hud-optics.py --cache core/target/hud-ref --survey --check
    python3 tools/hud-optics.py --cache core/target/hud-ref --write

The reference integrates spectra from 380 to 780 nm in 1 nm steps. Its two luminance ratios measure how much of the emitter reaches the pilot and how much daylight passes. Their quotient converts projector output to the same scale as the outside scene. The projected colour is converted from XYZ to linear sRGB and mixed towards equal-luminance neutral just enough to make it displayable. An RGB screen can approximate the appearance of the green but cannot reproduce its spectrum.

The edge fit integrates a blurred half-plane over one pixel and fits a cubic step at fractional offsets. The survey checks rotated edges by integrating over 40 by 40 points inside each square pixel. It also sweeps source peak, bandwidth and filter tuning. The offline model also integrates daylight before and after the filter in all three primaries. At the reference white, the uncorrected red, green and blue ratios are 0.969, 0.691 and 0.945. Applying these directly gives the sky a strong rose cast on a monitor. The game keeps the calculated luminance and one eighth of the colour shift as a display choice. The resulting three gains replace the old green tint in the glass material. The shader accounts for additional reflection at shallow angles relative to straight ahead, so it does not charge the normal-incidence loss twice. The two shader passes share eight generated numbers. The runtime does no wavelength sampling.

The GPU reuses a one-byte intensity mask at display resolution. The second pass covers only the 64 by 64 pixel tiles touched by the strokes, without reading the scene back to the CPU. The brightest stroke wins at a join so the ends of the segments in a circle never light up twice. The compositor adds light in linear colour. For incident light L the emitted colour is the phosphor vector times w, where w = L / (1 + L). The old blend let through a fraction 1 − w of the scene. The brightest primary exceeds w, so it clipped on white cloud while the other channels stayed close to white.

The blend reserves headroom for green and transmits the larger of 1 − emitted green and (1 − w)². The second term keeps some background detail visible at high drive. This is a display compromise for standard dynamic range. The same equations apply over the sky and the ground, without reading back the scene. At zero coverage the scene is unchanged. There is no tinted rectangle under the instruments.

On a small screen a moving tick can divide its light equally between two rows. Neither row then shows the full colour of the line. Before applying the symbol intensity, the display adds up to 4c²(1 − c)² to the fitted coverage c. Half coverage becomes three quarters, while clear pixels and solid cores stay unchanged. The correction fades in between 30% and 60% drive and fades out between one and 2.5 pixels of stroke width. Both fades use a cubic smoothstep. This helps thin graduations, leaves the lowest three settings alone and adds no border. It is a screen adjustment after the optical model, independent of the projector artwork in Blender.

## Moving in the seat

The framed flight display uses [collimation](https://www.aviationtoday.com/2021/01/13/quality-considerations-aviation-head-displays-huds/). Each point of a fixed symbol has a direction in aircraft axes. Turning the camera projects that direction into the new view. Motion across the seat moves the nearby supports against those distant directions. It can mask part of a scale. It cannot stretch the spacing or move the airspeed index relative to the nose.

The direction of a point at display coordinates x, y is proportional to (sx, −sy, 1) in aircraft axes, with s = tan(15°) / 193. Positive y runs down the display. These are layout choices for this game. Zero on both axes is the aircraft nose. The speed and altitude pointer tips lie on the waterline. They sit 108 units either side of centre with scales on. The digital boxes move outboard as their lettering shrinks. The heading tape, air data and lettering share the same projection. The pitch bars, velocity and sight already have their own directions in the world and only need the limits of the clear space between those tapes.

When looking ahead in the F-22 the pilot braces against changes in vertical load. One third of the usual vertical head travel remains. The rest returns as the pilot looks away. Nod, roll, sideways motion, stick response and the load on the aircraft are independent of this camera adjustment.

## Reading the projected marks

The [T-38C flight manual, page 1-150](https://usaf-sig.org/index.php/references/downloads/4-technical-orders/38-type-specific/127-t-38-talon-northrop?download=566%3At-o-1t-38c-1-flight-manual-t-38c-15-06-2008#page=169) describes the trainer’s F-16 display option. The [DCS F-16C guide, items 11 and 13](https://www.digitalcombatsimulator.com/upload/iblock/3dc/5p9ejw7gi488n9zd15csrxxs8os2dflk/DCS_F-16C_Early_Access_Guide_EN.pdf#page=91) is a simulator reference. Neither source establishes the operational F-22 display.

- Near vertical, the star marks straight up. The striped circle marks straight down. The long arm points back toward level. The mark stays on the world direction as you move your head. It replaces the nose symbol when the two meet. The flight path marker takes priority if it overlaps. The game keeps both marks out of the close aiming view.
- The waterline follows the aircraft nose. The long solid line is level. Read the dive angle at the inner elbow. With the nose up 1.9 degrees and the wings level, the first dive bar is 6.9 degrees below the nose and five degrees below level. Outside a firing pass, when level leaves the central window of the cockpit display, a short dashed line on the nearest edge shows which way to find it. The dashed line has the horizon’s bank angle. Do not read it as zero pitch.
- Climb bars are solid with the outer ends turned down. Dive bars are dashed with the inner ends turned up. A bar for a 30 degree dive slopes down and out by 15 degrees before camera projection. Both sets of elbows point back towards level through a roll. The bars are five degrees apart through 60 degrees, then ten degrees apart.
- The winged circle shows the direction of travel. With enough room, its centre lies on the projected velocity vector. It can pass below the pitch bars between the two readouts when the gear, fuel and ammunition indications leave that space free. An X across the circle means the vector lies beyond the available space. Use the crossed mark only to see which way it went.
- The game reserves room for the numbers and for the moving sight. In a firing pass it keeps just the horizon or the nearest visible numbered bar. Even when the middle of the horizon has gone off the glass, a clear length of line in a corner takes priority. A fragment shorter than the radius of the aiming circle does not count. When the sight or the other aircraft would be hidden by the circle, the circle yields. This decluttering, the one-degree end strokes and the limits of the drawing area are choices for the game.

The phone controls sit in front of this projection. Only their own footprints use [Apple’s glass material](https://developer.apple.com/design/human-interface-guidelines/materials) or a browser backdrop filter. The world under the flight instruments stays sharp. With reduced transparency or increased contrast the control backgrounds become opaque.

## Reproduction

From core, run the ignored graphics check on a machine with a GPU and compare the same pass at two settings.

    cargo test --locked --profile quick -p guns-tools --bin guns hud_light_on_dark_ground -- --ignored --nocapture
    cargo build --locked --profile quick -p guns-tools
    target/quick/guns dogfight target/dim 1366x768 1 keys hud=3
    target/quick/guns dogfight target/bright 1366x768 1 keys hud=10
    target/quick/guns raptor target/recovery 1440x900 1 keys attitude
    target/quick/guns raptor target/small 852x393 1 phone attitude

The light check reads back the rendered image at all ten drive levels, including a line joint, a control over a projected line and the adjacent undrawn pixels. It checks green minus red on white, plus a one-pixel graduation at eight offsets. This measures chromatic separation in the display output. It does not measure perceived legibility. Its timings cover batches of overlay draws and submission on the named device. They exclude flying and drawing the world.

The last two commands capture the same dive and recovery with a desktop and a phone aperture. Compare the dive, pull, level and climb pictures and their exported line segments. The attitude replay uses the same stick inputs on both.

## Keeping speed in a turn

The dogfight opens at military power, the highest setting without burner. A hard pull costs speed. If the jet runs out of speed it can no longer sustain the same load, even with the stick fully back.

In the framed dogfight view, read the thin line at the point of the left airspeed index. Up means gaining speed. Down means losing it. With scales on, the end shows where the airspeed will be in six seconds if the present rate holds. An arrowhead at the end of the scale means the prediction has reached the display limit. With scales off the arrow shows direction and strength. The line clears when speed steadies, the index moves aside, the sight crosses the line or the view would cut it short. The interval comes from the [airspeed trend vector in the G1000 guide](https://static.garmin.com/pumac/G1000%3ADiamond_PilotsGuide.pdf#page=37). Its use here is a game aid.

On a phone, tap the upper stop to select full burner or the middle stop to return to military power. If you drag beyond either end of the rail, the first movement back changes the lever. On a keyboard, 3 or 0 selects full burner and 2 or 9 returns to military power. The speed line never changes your throttle.

## Reading the glass in free flight

The left pointer reads calibrated airspeed in knots. Its scale labels are tens of knots. The right pointer reads altitude in feet and its scale labels are hundreds of feet. The tape moves continuously while the altitude index rounds to the nearest ten feet. The box above the horizon reads magnetic heading. The diamond on the heading scale gives the direction of the selected runway, stopping at the end of the scale when the turn needed is larger.

The short fixed reference follows the nose. The winged circle follows actual velocity. At low incidence the circle has priority. A cross through it means it has reached the limit of the display. The pitch bars continue past the nose even when the circle reaches that limit. The automatic look into a turn reserves 18 degrees below the nose for the lower rim. Looking around by hand, turning the head and padlock can take the glass out of view. The controller diagram is available on L3 and pause.

## Fighter front panel

The panel follows the [USAF F-16C front view](https://commons.wikimedia.org/wiki/File:F-16C_cockpit_m02006112700032.jpg),
the [wide-angle HUD](https://www.f-16.net/g3/f-16-photos/album03/album72/aad) and the
[centre console](https://www.f-16.net/g3/f-16-photos/album03/album72/aah).
The exterior, flight model, optical aperture and eye remain those of the existing fighter. The keypad,
switches and warning scope are visual models. The displays show game telemetry. The small upper window
shows magnetic heading, altitude in feet and airspeed in knots. The three auxiliary needles represent
throttle command, delivered power and Mach. The left dial has a long low-speed arc for approach. It reads hundreds of knots, with
150 knots at three o’clock and the moving Mach scale under the top index. A separate numeric
readout retains the actual calibrated speed when the pointer reaches its 80 or 850 knot stop.
The Mach marks move under a fixed index. A numeric value below it reads to hundredths from 0.50 to 2.20 and clears outside that range. The right dial makes one turn per thousand feet.
The centre counter shows total feet, including the thousands. The game uses geometric altitude
and has no barometric setting. See [the scale references](facts.md).

The left screen shows the four control positions after mixing. Read the inboard tips
of the white wedges against the neutral marks. The right screen labels magnetic bearings
in tens of degrees until the approach receiver needs that space. The angled filters beside
the hood are unlit. Neither page simulates the production aircraft’s avionics software.

The cockpit uses the open view’s distant silhouette aid for the opposing fighter.
It fades to true scale by 400 metres. Magnification uses the display height so a change
of internal rendering resolution cannot change the apparent range. The cockpit frame
still blocks the view. Run `target/quick/guns contact target/contact 852x393 1 pass cockpit`
to see the opening pass through and beyond the left support.

To rebuild, extract the three cockpit files from revision e76207959 into a separate source folder.
Run `python3 tools/viper-panel.py SOURCE core/assets/models FONT` from the repository root with Pillow
and a condensed bold TrueType font. The shipped labels use Arial Narrow Bold. The generator rebuilds
the front assembly and reuses the articulated controls and pilot. It keeps the colour and surface
maps at 2048 pixels square. Keep transparent RGB values in the detail map, which encodes metal in alpha.

The left indexer follows the [three-light convention](https://www.flying-peregrine.com/files/f-16c-manual-en.pdf#page=22).
With the gear down in flight the green circle covers one degree either side of the current wing’s
approach angle. Above that band a red chevron points down. Below it an amber chevron points up.
The lights go out on touchdown. The reference angle is the one the game uses for the approach bracket.

## Reading the approach

The right screen, HUD and side bar use the same magnetic heading. The amber dot marks magnetic north and the fixed white line at the top marks the nose. The three digits below the compass include leading zeroes. A heading just west of north can round to 000.

The round instrument below the attitude indicator follows the [horizontal situation indicator layout in the F-16 simulator manual](https://cdn.falcon-bms.com/docs/4.37/TO%201F-16CMAM-1%20BMS.pdf#page=176). Read magnetic heading at the fixed top index. Each short tick is five degrees and the numbers are tens of degrees. Turn right and the card turns left underneath the fixed aircraft. On approach the amber arrow points along the runway. Its centre section shows lateral error against two dots either side of centre. The game supplies the course automatically. There is no course selector or radio tuning on this instrument.

With the landing aid active on final, the arrow points along the runway, even with the nose turned into wind. The middle bar moves toward the centreline. The diamond to the right moves down when high and up when low. Both indications use the same errors and scale as the side bar. They clear at flare or when the approach is no longer active. This is guidance from the game’s runway geometry.

From core, run `target/quick/guns landing target/approach 1280x720 1 plates` to compare the final approach and flare. Two check sheets hold the nose on runway heading and reverse the horizontal and vertical errors. A third turns the nose 90 degrees right with the runway fixed. Run `python3 ../tools/check-approach.py target/approach` with Pillow to measure both cues and check that they disappear in flare.

## Checking the flight controls

Look down with K. On the left display the outer pair of gauges follows the left and right ailerons. The inner pair below them follows the stabilators. The centre tick is neutral. A bar above it means trailing edge up. The end ticks mark full travel. In flight with the wheels up, apply the speed brake and watch both ailerons rise together. Roll input still moves them differentially. With the wheels down the brake no longer raises the ailerons.

The diagram is a game display. Its four readings come from the same surface positions that drive the aircraft model. The silhouette depicts the aircraft that supplies those readings.

## Reading the panel at reduced resolution

The cockpit and the world share the same light meter. The coaming still blocks sunlight even when it is redrawn at a higher resolution. The second pass shades the actual opaque surfaces at display size. The combiner still transmits the outside picture. Exposure, glare and loss of vision in a pull apply to both. The green projector is a separate pass.

This applies to a single F-22 cockpit with four samples, ordinary scene enlargement and an eight-bit output up to 4096 × 2160 pixels in area. A scene at native resolution already draws the cockpit at display size. Split screens and the external temporal scaler keep their own depth and colour paths.

From core, check the same downward glance at four scene sizes, through tunnel vision and blackout, then beside a second pilot and back. The 1600 × 900 run compares the contrast across each keypad edge with the full-size render.

    target/quick/guns raptor target/deck-read 1600x900 0 keys check-deck

## Inspecting the model in Blender

The airframe and cockpit use the same eye locator. From the repository root, rebuild the mounting in a separate file and open both meshes in a packed Blender scene with these commands.

    python3 tools/raptor-glass.py core/target/combiner.glb
    blender -b -t 2 --factory-startup -noaudio --python-exit-code 1 -P tools/raptor-scene.py -- core/target/raptor.blend core/target/combiner.glb

The three cameras show the airframe, pilot view and mounting. The simulator projects live symbols after rendering the scene. The editable glass in Blender remains clear.

To include the actual instrument artwork in the same file, build the picture tool and use its projector export. From the repository root run

    (cd core && cargo build --locked --profile quick -p guns-tools && target/quick/guns projector target/plates 1920x1080 1)
    (cd core && target/quick/guns raptor target/recovery 1440x900 1 keys attitude)
    (cd core && target/quick/guns dogfight target/pass 1920x1080 1 keys plates scales)
    (cd core && target/quick/guns raptor target/pass 1920x1080 1 keys plates scales)
    blender -b -t 2 --factory-startup -noaudio --python-exit-code 1 -P tools/raptor-scene.py -- core/target/flight.blend core/assets/models/cockpit.glb core/target/plates core/target/recovery core/target/pass
    blender -b core/target/flight.blend -t 1 -noaudio --python-exit-code 1 -P tools/check-raptor-glass.py

The last command checks the packed curves against the actual cockpit triangles. It casts rays from the eye through the centre and eight points on the rim of each stroke, sampling at most a pixel apart along the line. All rays must hit the pane and miss the support. It also locates the two five-sided air data pointers on the Blender curves. For each forward view it computes the angles from the camera to those two tips in aircraft axes. A spread above 0.001 degree fails the comparison. The instrument check looks down far enough to lose the pointers and participates only in the glass check. These tests sample the exported poses.

In Blender, use the scene selector for Level flight and In the turn. The optional recovery folder adds In the dive and High angle of attack. The last folder adds First pass and Tracking the target from the keyboard dogfight replay. The downward look adds Instrument check. Select it to see the panel from the seated pilot’s eye. Each uses the same editable pilot station. The outside view is a packed still from the corresponding second of the flight with the cockpit and HUD switched off. The first five rows of each .hud file contain width, height, vertical field of view in radians, then the eye position and three camera axes in aircraft coordinates. Each remaining row describes a projected segment in pixels with its width and relative intensity. The exporter omits menus and controls.

The pilot scenes reproduce the projected angles at those camera poses. Each line is an editable spline grouped by intensity. A virtual image 20 metres from the camera approximates a distant focus for each still. The material uses the generated projector colour. Blender lighting and anti-aliasing differ from the live display. Use the game for moving the head, changing drive or evaluating the signal against white.

A panel PNG stores what the six instrument tiles emit at that instant, before reflections and the pilot’s eyesight. The matching .screens file gives each mesh name followed by its left, top, width and height as fractions of the sheet. The renderer supplies those rectangles, the jet state and the display shader. In Blender each scene shares the screen meshes and assigns its own materials. The airframe uses the level-flight pages. An older export without a sheet still opens with unlit pages. The instrument check is a snapshot, so changing the pose of the Blender camera does not advance the readings.

## Checking camera directions

On a laptop, Option-K starts or stops tracking and Option-J centres the view. In a browser use Alt in place of Option on a PC. Camera access starts only on request. The Mac app uses Vision and the web build runs its detector in a local worker. Test the web version on a secure origin or localhost.

The first reading after starting or recentring sets straight ahead. If the detector loses the face for a quarter second, the view eases back towards the nose. Two consecutive readings within three degrees of each other after amplification give a steady view another 100 ms to bridge a slow frame. During this interval only a matching direction can resume without confirmation. The old centre stays in memory. To pick up the turn again, two readings must arrive less than a quarter second apart and agree within 12 degrees on each axis before amplification. Only that first sweep back to the turn has a speed limit of 540 degrees per second per axis. Manual look and padlock keep priority. These are game settings.

Where supported the web adapter transfers a video frame directly to the detector. If that fails it uses a bitmap. It discards a copy that predates recentring or takes 250 ms, and rejects a stale result from either path.

Both camera adapters use a rolling deadline at 30 pictures a second. The Mac uses the timestamp on the camera sample and the browser uses the video callback time. The timing checks alternate between on time and four milliseconds late at 24, 30, 60 and 120 Hz. They measure the scheduler with the detector available, not the rate a particular camera or detector will deliver.

Both adapters send angles in radians. Turning right and looking up must each increase the corresponding angle relative to the first frame. The camera image is unmirrored. The nose therefore moves toward image left when the pilot turns right. An upward nod reduces the pitch angle returned by Vision. The web worker extracts the outward face normal instead.

Use the [MediaPipe reference mesh](https://github.com/google-ai-edge/mediapipe/blob/master/mediapipe/modules/face_geometry/data/canonical_face_model.obj) to render five static frames. The generator checks the input digest. Only the test needs Blender and the mesh. The Mac check invokes the same Vision request and angle conversion as live capture. The browser check uses a synthetic video track and the packaged worker, including its actual face detector. Neither check requests webcam access. They check direction and approximate magnitude, leaving real lighting, latency and frame rate to live testing.

From the repository root, with Playwright available and the packed site at core/target/site, run the following. The Swift check needs a Mac. The last command also runs without the frame directory for a camera lifecycle check alone.

    mkdir -p core/target/head-check
    curl -fsSL https://raw.githubusercontent.com/google-ai-edge/mediapipe/master/mediapipe/modules/face_geometry/data/canonical_face_model.obj -o core/target/head-check/canonical.obj
    blender -b -t 2 --factory-startup -noaudio --python-exit-code 1 -P tools/face-frames.py -- core/target/head-check
    xcrun swiftc -swift-version 6 apps/apple/macOS/HeadCamera.swift tools/face-angles.swift -o core/target/head-check/angles
    core/target/head-check/angles core/target/head-check
    node tools/test-tracking.mjs core/target/site core/target/head-check

## Swift trainer interior

The Swift flies from the front seat. Look back across the wing during a locked circuit to see the instructor through the partition. The far bow and instructor need the same depth range. Otherwise part of the bow paints over the helmet. The opaque cockpit can use the same display resolution pass as the Raptor when the outside picture runs smaller.

The cockpit is an interpretation. The [museum aircraft photographed from the side](https://commons.wikimedia.org/wiki/File:T-38A_Talon_cockpit.JPG) shows the joint between the canopies and the retaining strips. The inner section, latch bodies and pad are built to the game's model. The card underneath the warning lights uses the lesson's pull-up speed, downwind spacing and base bank limit. Its paint and the headrest grain occupy a previously unused area of the Swift atlas. They go through normal lighting, shadow and texture filtering.

From core, create `target/swift` and run `target/quick/guns trainer seat,seat-down,seat-turn,seat-back,seat-card,seat-card-turn target/swift 1280x720 1`. The two card shots narrow the inspection camera to 15 degrees. Normal play keeps the pilot's chosen field of view.

### Instructor in the turn

The rear pilot turns into the bank and tilts the helmet back towards the horizon. This is a visual approximation driven by the vertical component of the right wing axis. It does not steer the aeroplane or the camera. A fixed socket on the chest and a moving valve on the mask determine the hose displacement. The seat, partition and pilot share the same depth range in the cockpit.

Run `target/quick/guns trainer seat-back,seat-instructor,seat-instructor-turn target/swift 1280x720 1` for the normal view and two inspection views. For a comparison during a circuit, run `target/quick/guns trainer app target/swift 1280x720 1 closed keyboard easy lock 70,78,80,86,116`. The keyboard fixture requests runway lock during the break.

### Fighter final approach

In the forward cockpit view, read the flight path circle against the runway.
The bracket to its left shows angle of attack. A circle above the middle
stroke means slow. The split vertical bar shows which side the course is on,
and the horizontal bar shows where the glide path is. The bars follow the
horizon through bank. A crossed circle is clipped to the edge of the display
and cannot give an aiming point, so the guidance bars are suppressed there.

Hold K to check the panel. The attitude indicator uses the same deviations
on fixed case axes. The yellow needles move behind the white aircraft.
The needles go away in the flare. These displays use the game's selected
runway geometry and the same error limits as the course display. There is
no radio receiver, frequency selection or model of transmitter coverage.

### Reading the two moving scales

Hold K to look below the keypad. Read the card between the two fixed
pointers on each side of the attitude ball. The left card gives angle
of attack in degrees from −5 to 32. The green band follows the same
on-speed target as the approach lights. It centres on 12 degrees with
the original wing and 14 with the corrected wing. Red is slow and amber
is fast. The right card gives vertical speed in thousands of feet per
minute. White above zero is climb, black below is descent. Each small
division is 100 feet per minute. The scale stops at 6 in either direction.

### Checking the wheels

In manual flight press G or D-pad down. Look below the left display.
The wheel-shaped grip moves to the selected end of the slot immediately.
It glows red while the wheels disagree with that selection, including
while the doors open. Wait for three green lights before counting the
wheels down. On retraction the lights go out, and the grip returns to
white once the wheels are stowed. The lamps require engine power in the
simulation. A dark panel alone does not confirm a gear position.


### Through vertical

Run `target/quick/guns raptor target/loop 1600x900 1 keys loop` or
`target/quick/guns raptor target/small-loop 852x393 1 phone loop`.
The replay uses gamepad input to pull through a loop. It saves six views and
projects the strokes back into the world to check the long arm at both poles,
the nadir rim and all twelve chords. The arm follows the horizontal component
of the nose. At exactly vertical, where heading is undefined, it follows
the aircraft pitch plane. See [display references](facts.md).
