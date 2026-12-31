title: Walk the flight line with planted boots
area: people
rank: 15
size: 1h
state: underway
branch: native-raptor-view
needs:
skills: graphics, web
files: apps/spellrun/game.mjs apps/spellrun/pilot.mjs apps/spellrun/helmet.mjs apps/spellrun/scene.mjs apps/spellrun/pack.sh apps/spellrun/test/rig.mjs apps/spellrun/test/pilot.test.mjs
---
## Why
The first person a player sees used to slide across the pavement and snap around on a change of direction.

## Good looks like
The pilot takes the weight on one boot, rolls the other forward and turns through short steps. On stopping, the arms settle, both boots stay still and the pilot looks around. The helmet turns independently and the mask hose flexes with it. Drivers lean into bends and tuck on a boost.

## Prove it
Run `node --test apps/spellrun/test/*.test.mjs` from the root. Pack the page with `bash apps/spellrun/pack.sh OUT` and serve OUT. Open `/?arrival=1&audioQa=silent`. Walk with W, circle with Q, release both, then walk across the view and back toward the camera with D and S. Start a kart trial and steer through a turn.

In a ten second capture at 30 frames per second on Metal the planted leg carried the hips through the step and the pilot stood upright at rest. The earlier stance kept both knees bent. A reversal test also exposed an overextended support leg. The pilot now steps sooner and pivots the boot if it reaches the limit.


## Jog and headset check
Hold Shift with a direction, press the left stick while moving, or drag beyond the walking radius on touch. C switches between a full view and a close view. Turn with Q or R. At rest, watch the pilot glance across the apron, touch the headset, then look down the taxiway. Start walking during the gesture to check that the arm returns to the stride.

The walking test checks support and braking. The jogging test looks for a period with both boots airborne as well as a stationary support boot. It checks the height and speed of the recovering heel and the direction of the knee pads at 30, 60 and 120 frames per second. The gesture test measures the gap between the glove and the earpiece, then starts the pilot moving.

## Recover from a disturbed stride
Each ankle has a position and a contact history. The pilot observes signed fore-aft separation and relative ankle height now and at three delays separated by an eighth of a stride. This includes a quarter-period delay to distinguish the two directions of travel. A small adaptive readout learns a correction to the current observation. Each correction is compared with the actual sample 50 ms later, using the features that made the forecast. Only the current session holds that history.

The predicted motion drives four damped modes for hip twist, weight transfer, shoulder turn and arm swing. The feet still determine the stance and the leg solver respects their reach. The test disturbs all four modes and checks recovery after half a second with identical contacts. It also tests the prediction after a cadence change. These checks concern the animation controller, not measured human motion.

## On iPhone
The app bundles the apron, its pilot and the kart trials. Camera switches between near and wide. Fly and Storm Wings switch to native flight. The aircraft button returns to the apron. A paused race also offers a return. Check a phone build from the same revision as the browser. Verify that the installed build number advanced in place and check the Guns Only folder in Files.

## Human motion reference
The data used in this project was obtained from [CMU Graphics Lab Motion Capture Database](https://mocap.cs.cmu.edu/). The database was created with funding from NSF EIA-0196217.

The pilot's base motion uses six [subject 16 trials](https://mocap.cs.cmu.edu/search.php?subjectnumber=16). To reproduce the fit, place the [MotionBuilder conversions](https://github.com/una-dinosauria/cmu-mocap/tree/master/data/016) of 16_15 and 16_35 (walk and jog), 16_08 and 16_57 (stops), and 16_41 and 16_43 (left and right turns) in a local directory with their original .bvh filenames. Add 09_04 and 35_18 from the same collection for the running stride and 07_04 and 08_04 for the slow walk. Run `python3 tools/fit-stride.py DIRECTORY > stride-check.mjs` and compare with `apps/spellrun/stride.mjs`. The fitter checks all ten inputs against their recorded hashes. Only the fitted curves ship.

One phase and a walk-to-jog blend drive twenty-eight channels on each side. The fit averages four walking cycles and five jogging cycles, counting both sides. Six harmonics preserve the timing of shoulder rotation, elbow flexion, pelvic rise and foot recovery. The game chooses the landing point and cadence from current movement. The delayed contact model continues to adjust the upper body. Starts, foot placement and idle gestures are procedural. Three performers contribute to the jog. Walking and directional transitions still follow one performer. The game drives the phase externally. These checks do not establish an autonomous human gait attractor.

## Flight suit and glove check
Look at the recovering knee from the side and the headset gesture over the shoulder. Each sleeve and trouser leg has one continuous surface. The knee pad splits the angle between the two bones. The inside of the bend follows a circular arc tangent to both limb segments, with clearance for the fabric when the elbow closes tightly. The cloth texture uses the original cut of the garment.

The first headset reach exposed an inverted fold and a rigid tab poking through the sleeve. Check triangle winding throughout the gesture and watch the individual fingers extend around the ear cup. During a jog they close again. The thumb stays fixed to the palm. These poses are hand-authored. The suit follows the skeleton and does not simulate loose cloth or collisions.

## Change direction at speed
Run straight, reverse while a boot is down, then turn a quarter circle. The pilot brakes into the turn, looks toward the exit, steps around the support foot and accelerates again. Movement and animation take their heading from the same steering input. The scene converts the heading to the local tangent of the curved apron. The leg solver holds the predicted landing point during the last part of the swing, rolls the walking boot over its toe and keeps the stepping leg on its side of the pelvis.

The reversal check samples the larger of the two ankle displacements on each frame where the same ankle is within one millimetre of flat stance on both samples. It sums that travel over an entire start, run, reversal and stop on level ground. This measures drift near the ground. It does not measure the contact patch on the rolling toe or shoe movement on slopes.

## Arm recovery
Hold a jog, reverse, then stop. Through the pivot both elbows remain flexed and the outside arm opens for balance. On release the leading hand swings through first. Run again midway through the stop to interrupt the recovery. The wrist and fingers follow the current elbow bend.

The fitter measures upper-arm swing, spread and elbow bend relative to the shoulder line. It aligns stops by the leading hand and turns by the inside arm. The two clips in each pair are averaged. A damped controller keeps shoulder and elbow velocities continuous as the targets change. The reversal uses the quarter-turn reference stretched to the longer pivot. It is an approximation. In the side recording the hands now stay up during the reversal. In the front view the two arms finish their swings at different times.

## Spine, harness and standing balance
Stand still through the headset check, then watch the next glance. The belt moves across the planted boots. The supporting knee straightens while the opposite one bends. Start running during a weight transfer to check that the pose releases on input.

The fitter measures pitch and side bend from the lower back to the spine, the spine to the rib cage, and the neck to the head. The pilot uses the changes around each capture mean. Outfit proportions and the initial standing posture come from the rig. Five bones carry one jacket mesh. The webbing has intermediate sections and the vertices of each buckle share a set of weights. The shoulder pieces follow the sleeve roots, and the lower hose fitting follows the lumbar region. A headset reach originally folded the sleeve on the inside of the elbow. Dropping that shoulder by fourteen millimetres kept the hand on the ear cup and cleared the sleeve in the reach test.

The test follows the hem, both clavicles and helmet direction through a jog and compares both standing poses with fixed boot positions. The idle weight shift is authored. It models the pose and makes no estimate of ground reaction forces.

The web shell and its tests exceeded the 0.2 MB budget together. The rig checks now live beside the rig in the game package. The existing web test entry still runs them against its copy of the shipped modules. The packer excludes the test directory. The jacket remains one draw with five bone transforms. I did not measure frame time on a physical phone.

## Helmet, mask and moving equipment
Switch to the near camera and look around the pilot as the head turns. The lens follows the brow and clears the nose bridge. The stripe bends over the crown. The webbing rolls over the shoulder pads, and the hose bends with the mask while the other end stays on the vest. The first side view showed the hose folding into itself near the vest. Moving its lower guide forward and up kept the rings apart through the captured movement.

The ear cups and mask are original flight gear for the apron. They do not model a particular service helmet. The shell, fittings and paint share a draw, with separate glass. The rubber hose uses one indexed surface with 97 rings of 12 vertices. Each frame the centreline follows a damped guide. The section orientation travels along the line and the ribs are spaced by arc length. The rig test checks the two fitting positions and triangle winding while running, stopping and looking around. I did not measure sustained frame rate on the physical phone.

## Flight suit under load

Watch the outside of the right sleeve as the glove comes up to the ear. The cloth gathers along the inside of the joint, with less slack over the elbow. Short diagonal folds belong to the flat pattern. Bending the limb changes their depth and the shade of each valley. The stitch spacing follows the same pattern through a turn. The trousers use a different orientation for the folds behind the knee.

The first version pinched the inside seam and turned triangles inside out during the reach. The bend now follows the angle around the original pattern, independent of each ridge. Two smoothing passes share excess length between neighbouring rows with the ends fixed. The rig test checks all 300 frames of the jog, stop and reach. Sampling every third frame missed a crease behind the knee. This is a pose-driven approximation. It does not simulate fabric collision or measure cloth tension.


## Loaded running and the whole-body signature

Run `python3 tools/fit-stride.py CAPTURE_DIRECTORY --survey` to check the full skeleton. Each of the 31 named nodes contributes position relative to the hip midpoint, two world rotation axes and their rates. That gives 558 values per frame. The third axis follows from the cross product. The report gives the root mean square length of each group of errors at each node. For walking, the fitter checks the following left-foot cycle. The short jog only supports a reconstruction check. The two sides in this survey come from the same person. This is a reference for animation, not a population model of healthy gait.

The same forward kinematics feed a smaller game model. The hips and hip helpers set the reference frame, the back and neck carry the chest and helmet, and the arm and leg segments carry the hands and boots. The finger bases and toes mark the ends of the hands and feet. Index and thumb rotations stay in the survey. The glove draws its own fingers around the controls and headset. The fitter places mass at segment midpoints. The pilot weighs 76 kg in the model. The belt, suit, pack, helmet, gloves and boots add 9.5 kg. Those masses, the spring constants and the load response are animation choices. The source captures do not measure this equipment.

The game reconstructs six harmonics per channel. At a steady jog the vertical spring supports the combined mass during stance. Its timing follows from matching the vertical speed at toe-off to the following gravitational arc. With the selected gear the foot supports the runner for roughly 0.234 seconds per 0.317 second step. Heavier gear lengthens stance and increases flexion, following the direction reported by [Silder and colleagues](https://pubmed.ncbi.nlm.nih.gov/25728581/) for running with a weight vest. The calculated force belongs to the vertical model. Steering, the walking vault, limb constraints and blended transitions can change the final pose. There is no estimate of individual muscle forces.

The ankle rolls about a planted heel or toe. The game solves both legs after accounting for the movement of body and gear above the pelvis. The regression compares the thigh swing, knee flexion and ankle reach with the fitted curve at the current phase. It also checks vertical acceleration and actual heel and toe travel in world coordinates. These are checks on the rendered rig at steady speed. An abrupt change of direction still gives the reach constraints priority.


## Running arms

Use the side view to watch the wrist rise as the opposite knee comes forward. The shoulder turns about the upper arm to guide the glove across the body. This leaves one hinge at the elbow, where the previous rig also applied two off-axis rotations and reduced the bend as speed increased. A fourth damped channel follows the sideways direction of the forearm. Braking and cornering blend that channel back towards the vest.

The fit uses a complete stride from [runner 9](https://github.com/una-dinosauria/cmu-mocap/tree/master/data/009) and two overlapping left and right strides each from [runner 16](https://github.com/una-dinosauria/cmu-mocap/tree/master/data/016) and [runner 35](https://github.com/una-dinosauria/cmu-mocap/tree/master/data/035). Contact establishes phase. Each person gets equal weight. All the running channels share the same six harmonics as before.

For a separate check, add 35_21 and [02_03](https://github.com/una-dinosauria/cmu-mocap/tree/master/data/002) and run `python3 tools/fit-stride.py DIRECTORY --check-arms`. Neither trial contributes to the coefficients. The second runner is absent from training. The figures below compare fitted curves over a complete stride in radians RMS. They measure the reference model before the rig applies clothing clearance, smoothing or steering.

| Trial | Runners in fit | Shoulder swing | Outward spread | Elbow bend | Forearm across body |
| --- | ---: | ---: | ---: | ---: | ---: |
| 35_21 | 1 | .111 | .052 | .090 | .180 |
| 35_21 | 3 | .038 | .055 | .087 | .158 |
| 02_03 | 1 | .247 | .155 | .249 | .154 |
| 02_03 | 3 | .176 | .157 | .176 | .135 |

Outward spread has slightly higher error in both checks. The other three channels improve. The sample is small and the performers wore different equipment from the pilot. The regression separately measures actual joint locations after all the rig adjustments.


## Balance through the stride

The capture places the left hip on positive X. The game places it on negative X. This reverses yaw and roll when transferring a pose. The regression reads the two hip and shoulder lines from the final world positions after the leg solve, spine motion and shoulder adjustment. Comparing their angles with the fitted curves catches a mirrored stride even when individual elbow and knee angles are correct.

During a fast walk, the step time shortens to keep the rear leg in reach. A step starts with the previous boot angle so the toe stays put during the transfer. The feet move closer to the line of travel in a straight run. Staggered boots have room to pass each other. A turn or stop opens the stance again. A separate test checks the pelvis between the original walk and run test speeds.

For all 28 channels, run `python3 tools/fit-stride.py DIRECTORY --check-run` with the same two extra trials. Relative to the original single-person fit, error decreases on 24 channels for 35_21 and 12 for 02_03. The lateral ankle error falls from 21.8 to 14.3 mm and from 38.8 to 25.4 mm respectively. Neck pitch and pelvic roll errors increase on both trials. The running fit uses the same weight per performer across all channels. There is no per-channel selection against the evaluation trials. Capture differences include the rest pose, speed and stride length of each runner. These errors measure the fitted curves. The rendered helmet uses variation about the fitted mean and the spine compensates for the load.

## Loading the knees in a turn

The trailing ankle can be too far back for the captured pose when accelerating out of a corner. Measure the trailing distance from the unrolled footprint and start raising the heel as it approaches full extension. The same toe stays planted during the roll. The knees take more of the load during a sustained turn, with a lag so an abrupt change of steering cannot instantly lower the hips. Spread the fractional simulation tick at heel strike over the last 60 ms of stride time.

For a repeatable check, stand for 24 ticks at 120 Hz, run straight, then release, turn right or reverse. Vary the input tick from 180 through 252 in steps of nine. Measure the peak absolute second difference of pelvis height divided by the squared timestep from the change through tick 414. Compared with 5e1cdfe2 the worst peak in m/s² changed from 31.3 to 27.9 on release, 125.6 to 37.4 on a right turn and 139.2 to 37.2 on a reversal. These are simulated joint accelerations, sensitive to timestep and stride phase. They measure discontinuities in this controller and do not establish human joint loads. The rig test samples four phases and runs the complete character update.

## Flight suit under load

The trousers carry the knee reinforcement, bellows pockets and checklist in the same mesh. Each pocket vertex stores a cell in the trouser pattern and interpolation weights. The renderer samples the four corners after bending and relaxing the leg, then adds the depth of the pocket and its individual layers. The cloth over the thigh takes up slack with knee flexion. This is a prescribed deformation driven by the solved leg pose. It does not simulate material forces or collisions with gloves.

The checklist and backing have matching centre samples. The rig test tracks their separation and motion through acceleration and stopping. The triangle winding check also covers the pocket layers during the run and headset reach. For visual inspection use a low camera looking across the leg during the transition from walk to run, then check the front of the trousers at rest.

## Carrying the arms past the thigh kit

The shoulders retain angular velocity as the steering heading changes. A critically damped spring follows the new direction while the captured shoulder swing stays on its original phase. A capsule follows the thigh in chest coordinates. The wrist, palm and fourteen finger and thumb segments steer the arm away from the capsule by rotating it at the shoulder. Probe contributions combine smoothly so a change of the nearest finger does not change the rotation axis. The elbow angle and bone lengths stay fixed during the correction.

For a repeatable turn, hold run directly forward from rest at 120 Hz. Switch to right at ticks 240 through 310 in increments of ten, starting afresh for each trial. For 100 ticks from the switch, measure the largest magnitude of the second difference of either wrist position relative to the character root, divided by the squared timestep. Against d4833e2c the largest value across the eight trials fell from 480 to 131 m/s². This is a measure of abrupt motion in the animation, not an estimate of joint load. The regression repeats the first trial through the first 60 ticks of the turn.

A separate test samples actual trouser vertices in glove coordinates, including the sewn pockets, during a walk, sprint, turn, stop and radio reach. Its spheres approximate the hand. It cannot rule out all triangle intersections between samples.

## Bilateral motion and recovery

The symmetric stride still controls contacts. For the arms, the fitter measures both sides of subject 16 simultaneously, using the same left contacts as the original fit. At matching contact phases it takes half the difference between sides. Advancing a half cycle changes the sign of odd harmonics, so the runtime adds the difference to one side and subtracts its phase-shifted value from the other. Two consecutive walks and one run contribute five coefficients each for shoulder sweep, spread, elbow bend and forearm direction. That is 60 additional numbers. The running baseline still averages the three performers.

The flight suit uses 42 percent of this performer's asymmetry. A shared respiratory phase blends between the two walk samples. This blend, exertion and recovery times are animation choices. The source trials do not measure ventilation. Rib movement carries the harness, hands and mask while the oxygen hose stays anchored at the lower vest. The regression compares the first breaths and later recovery after eight seconds at walking and running speeds.

On the apron the pilot picks a canopy at the start of a pause using the glass geometry of each parked aircraft. The closest one within 40 metres and 1.19 radians of straight ahead receives a glance. This is a directional check without occlusion testing. With no candidate the pilot scans the apron. Successive pauses vary the scan direction and duration, and a radio check only occurs on selected pauses.

## Supporting foot through a cut

Turn the knee pole partway toward the boot and carry more of that rotation into the shin. The heel rises earlier if the pivot leaves the trailing hip close to the reach limit. During a support exchange the unloaded foot can move sideways to make room for the landing boot. Keep the adjusted landing point for the rest of that swing so the next tick cannot pull the heel back to the original prediction.

For comparison against e828b41c, use the rig test's forward run with a change of heading to ±90°, ±135° or ±179°. Switch at 1.45 + 0.08 j seconds, rounded to the nearest frame for j from 0 through 7. Observe 1.3 seconds after the command. For each frame take the largest displacement of any heel or toe within 1 mm of the ground on both frames, then sum over the turn. The worst totals rounded to millimetres were 40 to 4 at 30 Hz, 56 to 6 at 60 Hz and 50 to 7 at 120 Hz. The largest angle between the horizontal projections of shin and boot forward directions with the ankle below 120 mm fell from 98° to 17° across those 144 cases. This measures alignment of the rendered parts, not anatomical joint rotation. These diagnostics skip cloth deformation and hose rendering. The regression runs nine of the cuts on the full rig, including both directions and all three frame rates.

## Dorsal harness

The vest shares the jacket's skinned draw. The back panel is cut around the spine with a recessed channel, turned edges and curved webbing. Metal fittings sample the apron reflection probe. The lower vest follows the lumbar and belt anchors while the upper straps move with the clavicles. The contents use one extra bone under the rib cage. A critically damped spring follows the vertical motion of the torso, with relative travel limited to 11 mm by the straps. This is a visual approximation of a restrained load. The gait model already accounts for the kit mass.

The regression measures a fully weighted back-panel vertex in rib coordinates during a four-second run and three seconds of rest. It checks motion in both directions, the strap limit and settling within 1 mm during the final second. Check the side view for gaps where the straps turn over the shoulder and where they attach to the belt.

### Slow analogue walk

Close footprints used to restart the 280 ms launch step on every stride. Track uninterrupted walking time separately. The speed sets the next step interval and the duration of rear toe support. Shift the pelvis over the supporting leg as the other boot clears the ground. When the player accelerates, shorten the swing and blend back into the captured motion. Keep the fastest requested rate until landing so that releasing the stick cannot rewind the stride.

At 0.25 m/s over six steady seconds at 120 Hz, the rig went from 22 to 8 steps compared with b9d9a653. Both soles were within 1 mm of the ground for 40.7% of frames, up from 2.9%. Backward ankle travel fell from 11.7% of longitudinal travel to below 0.1%. At 0.8 m/s the same check counted 11 steps and 35.8% double support. The regression samples both ends of each boot at 60 Hz. These are animation targets tuned on the pilot rig. The timing of these boot contacts remains hand-tuned.

### Upper body at a slow walk

Use the first three harmonics of pelvis yaw, shoulder yaw, upper arm swing and elbow flexion from 07_04 and 08_04. Align each cycle three samples after maximum ankle reach, a contact estimate. Normalize each person's oscillation before averaging so a wide arm swing cannot dominate the timing. Match the resulting amplitude to the regular walk before applying the pilot's speed gain. At 0.94 m/s the slow gain is 1.4 × 0.94 / 1.65, about 80% of the usual excursion. Keep the underlying arm asymmetry, steering response and harness clearance active.

For the independent reference, add 37_01.bvh from the same collection and compare the output of `python3 tools/fit-stride.py DIRECTORY --slow-reference` with `apps/spellrun/test/slow-reference.mjs`. The test samples the articulated rig for six seconds at 120 Hz after two seconds of settling. The comparison removes mean posture and uses the pilot's own stride phase. The RMS angular errors in radians for 90092b11 and the updated rig are respectively 0.0444 and 0.0327 at the pelvis, 0.0402 and 0.0178 at the chest, 0.0421 and 0.0220 at the upper arm and 0.0412 and 0.0370 at the elbow. In the close side view the glove swings farther behind the thigh and returns sooner. The change is subtle from behind.

This comparison covers one additional walker, used to evaluate the fit during development. It does not validate absolute timing, the weight of flight equipment or the whole body.

### Lateral running motion and reach under load

For each running capture remove linear travel between contacts of the same heel. Mirror the right cycles and average the first and third harmonics of pelvis and shoulder position across 16_35, 35_18 and 09_04. Eight coefficients describe both paths. Account for the extra equipment mass once, since the measured path already includes the runner's body. Project the rig's shoulder midpoint onto the lateral axis and divide a bounded bend between the two spine joints. In a cut the steering motion takes priority.

At 3.2 m/s with the default kit, lateral excursions of pelvis, shoulders and helmet fell from 53, 76 and 83 mm in 4de1edae to 26, 29 and 36 mm. From the front at half speed the visor stays nearer the centreline while the shoulders continue to alternate. Reserve knee flexion for an unloaded landing and start rolling onto the rear toe before a long support phase exhausts leg reach. Peak steady vertical pelvis acceleration at 120 Hz dropped from 189 to 15 m/s² with zero kit and from 173 to 13 m/s² with 18 kg. These loads are animation stress tests. The recordings do not establish the response to a known weight.

Run `python3 tools/fit-stride.py DIRECTORY --check-sway PACKED` with the two additional trials 02_03 and 35_21 and the output directory of `bash apps/spellrun/pack.sh PACKED`. The sampler measures four steady strides at 120 Hz, using the pilot's phase to interpolate each detrended reference cycle. RMS errors in mm for pelvis, shoulder midpoint and head on 02_03 changed from 12.70, 15.08 and 16.23 to 5.43, 5.58 and 3.91. On 35_21 they changed from 14.44, 24.20 and 23.28 to 5.23, 6.45 and 6.85. Neither trial contributes to the fit. This checks lateral position only, with the helmet pivot as the head marker.

### Weighted running stance

Use [Silder, Besier and Delp (2015), table 1 and figure 4](https://ortho.stanford.edu/content/dam/sm/ortho/documents/humanperformance/publications/Silder_JOB_2015.pdf) as calibration targets. The 27 runners wore weighted vests at their own training speeds (mean 3.34 m/s). The pilot runs at 3.2 m/s with 9.5 kg on a 76 kg body. The closest measured conditions bracket this load. The vest data cannot establish the effect of a particular flight suit, helmet or boots.

Bring the footprint 74 mm closer at steady speed, keep the knee flexed through landing and roll about the toe earlier. A higher pelvis and a controlled heel descent remove much of the squat in side view. At the default load the left knee angle measured between the rendered leg segments at touchdown fell from 28.0° in fe2416f2 to 16.2°. Peak stance flexion fell from 60.8° to 46.7°. The study's plotted stance peaks remain several degrees lower. The current solve also needs a stronger load response at the top of the swing.

The vest regression applies 0%, 10%, 20% and 30% body weight. At 120 Hz, count actual heel or toe contacts within 0.5 mm of the ground across one steady stride. Contact times are 242, 250, 258 and 267 ms respectively. The ankle rises before the toe leaves the surface, so tracking ankle height alone overcounts flight. The spring uses a continuous contact interval and preserves vertical impulse. Its peak force divided by unloaded body weight is 2.32, 2.48, 2.63 and 2.78. The longer support times cost some peak force accuracy, especially without gear. These checks measure agreement with the calibration data, not an independent validation.

### Running recovery across the step change

The trailing boot used to hit its reach limit and stay behind the pelvis until the swing controller caught up. Track a full cycle per leg across the exchange. After toe-off, blend toward the thigh and shin geometry of that leg with an equipment-dependent reduction in knee flexion around peak recovery. Ease back to the planned footprint before landing. Round the limit on boot pitch as the toe unwinds. The load correction follows the approximate separation of the swing peaks in figure 4 of the vest study above. It is an animation fit, with no claim of statistical significance for swing flexion.

Measure both boots at 120 Hz during steady 3.2 m/s running. The test checks the second difference of forward ankle position from 44% to 82% of each leg's stride. Compared with d3615c02 the left ankle no longer stalls behind the body at the handoff. With 9.5 kg, maximum ankle height fell from 433 to 392 mm and peak swing flexion from 104.9° to 97.7°. Without equipment the new peak is 100.8°, and with 22.8 kg it is 93.4°. The largest gap in the side view appears just as the heel folds behind the thigh. Check the landing as well, since the swing correction must give way to actual heel and toe contact.

### Helmet and shoulder timing in a cut

The previous visor orientation added the filtered turn signal to the steering rotation already in the spine. In a 90° cut that could carry the mask past the new heading and immediately pull it back. The helmet now follows the requested bearing with a critically damped response. Integrate in the moving pelvis frame, using the remaining rotation within each render frame to keep the target steady. Drive part of the shoulder turn from that response and subtract the spine's steering contribution at the neck. The canopy glance, radio gesture and captured stride remain additive.

Run forward at 120 Hz for 180, 198, 216, 234, 252 or 270 ticks before switching to either side. Read the visor's world forward vector through the following 150 ticks. Across those twelve cuts, peak overshoot rounded to 9–11° in 73942916 and 2° after the change. At the end of the turn the mask stays closer to the new line of travel while the shoulder patch rotates into place. The regression also checks both directions at 30 Hz. The time constants are tuned for the player's turn rate. The CMU corner trials show variation in head lead and take longer to turn than the game.

### Sleeve pockets and shoulder folds

Both upper arms now carry a shaped bellows pocket, zipper, pull and a bound shield with a wing motif. Each layer follows the same four points in the garment pattern as the arm bends. The original rigid badge geometry and its two draws are gone. Extra sleeve rings let the fabric gather diagonally between the elbow panel and shoulder as the arm swings. A pattern attribute keeps the topstitching beneath the pocket and carries a second seam around the shoulder cap.

In a close side view the pocket curves away behind the arm and the shield follows the fold beneath it. The first render showed a bright double seam across the embroidery. Check the centre of the shield for that defect when changing the fabric shader. The rig regression tracks the copper binding relative to the adjacent sleeve through a stationary headset reach and the first strides out of it. It also checks that the binding moves in local sleeve coordinates. The separate winding check covers all pocket and shield triangles.

### Finger motion and headset contact

Each glove uses one skinned mesh for the five digits. Four grip values and four velocities drive the twelve finger segments. The smaller fingers lead as the grip closes, the thumb opposes them and the fingers spread again for the headset. Adjacent bones share the leather at each hinge. The palm, knuckle guards and strap ride on the wrist. This is an authored deterministic hand model. The stride captures do not give us glove deformation or grip forces.

The close camera in the 472 comparison exposed the back of the glove touching the headset. The reach now turns the knuckles out and places the palm against the outer cushion. Check the right forearm endpoint and interruption at 60 Hz, then the skinned fingers and palm surface in helmet coordinates at 30 Hz. During the hold at frames 128–160 the nearest sampled palm vertex sat between 1.2 mm inside and 4.7 mm outside the ellipsoid along the lateral axis. This is a contact approximation at the sampled poses. Forearm twist is still represented at the wrist under the cuff.

### Forearm roll and interrupted reaches

The shoulder now steers the elbow hinge into the plane of the reach. Factor the desired hand attitude into a rotation around the forearm and the residual wrist bend. A separate radius joint carries the strap and glove. The sleeve follows that angle at the cuff, with the rotation progressively falling away toward the elbow. This supersedes the wrist-only twist described above.

At 30 Hz, measure the right glove quaternion relative to the shoulder's parent, with no movement through frame 135. In the stationary approach the peak frame change fell from about 23° in a7412406 to 14°. Starting a 3.2 m/s run at frame 136 used to change it by 48° on that frame. A 0.4 second release envelope brings that first change to 4°, with movement starting on the input frame. The hand clears the outer cushion by about 8 mm after the first frame and 38 mm after the second. The regression checks the hinge, cuff seam, axial travel and interruption. These are rig measurements and the release timing is authored. The model still has a fairly deep wrist bend at contact and does not simulate radioulnar joint forces.

### Fixed-length headset reach

Build 474 added 24 mm to the wrist offset during a reach and aimed an extra 9 mm past that point. Use the actual elbow and wrist offsets for the two-link solve throughout. Place the elbow farther forward, turn the fingers toward the back of the helmet and compute wrist orientation from the helmet and the solved forearm. The hand approaches from outside the cup to keep the leather clear of the button. The larger share of the rotation now comes from the shoulder, so the expected peak axial roll in the reach test has changed. Check the wrist angle separately from that roll.

At 30 Hz in the initial idle, the held wrist bend at frame 135 fell from 72° to 33°. The test samples the forearm length and wrist bend through the gesture, and compares the moving palm, skinned fingers, cuff and sleeve with the visor and oxygen hose through a sprint interruption. The 8 mm margin is between sampled vertices. It is not a continuous surface collision guarantee. The winding check now begins with 200 stationary frames before jogging, so the first headset reach actually occurs. The sleeve takes more of the outer arc at deep flexion and the binding follows the rear elbow patch in pattern coordinates.

### Braking and push-off within a running step

The previous fit matched lateral sway but left the shoulder midpoint travelling backward relative to the moving root when the recordings showed forward travel. Fit the second and fourth harmonics of detrended forward travel from the same three running trials. The extra eight coefficients occupy 117 bytes in the generated module. The pelvis follows the fitted path with an equipment offset. Adjust both sections of the spine together to recover the relative shoulder displacement. The two segments keep their independent flexion.

The hip marker bottoms out earlier than the loaded spring. Blend its fitted vertical motion relative to mean spring sag with the predicted hip orbit. A 16 mm offset in the capture term sets the pose height for the boot and knee constraints. Roll the planted heel slightly earlier to leave room for the rising hip. Limit changes in the vertical tracking velocity during braking, with leg reach taking priority. Hand control back to the walking path as the running blend decays. Applying the same limiter throughout a walking reversal had let the pilot sink below 810 mm.

The existing `--check-sway` command now samples all three axes. Subtract root travel and centre vertical and forward displacements independently. Values below are phase-aligned RMS errors in mm over four steady strides at 3.2 m/s with the standard kit. Each pair compares c52a7828 and the new fit.

| Held-out trial | Pelvis vertical | Shoulders vertical | Helmet vertical | Pelvis forward | Shoulders forward | Helmet forward |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 02_03 | 24.04 → 16.04 | 25.59 → 18.88 | 24.85 → 18.06 | 8.57 → 5.16 | 12.39 → 4.46 | 9.98 → 6.55 |
| 35_21 | 20.51 → 13.37 | 22.88 → 16.89 | 21.95 → 15.83 | 11.63 → 10.09 | 14.96 → 6.43 | 13.95 → 6.52 |

The trials differ in cadence, speed and equipment from this pilot. Vertical travel is still smaller than in either recording. These comparisons test movement about the mean, leaving absolute height and forward lean to separate checks. For the change-of-direction sweep, use the braking test at 120 Hz with every input tick from 180 through 255, including both lateral directions, stop and reverse. The largest absolute vertical acceleration in those 304 trajectories was 31.8 m/s² at a stop. The ordinary suite includes the worst input times found during tuning.

### Flight boot flex

The previous boot pitched as a rigid oval about its tip. A forefoot hinge now sits 135 mm forward of the ankle. Use the same two segments for vertical clearance, horizontal ankle displacement, the shadow and the boot surface. The ankle rolls farther during push-off to compensate for the shorter lever. While braking, taper the extra heel lift back to walking as the running blend falls. Unload the toe once the boot lifts clear of the ground. This response is an authored approximation for a stiff boot, with no measured material stiffness.

The boot uses cross sections through the heel, arch, ball and toe. The rubber tread follows the hinge while the leather bends over a wider region. At 0.8, 1.65 and 3.2 m/s compare the lowest rendered vertex to the heel and articulated toe markers. At 120 Hz, peak planted flexion was approximately 13°, 17° and 18° respectively. The automated geometry check also requires the boot to straighten above 46 mm of sole clearance. The contact and sliding tests now sample the toe in the forefoot frame. Test both legs at 30, 60 and 120 Hz. The 304-case transition sweep described above peaked at 28 m/s² after adjusting the heel lift.

### One seat panel from belt to leg straps

The old waist shell and two rounded thigh caps crossed each other during a stride. The new panel has two leg openings and a waistband. Both sides share vertices along the centre seam. Each side takes its lower orientation from the thigh relative to the pelvis. The lining closes under the webbing and the inside seam gathers during a tight turn. The stitched yoke stays in pattern coordinates. This is a kinematic approximation with bounded slip under each strap.

The regression checks open edges, movement under the belt and triangle winding at 60 Hz while running forward, reversing, stopping and cutting sideways. A separate 2,160-frame sweep at 60 Hz found no inverted triangles in the seat. Change the input angle by 2.4 radians every 45 ticks, stop for the first 45 ticks of every 360 and enable sprint for the first 270 ticks of each group. These tests check local triangle orientation. They do not exclude every possible intersection with straps or pockets.

### Vest inertia and loose webbing

Track the centre of the back panel through the pelvis, lumbar and rib transforms at 120 Hz. Changes in world velocity excite a damped spring. Resolve the lag in the rib frame for bounded lateral travel, depth and yaw. The existing vertical suspension still carries the panel. Each strap end has its own damped hinge below the keeper. Both hems and the edge stitching move with the skinned fabric in the existing jacket draw. The spring rates and limits are artistic estimates. The source captures do not measure forces on a loaded flight vest.

Run forward at 3.2 m/s, redirect the input 90 degrees and stop. In the 60 fps probe the panel marker moved 12 mm sideways relative to the rib cage on the first redirected frame. The left strap reached 19 mm relative to the lumbar frame four frames later. The test checks both tips, bounds travel and requires the fabric to settle. A separate two-second replay compares the three gear transforms every 1/30 second at 30, 60 and 120 fps. Its input changes land on common ticks. This tests repeatability for matched inputs, including the stop.

### Banking through a continuous curve

Steering error disappears once the pilot faces along a bend. The loaded torso still needs lateral acceleration. Use the signed cross product of successive horizontal velocities divided by the larger speed to excite a damped bank. Straight acceleration and braking give zero input. Apply the bounded angle to the pelvis, lumbar region and ribs, offset the next landing outwards and correct the visor bearing in world space. The heading of the departing ankle stays with its tread through toe-off. Defer extra walking lane width until the sole clears the ground while preserving the minimum separation.

Run the mirrored bend test at one radian per second for 1.8 seconds, then go straight. At 3.2 m/s the old shoulders averaged within 1 mm of the path. At 60 fps the new pelvis averaged 64–65 mm inside and the shoulder midpoint 142–143 mm inside. The mean lateral shoulder offset relative to the pelvis fell below 4 mm in the final 200 ms at 30 and 120 fps. Sum horizontal heel and toe movement whenever both samples lie within 1 mm of the ground. At 60 fps the 1.65 m/s walk went from 33–37 mm in the prior build to 7 mm across the turn and exit. At 120 fps the new walk still accumulated up to 14 mm. The running trace measured below 1 mm at all three rates. These are regression measurements of a controlled movement. The distribution of bank between joints is estimated and the game still supplies the root trajectory.

### Trouser blousing at the boot

The mesh builder formerly cut a wavy cuff and then replaced its height with the ring mean on each update. Preserve those heights below the knee fillet. Shape the lower panel around a bound hem, with diagonal pinches and a wider fold over the top of the boot. Track a point 254 mm below the knee at each simulation tick. A damped response to changes in velocity moves the loose mass in the shin frame and compresses the fold below it. A smooth envelope pins both ends. This is an estimated cloth response with no fabric collision solver.

Inspect a side view from ankle height through walk, acceleration, run and stop. At 3.2 m/s the front of the loose right panel moved about 8–9 mm relative to its cut position. The hem stayed within a micrometre of its anchor. The regression samples both trouser legs in shin coordinates at matched times with one common initial 120 Hz tick. Different initial idle durations also change the breathing and posture phase, so they do not represent identical inputs.

The first cut doubled back at the elastic. The corrected radius increases through the hem. Over 1,440 frames at 60 Hz with the normal steering filter, both trouser meshes passed the face orientation check. Turn the input 2.4 radians every 45 frames, stop for the first 45 frames of each 360 and sprint until frame 270 of each group. Forcing those direction changes directly onto the root without steering still produced 177 distinct flagged vertices elsewhere in the trousers (182 in the preceding revision). None were in the new cuff rings. The check compares the triangle normal with the first vertex normal and does not detect all self intersections.

### Recovering from a cut across the planted boot

In the raw direction-change replay above, the departing ankle moved away from the hip as the heel rolled up. At frame 503 the reach limit projected the pelvis down. Feeding the projection back into the vertical integrator caused it to carry roughly 5 m/s of downward velocity into the next tick even as the ankle rose. The hip joint dropped to 309 mm and one knee flexed to 150 degrees.

Compare horizontal reach with its projection along the boot. During a run, unload a misaligned toe as the leg extends and retain the displaced footprint when the leg changes from support to swing. The vertical integrator now keeps the velocity before the reach projection. On the same 1,440 frames the minimum pelvis height was 773 mm, the largest sampled vertical speed was 1.41 m/s and peak knee flexion was 107 degrees. The previous 177 flagged trouser vertices fell to zero. The regression replays the first 565 frames including the failure and checks both link lengths. This raw input is deliberately outside the usual steering envelope. The game still controls horizontal root motion.

### First and last footfalls

When the pilot leaves a standing pose, project the pelvis across the stance. Keep the loaded boot down if the lateral offset exceeds 19 mm. Ramp up the release of the idle hip shift over 140 ms and move the free foot from its actual toe contact to the predicted heel strike. Blend back to the turning step when pivoting. A full cyclic recovery on this short first step used to pull the boot backwards and then propel it past the planted leg.

At 60 fps, walk and run straight after two or eight seconds of the opening scan. During the first 16 frames, peak forward ankle speed fell from 6.10 to 3.96 m/s when walking and from 9.26 to 5.51 m/s when running. The original backward excursion was 37 and 47 mm respectively. Neither revised trace went behind its starting position. Peak lateral pelvis speed on the walking start fell from 0.69–0.73 m/s to 0.32–0.33 m/s. These are comparisons with the previous controller, not measured flight-suit performance.

On release the filtered velocity decays over several frames. Check both boot positions against a short projection before committing to another step. Walk forward for two seconds at 60 fps, release, wait 80 frames and restart. Originally the pilot lifted one ankle by 22 mm around frame 45 after release despite both feet already being in position. The test checks world-space boot contact from frame 20 to the restart and forward travel after pressing the control again.

### Continuous ankle travel through toe-off

The pivot around the departing toe used to blend into a reconstruction from thigh and knee angles. In a 1.65 m/s walk the ankle nearly stopped after toe-off and then advanced at 7.29 m/s. Fit 11 samples of forward displacement over the second half of each of the four 16_15 cycles, normalised by ankle travel. Interpolate these samples with a cubic between the actual footprints, retaining the toe pivot and the heel rocker. At intermediate speeds also preserve the outgoing boot pose through the change of support. At 2.1 m/s the first 120 Hz tick of six swings moved the ankle 2.6 mm instead of 23.2 mm.

At 120 Hz compare both boots from tick 187 to 439. At 1.65 m/s peak forward speed changed from 7.29 to 5.90 m/s, peak forward acceleration magnitude from 323 to 125 m/s² and accumulated backward travel from 21 mm to below 1 mm. Swing reach RMS error relative to the fitted hip-relative motion changed from 49 to 32 mm. Check planted contact separately. A first version of the smoother path scraped the heel near touchdown.

Generate the independent ankle comparison with the same --slow-reference command as the arm check. The reference comes from four cycles of 37_01. For one left swing at 1.65 m/s the RMS difference at 11 evenly spaced phases dropped from 2.57% of ankle travel in build 483 to 0.82%. The regression samples both sides. This comparison removes stride length and duration and tests the shape of the progress curve. It does not validate equipment loads, absolute cadence or the entire gait.

### Arm swing in the stride frame

The fitted forearm angle measures lateral movement relative to the line of travel. Applying it directly at the shoulder added part of the chest rotation twice. Project the lateral axis into the chest frame and compensate for most of the drift. Tuck the running elbows slightly. The hands pass outside the waist pouches on the backswing and sweep inward when clear. The hose hangs closer to the midline during a run. The right hand keeps more clearance on the forward stroke. These clearances are tuned to the rig.

Run `python3 tools/fit-stride.py DIRECTORY --check-sway PACKED` for the comparison. Score the elbow and wrist positions relative to each shoulder in the direction of travel. Scale the capture links to the pilot's lengths and retain the original left and right timing and mean offsets. The held-out trials are a check on the final geometry. Their recordings do not include the flight gear.

| Trial | Joint | Left RMS, mm (484 → 485) | Right RMS, mm (484 → 485) |
| --- | --- | --- | --- |
| 02_03 | Wrist | 93.5 → 80.0 | 133.7 → 129.6 |
| 02_03 | Elbow | 46.2 → 50.7 | 65.3 → 66.7 |
| 35_21 | Wrist | 88.9 → 68.4 | 81.9 → 72.0 |
| 35_21 | Elbow | 37.3 → 25.5 | 56.9 → 43.6 |

The largest residual is still the right wrist in 02_03. The tests also measure peak wrist acceleration and check the right glove and skinned fingers against the hose centreline during steady running. This is a sampled clearance check and does not cover every pose or equipment collision.

### Shoulder attachment under load

The sleeve crown used to follow the humerus all the way to the top. Its
centre could swing outside the harness, exposing a round cap and a notch
beside the vest. Transform a point under the strap into sleeve space and
blend the upper 116 mm of the cut pattern toward that point. Limit the
correction in height and depth so a raised elbow can still pull the seam
away. Fill out the jacket under the arm and curve the seam over the deltoid.
This uses the existing sleeve deformation pass and needs no extra solver.

At 3.2 m/s, sampling both sides at 60 Hz over the steady run, the top
vertex in chest coordinates changed as follows (mm, rounded).

| Coordinate | Build 485 | Attached sleeve |
| --- | --- | --- |
| Distance from midline | 194–216 | 160–161 |
| Height | 433–455 | 452–467 |
| Fore/aft | −2–26 | −3–4 |

The rig test samples the actual mesh and elbow positions at 120 Hz. It
allows more freedom during a headset reach, where the existing garment
test checks triangle winding. This constraint models the seam only.
It does not resolve all contact between fabric, webbing and equipment.

### Glove inertia

Sample the centre of a straight glove 74 mm past the wrist at every
simulation tick. Project its negative acceleration into the two axes
across the forearm and damp the angular response. Sample before the
pocket clearance correction to avoid a feedback loop. Taper the drive
out for the headset reach. The stiffness and travel limits are animation
parameters tuned for this glove.

Run `python3 tools/fit-stride.py DIRECTORY --check-sway PACKED`.
The wrist columns give angular standard deviations in degrees, first
normal to the elbow plane and then in that plane. The capture proxy
runs from Hand to HandIndex1 since FingerBase coincides with Hand.
The pilot uses the glove's long axis. Subtract each hand's own mean
to remove the marker offset. Compare steady running at 3.2 m/s.

| Hand | 02_03 | 35_21 | Build 486 | With inertia |
| --- | --- | --- | --- | --- |
| Left | 1.72, 1.20 | 2.23, 3.07 | 0.00, 0.58 | 1.90, 2.23 |
| Right | 2.16, 2.95 | 2.70, 1.23 | 0.00, 0.61 | 1.60, 2.24 |

These trials informed tuning. The right hand still varies less across
the elbow plane than either recording. This checks amplitude only.
It cannot establish matching phase, grip strength or anatomical stiffness.
The rig test compares the two axes at matching times at 30 and 120 Hz.

### Horizontal momentum through a cut

The earlier steering law could enter and leave a 6.4 rad/s turn in
one simulation tick. An offset point such as the helmet then acquired
or lost lateral speed immediately. The apron now carries yaw speed,
limits the horizontal change in velocity and plans the braking distance
in discrete steps. Steering advances at up to 1/120 s per step. The
caller gets mean velocity for displacement and the next step inherits
the endpoint velocity. A separate damped response drives hip shift and
spine roll. The foot planner and shoulder yaw still anticipate the turn.

The following are peak horizontal accelerations in m/s² from the world
positions of the rendered rig, sampled at 120 Hz with the standard load.
Start at rest, hold forward and run for 198 ticks, then hold the new
direction for 132 ticks. Use the magnitude of the second difference
divided by the squared time step, starting on the first redirected tick.

| Input | Pelvis, 488 → revised | Helmet, 488 → revised |
| --- | --- | --- |
| 90° | 40.5 → 24.7 | 112.0 → 41.2 |
| −135° | 63.9 → 29.5 | 122.4 → 33.4 |
| 180° | 80.9 → 25.6 | 124.9 → 26.5 |

This measures sudden motion at one entry phase. These are animation
limits, not measured human tolerances. At a sustained 3.2 m/s a reversal
takes about 0.55 s to turn around. Input paths now match at 30, 60 and
120 Hz for constant commands on an open apron. Contact timing and the
individual bone poses can differ between render rates.

### Clearing the pivot before landing

A boot still in flight could force the descending heel out of its lane.
After the body turned, that extra width placed the ankle ahead of the
hips. During late swing the planner now projects the lane up to 85 ms
ahead and moves the airborne trailing boot by at most 3.6 m/s toward
clearance. The existing stance constraint handles the remainder. The
pilot also folds at the hips as the knees load for a tight pivot.

The regression replays a 60 Hz run forward, back, right and left with
changes at frames 94, 164 and 236. From frames 242–252, project each
grounded ankle, pelvis and helmet on the instantaneous heading. Peak
distance behind the ankle fell from 214 to 137 mm at the pelvis and
191 to 83 mm at the helmet. Require ground support as part of the test
so an airborne pose cannot pass merely by avoiding contact.

A separate sweep starts from rest, runs at full input for 90, 92, …,
128 frames and then reverses with X input ±0.001 to select the turn
direction. Across those 40 starts the largest helmet setback during
frames 8–30 of the turn fell from about 23 to 13 cm. This is a pose
diagnostic. It does not measure ground reaction force or balance.

Subtracting successive frame timestamps at 60 Hz could give a duration
slightly greater than two 120 Hz ticks. Round off a billionth of a tick
when counting substeps in steering, the skeleton and the hose. Preserve
the complete elapsed time. A replay compares the left boot in world
space against fixed 1/60 s steps through the reversal.

### Recovering from bank after a pivot

The earlier spring stored the entire sideways impulse even when the
rendered lean had reached its limit. It took several strides to unwind.
Accumulate the lateral velocity impulse at each physics tick, retaining
at most one 120 Hz tick of steering acceleration (14/120 m/s). Release
it with a 21 ms time constant, bound the requested bank before the
spring, and project that request across the facing direction. Reduce
the drive during the braced part of the turn. Spreading the impulse
over a fixed response time lets the same abrupt velocity change drive
the vest consistently at 30, 60 and 120 frames per second.

Run forward for 1.5 seconds, turn, then measure mean absolute lateral
distance of the helmet from the player path for the first quarter second
after the heading error drops below 0.001 radians. Values in millimetres
at 60 Hz, starting with the default gear.

| Redirect | Build 490 | Revised |
| --- | --- | --- |
| +90° | 193 | 110 |
| −90° | 188 | 105 |
| +135° | 194 | 107 |
| −135° | 182 | 94 |
| 180° | 167 | 79 |

The 180° result was 72 mm at 30 Hz and 84 mm at 120 Hz. The path
remains consistent, but sampling steering velocity at different rates
still changes the pose. The exit check complements the sustained-curve test, which requires the
hips and shoulders to bank and the footprints to fall outside the path.
This measures recovery relative to the game path. It does not establish
the optimum bank for a real runner.

### Keeping steering and pose on the same tick

Previously the apron averaged each frame's steering velocities and
asked the skeleton to interpolate between endpoints. A direction
change could then land on a different physics tick at a lower display
rate. This changed the next footprint even when the player paths agreed.

The apron now advances view rotation, steering, position limits, kart
collision and the rig together. Each tick uses the track tangent at its
own location. The hands, vest and hose retain their evolving state.
Only the last tick in a display frame writes the clothing panels and
tessellates the hose.

In a flat replay, hold run and move forward for 1.5 s, reverse for 1 s,
move right for 1 s, then release movement for 0.5 s. Compare world
positions at 30 evenly spaced samples per second to the 120 Hz replay.
Peak differences for the original and revised rigs in millimetres follow.

| Marker | 491 at 30 Hz | 491 at 60 Hz | Revised at both rates |
| --- | --- | --- | --- |
| Left boot | 180.8 | 206.9 | <0.001 |
| Right boot | 171.9 | 174.5 | <0.001 |
| Helmet | 35.9 | 24.5 | <0.001 |
| Right glove | 94.4 | 75.8 | <0.001 |

The regression also turns the view during the last half second of
rightward travel and checks the hose and sleeve. The comparison uses
commands on shared frame boundaries at 30, 60 and 120 Hz. Uneven frame
durations and differently timed input events can still change a pose.

### Off-grid display frames

Build 492 divided a display frame into equal steps no longer than 1/120 s.
That changes the physics interval at 90 Hz and on a fluctuating display.
The apron now integrates to the next 120 Hz boundary and retains the
fraction of that tick ahead of the display. Between boundaries the pilot
interpolates positions and local rotations, solves the knees again for
the displayed hip and ankle locations, and rebuilds the flexible boot
and hose. The next tick restores the solved transforms first. Several
short display frames can use one pair of poses without advancing time.

The regression replays four seconds of movement, including a reversal,
a lateral cut and a camera turn. Every 100 ms window contains frames of
11, 5, 19, 12, 23 and 30 ms, except every fifth window starting with
the fourth, which uses 80, 4 and 16 ms. Check every displayed tread and
both 425 mm leg segments. Compare boot positions to fixed 120 Hz at the
40 common boundaries. The worst right boot difference in build 492 was
274 mm on this schedule and 36 mm at 90 Hz. Both were below 0.001 mm
with the fixed clock. These are differences between replays of the
same commands, not errors relative to motion capture.

Inputs apply at the next available simulation tick. An event arriving
between ticks can wait up to 8.33 ms. The display cannot show poses
missed during a stall. The game still caps a single frame at 100 ms.

### Checking elapsed time on the apron

The left cuff has a sweep hand driven by simulation time. On the first
stop and every fourth stop thereafter, a two-link reach lifts the wrist
into the visor's line of sight. The same solver handles the radio
reach with a different elbow direction. A damped scalar carries both
position and velocity through interruptions. It drives the reach,
forearm roll and gaze with staggered onset. The hand starts to come
down as soon as the pilot moves. The initial idle also has a check
around ten seconds in.

At 60 Hz, running at 3.2 m/s for a second, stopping and resuming at
frame 226 gave a peak wrist speed relative to the root of 3.83 m/s
during pickup and the first 16 frames of release, down from 5.66 m/s
with the faster decay. During the hold the visor forward vector and
direction to the dial had a dot product of 0.98. The dial normal and
direction back to the helmet gave 0.86. The rig test also verifies
both segment lengths and the return to running forearm roll.

This gesture is authored. It uses the existing fitted stride and live
skeleton. The measurements check continuity and orientation in a
specific replay, and do not establish human joint forces or collision
clearance in all possible poses.

### Forward arm placement through the spine

A shoulder-relative score cannot detect the whole arm moving too far
forward with the chest. At 3.2 m/s the old rig carried the shoulder
midpoint about 84 mm ahead of the pelvis. The spine solver used the
cyclic deviations from the fitted run and added a separate constant
lean. It now blends the length-weighted mean of the two moving spine
segments toward the fitted mean, retaining an allowance for equipment.
The blend yields to positive acceleration and pivot bracing. For the
standard 9.5 kg load the shoulder midpoint now leads by about 30 mm.

The existing `--check-sway` command also reports `FromHipForward`
errors. Scale the capture's hip-to-shoulder-centre link to 441 mm and
each half shoulder line to 215 mm, then add the same upper and lower
arm links used for the shoulder-relative checks. Compare signed forward
positions about the pelvis at matched phase, including the mean offset.

| Capture | Joint | Left RMS in mm, before → after | Right RMS in mm, before → after |
| --- | --- | --- | --- |
| 02_03 | Shoulder | 82.5 → 35.4 | 131.2 → 80.8 |
| 02_03 | Elbow | 98.2 → 58.8 | 120.3 → 73.0 |
| 02_03 | Wrist | 133.6 → 92.8 | 184.8 → 139.0 |
| 35_21 | Shoulder | 57.2 → 15.1 | 66.4 → 16.3 |
| 35_21 | Elbow | 67.0 → 16.4 | 83.6 → 39.0 |
| 35_21 | Wrist | 71.1 → 26.8 | 83.3 → 47.0 |

These are one-axis errors over two held-out runs. The gear adjustment
is a design choice. The captures do not establish how the same runners
would respond to an actual flight suit and harness.

### Swing timing and glove contact

Measured on the rendered arm over three running cycles, the upper arm
and elbow trailed the fitted cycle while lateral forearm motion led it.
At cruise, sample the swing channels 14 ms earlier in the movement
by looking 14 ms farther ahead in the fit. Reduce the lateral lead by
13 ms. Both adjustments fade with the running arm weight. Only the
required harmonic channels are evaluated for each phase. The elbows
also travel slightly closer to the sides. The right hand retains room
for the breathing hose on the forward stroke.

The rendered hose uses the displayed right finger joints in the chest
frame. Project each centre onto the lower loop's polyline and combine
the soft contacts with a sixth norm. A bounded displacement of the
lower Bezier control point leaves both fittings anchored. This is an
elastic shape correction, with no feedback into the arm or persistent
hose velocity. The rig test samples the full glove surface against the
ring centres for three strides at 120 Hz. Minimum distance was 25.5 mm
with a maximum tube radius of 19 mm. This checks one steady run.

| Capture | Left wrist 3D RMS in mm, before → after | Right wrist 3D RMS in mm, before → after |
| --- | --- | --- |
| 02_03 | 85.3 → 79.0 | 129.1 → 124.8 |
| 35_21 | 79.1 → 69.5 | 78.4 → 72.1 |

The table uses the shoulder-relative wrist score from `--check-sway`.
Right wrist lateral error alone on 02_03 increased from 30.2 to
30.8 mm. Forward error relative to the pelvis on that trial remains
136.8 mm. A single fitted gait still misses individual variation.

### Receiving the heel at running speed

A flat landing stopped the ankle's descent while the thigh was still
moving back. In one 120 Hz replay the knee moved 24.2 mm back and
14.4 mm forward on adjacent ticks relative to the root. The revised
step moved it 0.2 mm forward then 4.3 mm forward on those ticks.

The boot brakes its forward swing and approaches the runway with the
toe raised. Height above the rolling sole tends to zero with zero slope.
The next step inherits the actual heel rotation and continues around
the planted tread. A small rise of the hips shares the change in reach
with the forward footprint. The load blend and roll amplitudes are
tuned choices for this rig. The underlying stance spring is unchanged.

At 3.2 m/s, take the peak magnitude of the second difference of either
rendered knee position divided by the squared tick length. Include the
last 10% and first 7.5% of the full stride around each heel strike.

| Added mass in kg | Previous peak in m/s² | Revised peak in m/s² |
| --- | --- | --- |
| 0 | 865.1 | 126.7 |
| 7.6 | 654.9 | 111.2 |
| 9.5 | 611.0 | 108.9 |
| 15.2 | 492.8 | 106.1 |
| 22.8 | 358.1 | 114.8 |

These are discrete joint kinematics on a straight replay. They do
not measure impact force or establish real flight-suit biomechanics.
At 9.5 kg, left ankle forward RMS error against the fitted gait rose
from 40.0 to 43.5 mm across two cycles. A longer footprint alone
gave 55.0 mm. The zero-load peak in the later push-off and early
recovery window also rose slightly, from 197.6 to 204.5 m/s².

### Leaving the toe and recovering the boot

A settled run now lifts the heel in one continuous roll. Its timing
scales with the support interval from the spring model. The sole
straightens over a wider pitch range. Once the toe lifts, the final
two stance samples supply position and velocity in the travel frame.
A cubic Hermite segment carries the boot to the loaded gait at 13%
of a stride past release. The endpoint and derivative are computed
once per leg from the fitted thigh and knee channels. Steering,
braking and partial running still blend with the live foot planner.

For each foot, sample phases 0.25 through 0.56 at 120 Hz and 3.2 m/s.
The columns give peak magnitudes of the second difference of the
rendered joints divided by the squared tick interval, in m/s².

| Added mass in kg | Ankle before → after | Knee before → after |
| --- | --- | --- |
| 0 | 175.5 → 126.1 | 204.5 → 102.8 |
| 7.6 | 222.3 → 137.5 | 177.7 → 115.6 |
| 9.5 | 250.2 → 127.9 | 193.2 → 110.1 |
| 15.2 | 328.6 → 130.3 | 224.1 → 182.1 |
| 22.8 | 326.1 → 120.5 | 225.4 → 178.6 |

The standard-load left ankle forward RMS error over two cycles
changed from 43.5 to 43.9 mm. These are animation measurements.
The acceleration bounds catch abrupt changes in the rig and do not
represent safe loads or measured joint forces.

On a stop, the walking toe push now depends on sole clearance at
the beginning of the step. A boot already in flight cannot push off
the old footprint again. With forward input released at tick 245
the peak right ankle acceleration during braking dropped from 568
to 273 m/s². Hard cuts at other phases still have larger spikes.

### Braking sideways foot travel during a cut

When a loaded boot blocked the other leg, the stepping boot made room
for it. As soon as the support lifted, the solver could give back the
whole correction just before the heel landed. Keep the corrected point
in world space for the last fifth of a turning step once the other
sole has cleared the surface by at least 2 mm. Ease the allowed
return speed down over the final 34 ms. Always apply the minimum lane
separation afterwards. A second source of abrupt ankle motion was the
hard limit on heel rotation during a pivot. Round that limit with a
quadratic transition as the pilot braces.

Replay a forward sprint at 120 Hz. Change input at tick 240 plus each
offset from 0 through 75 in steps of 5. Track both ankle centres in
world coordinates for 127 ticks after the change. The columns give
the largest second difference divided by squared tick time in m/s²
and the largest lateral distance of a planted boot from the root in
millimetres across those 16 entries per angle. A planted boot has a
heel or toe under 1 mm above the apron.

| Input turn | Peak ankle before → after | Planted reach before → after |
| --- | --- | --- |
| 45° | 726 → 516 | 215 → 265 |
| 90° | 878 → 617 | 282 → 297 |
| −90° | 742 → 635 | 287 → 298 |
| 135° | 834 → 595 | 309 → 305 |
| 180° | 719 → 604 | 253 → 271 |

The regression test replays the five entries with the largest prior
ankle spikes. The larger survey also found a tradeoff in the reversal.
Its peak knee acceleration rose from 634 to 653 m/s². A wider final
stance can leave more motion for the following leg to absorb. These
are discrete animation measurements and do not estimate joint forces.

### Heel momentum during a reversal

The support ankle used to reach maximum braking assistance in a few
ticks. In a second failure mode the first swing sample discarded the
rising heel's angular velocity. Ease the assistance into saturation,
retain the last heel rate for one transfer only and continue the boot
around its toe through the opening 26% of swing. Blend clearance
separately so the tread stays above the apron as pitch changes.

Repeat the 80-entry survey above against 7c4ddde3. Sample both shin
origins as knee centres using the same world-space second difference.

| Turn | Peak knee before → after (m/s²) | Peak ankle before → after (m/s²) |
| --- | --- | --- |
| 45° | 585 → 380 | 516 → 508 |
| 90° | 634 → 400 | 617 → 615 |
| −90° | 601 → 397 | 635 → 583 |
| 135° | 634 → 491 | 595 → 595 |
| 180° | 653 → 409 | 604 → 592 |

At quarter speed the movement is most easily compared just as the
trailing boot leaves the apron. The overall stride and silhouette stay
similar. The 135° cut still has the largest knee spike. The two new
reversal cases enter at ticks 295 and 310 and cap both knees at 450.
These bounds catch animation regressions, not anatomical validity.

### Shoulder rotation during a running turn

Measure the chest line between shoulder centres and the pelvis line
between hip centres in CMU 16_41 and 16_43. Mirror the signs so positive
twist points into the turn. Fit sin(2θ) and sin(4θ) by least squares to
their difference as a function of hip bearing θ. Give each trial equal
weight. Only the two coefficients (0.034810 and −0.045457 radians)
ship with the stride. The spring looks ahead by one time constant.
For angles other than 90° the game rescales progress to the requested
turn. That extrapolation has no independent capture check yet.

Keep trials 16_42 and 16_44 out of the fit. To reproduce the fixture,
run `python3 tools/fit-stride.py DIRECTORY --turn-reference` with those
two MotionBuilder files and compare with `apps/spellrun/test/turn-reference.mjs`.
Average the simulated line angles across four starting phases of the
stride. Compare the two lines' relative yaw against the corresponding
recording in 15° bins centred from 15° to 75° of hip rotation.

| Recording | RMS error at 13ed32db | With turn curve |
| --- | ---: | ---: |
| 16_42 left | 9.25° | 7.43° |
| 16_44 right | 6.01° | 5.14° |

The overhead view shows a small change as the shoulders come through
near the exit. The fit still underestimates the late twist of the left
turn. Both comparison trials come from the same performer as the fit.

### Let the recovering boot follow the shin

The support ankle stopped rotating at 1.12 radians and the airborne
boot inherited that limit. In the side view it held the same pitch
while the heel folded up. Recover the ankle angle from the fitted
foot, thigh and knee and apply it to the actual solved shin. Begin
above 218 mm, beyond the radius of the tread about the ankle. Round
the approach to vertical so the toe box stays above its tread.
The foot planner still owns contact and the predicted landing.

Rebuild the test fixture with `python3 tools/fit-stride.py DIRECTORY --boot-reference`
using 35_21 and 02_03. Subtract each foot's lowest pitch in the first
fifth of the stride to remove the source ankle-to-toe
slope. Sample every 5% from 40% through 75% of the stride. The pilot
uses 9.5 kg of kit and runs at 3.2 m/s. Both trials are outside the
runtime fit, though 35_18 contributes a run from the same subject.

| Trial | RMS pitch error at a6f3d7c1 | With free ankle |
| --- | ---: | ---: |
| 35_21 left | 24.8° | 11.8° |
| 02_03 left | 20.1° | 8.0° |
| 02_03 right | 17.5° | 6.2° |

The side view shows the sole approaching vertical at peak heel height,
then turning forward as the foot comes through. Peak pitch changed from
64.2° to 87.9°. Some reference pitches exceed 90°. The boot deliberately
falls short there. At 22.8 kg, peak angular speed in the straight run
at half-tick display times increased from 11.4 to 12.7 rad/s. With
0, 9.5 and 22.8 kg the boot mesh stayed above the apron to within 1 µm.

### Clear the waist pouches on the return swing

The fingers curl toward the belt as the running hand closes. Straighten
the wrist with that grip and begin steering the forearm around the
pouch before the knuckles pass the front of the vest. Leave more room
on the hose side. The frontal view shows the right fist clearing the
flap as the elbow comes back.

For the standard load at 3.2 m/s, sample ticks 304 through 379.
Reconstruct each pouch box from its skinned corners. Transform every
palm and finger vertex into that moving frame and take the largest
signed distance to the six box planes. The smallest such value over
both gloves went from −34.4 mm at 97f1e177 to +5.3 mm. This is a vertex
test in the pouch's bind coordinates. It does not test every triangle
edge or the individual flap fittings. A second replay sampled every
other tick at 120 Hz while walking, accelerating, cutting, reversing
and stopping. Pouch intersections fell from 34 of 435 samples to zero.

Over three running strides, peak wrist acceleration fell from 54.3
to 39.4 m/s². The closest sampled glove vertex to a hose ring centre
was 30.7 mm. The wider return trades some agreement with the unloaded
recordings for clearance. The shoulder-relative right wrist RMS error
in `--check-sway` rose from 124.9 to 126.5 mm in 02_03 and from 72.1
to 79.3 mm in 35_21. The left wrist improved from 79.1 to 78.2 mm
and from 69.5 to 67.7 mm respectively.

### Synchronize the body rise with heel lift

At 3.2 m/s the dominant vertical oscillation of the pelvis reached its
minimum 16.9% of a full stride after heel contact. The three training
runs were at 14.0–15.2%. Fit a small correction to the twice-per-stride
mode, keeping 2 mm of height at the mean and advancing the heel rocker
by 1.1–2.1% of a step. The correction fades as the heavier kit consumes
leg reach. The 9.5 kg pilot now reaches the minimum at 15.7%. The
shoulder and helmet minima follow at 16.0%. These are phase estimates
of the dominant mode. The full trajectory also contains higher modes.

Run `python3 tools/fit-stride.py DIRECTORY --check-sway PACKED` on the
packed game before and after the change. The table gives full vertical
RMS errors in mm after detrending, with c8c31476 as baseline.

| Recording | Hips | Shoulders | Head |
| --- | ---: | ---: | ---: |
| 02_03 | 16.31 → 12.28 | 19.28 → 15.55 | 18.41 → 14.50 |
| 35_21 | 14.31 → 11.66 | 17.43 → 15.00 | 16.48 → 13.94 |

To reproduce the regression coefficients, project the same detrended
recording heights onto cosine and sine at two cycles per left stride,
multiply each sum by 2/N and convert to mm. At 9.5 kg in the running
side view the pelvis travels 82 mm vertically instead of 73 mm. The
tradeoff is a higher peak vertical acceleration (16.8 to 18.6 m/s²)
and higher peak knee acceleration in early recovery (110 to 123 m/s²).
The landing window improved from 109 to 94 m/s². These are changes in
the animated positions. The force curve of the spring is unchanged.

### Walk through the heel and toe

In the side view at 1.65 m/s, the front boot used to flatten before
the heel arrived. Start lifting the supporting heel late in stance.
Carry that toe pivot through the step change while the incoming boot
rolls down around its heel. Reduce the drop of the pelvis by up to
24 mm during double support and taper the change at other speeds.

Sample the left leg at 120 Hz on ticks 187 through 439, moving along
+Z at 1.65 m/s with the default kit. Compare with e65b27c1. The angle
and reach columns use the fitted walking cycle as the reference.

| Measure | Before | After |
| --- | ---: | ---: |
| Knee flexion RMS error | 8.25° | 5.88° |
| Thigh swing RMS error | 5.46° | 3.93° |
| Swing reach RMS error | 33.69 mm | 27.04 mm |
| Peak vertical pelvis acceleration | 16.23 m/s² | 7.99 m/s² |
| Peak knee acceleration | 174.31 m/s² | 125.96 m/s² |
| Peak forward ankle acceleration | 125.06 m/s² | 125.89 m/s² |

The planted-contact check now requires at least one stationary tread
sample throughout the measured walk. An ankle moves during heel and
toe roll. At 30, 60 and 120 Hz, all 41, 83 and 167 samples respectively
had a heel or toe below 0.1 mm moving less than 0.1 mm per frame.
Using a wider 1 mm threshold on the left boot, total motion near the
apron increased from zero to 0.88 mm. Intermediate speeds still have
more residual slide. The independent normalized ankle path check on
37_01 changed from 0.82% to 0.78% RMS. The braking replay checks that
the boots settle fully flat and stay still before restarting.
