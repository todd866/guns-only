title: Look over a shoulder without losing the aeroplane
area: world
rank: 14
size: 3h
state: underway
branch: native-raptor-view
needs:
skills: rust, graphics, swift, web
files: core/crates/guns-app/src/hud/ core/crates/guns-render/src/shaders/jet.wgsl apps/apple/macOS/ apps/web/tracking.js
---
## Why
The F-22 had a modelled combiner but the numbers sat outside it. Turning to follow another aircraft took away the horizon and the pilot's reference to the nose.

## Good looks like
The marks follow the glass. The little displays show flight data. While padlocked the canopy reference stays at the foot of the view. The bottom is the nose, the top is the tail. The cross is the other aircraft. The gold outline is the field of view. The attitude indicator moves with the aircraft even when looking aft.

In a dogfight tap T on keys, A on a pad or Play/Pause on the remote. Tap again to release. On the Mac and desktop web, Option/Alt + K turns camera head tracking on and off, and Option/Alt + J sets the next pose as straight ahead. The Mac also has a View menu. The page shows the buttons when the pointer moves. The camera starts only on request. No audio input, recording or video upload. The page loads the detector and one WebAssembly variant on demand. The first use transfers about 13 MB before compression.

## Prove it
From core run the padlock integration test, head pose, combiner and overlay tests, then run the picture tool with `raptor OUT 1280x720 1`. Check the forward, locked, released and chase pictures. Build the page and run `node tools/test-tracking.mjs SITE` from the root. The latter uses a synthetic camera stream. A real pilot still has to judge feel and latency.

## What changed after looking
At laptop size the old readouts ran into the sight. A single boxed strip was still hard to scan. The pilot now leans forward, the speed sits left, altitude right, and the rounds appear during a burst or near empty. During a pass the camera stays ahead until asked to turn. Looking back used to fill the picture with the seat. Leaning over the shoulder now reveals the tail and the other aircraft. The tail can still hide it at some angles.

Rendered the pass, both sides of the turn back and the chase on Metal. Checked the desktop page in Chromium on Metal with a synthetic head turn, a switch to padlock and no real camera. The Mac shell passed Swift type checking. The app library passed 353 tests, with six more for the padlock and four for drawing the lines. Two pilot tests also fail on the starting revision, scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot. The full lint check stops in unchanged flight code.

## Checking a close pass
The picture tool also saves `instruments.png` by feeding the normal head tracker a downward look. Six displays have separate jobs. The large one carries attitude, the left one true heading, the right one commanded and delivered power, and the lower one control surface movement. The small ones repeat calibrated knots and altitude in feet. These are game instruments on the project's F-22 model. Their arrangement and pages have not been validated against operational aircraft software.

During combat the amber range stays below speed. With padlock it moves to the reference at the foot of the view. The target brackets and directional cue can follow the aircraft beyond the combiner. The camera takes the short arc at six o'clock. The airframe still occludes an aircraft crossing behind a fin.

On the scripted pass, the largest angular error between the eye and the other aircraft from frames 238 to 389 fell from 12.1 to 7.1 degrees after the second adjustment. The test also releases the lock and checks the return to straight ahead. The separate tail crossing checks both directions at 30, 60 and 120 pictures per second.

On the apron the parked aircraft use the same roughness, normal, occlusion and metal maps as the flight model. A reflection probe between the hangars supplies the coated canopy and painted panels. Chromium on M5 Metal rendered the cockpit, the six displays and the shoulder view with synthetic camera input. The app library passed 355 tests and the padlock integration suite passed seven.

At 900 by 1440 the radio call now sits below the keys. When the view turns back from a lock both altitude and speed are legible right up to the edge of the screen. The lettering test checks whole words before clipping at three fields of view on desktop and both phone orientations. At 1440 by 900 the forward view leaves clear sky around the sight. Looking down shows all six working screens.

The renderer passed 90 tests. The full check still reports two dogfight outcomes also failing at the starting revision (scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot) and lint failures in flight code for the helicopter and trainer.

## Dogfight handling and sight, 27 December

The camera lesson in Alaska starts at 350 KCAS and trims for cruise. Dogfight inherited both. With a full tank and a thumb or pad at the initial lever position, the first pull reached 7.09 G, then fell to 4.18 G at 257 KCAS after three seconds. The aircraft had run out of speed. The keyboard also spent 600 ms ramping its input ahead of the flight controller. The phone was excluded from the own-stick mode that enabled the trigger and sight.

The fight now starts at 420 KCAS and military power. The lever stays live on pad and glass. The keyboard and remote keep automatic power and braking. Normal pull uses the protected envelope. A 220 ms prediction of measured load eases the lift request near 9 G during fast changes. This is a game tuning choice. The flight model still determines the measured acceleration, speed loss and blackout. The camera lesson retains its original trim.

In the November build (8010a05de, sim/DetentLayer.cs) a held pull could be eased by a half G with each opposite tap. Release reset the adjustment. That control is back in dogfights. The new keyboard test also covers interruptions and overlapping physical keys from 23456890f and 873d799d3. The phone uses the left power lever and separate GUN and LOCK buttons.

The sight follows the earlier continuous G rationale (a5dd76430) and the clear aiming area in 7275c94e8. The bank reference takes inspiration from the ghost horizon described in the Falcon BMS 4.38 avionics manual, section 4.3.2.2. This implementation uses two broken wings with tips toward the ground. Padlock transfers range and flight data to the canopy reference. The distant jet shader comes from the project's 3c5b44812.

Run the guns-app dogfight tests matching `first_break` and the guns-ffi phone test matching `a_thumb_opens_the_guns`. For repeatable pictures, run `guns first-break OUT 852x393 0 phone` and `guns first-break OUT 1440x900 0 keyboard`. These show the game overlay. UIKit and browser control targets are separate layers.

## Return fire and the crossing, 27 December

At 420 KCAS the original opponent fired in none of 24 predictable circling flights. The sight recovery and crossing geometry from c110c270c alone brought that to four. The opponent now estimates steering and aim from the same delayed samples, carries enough speed to turn back and reduces closure in trail. The turn starts earlier against a hard break at advanced levels. The ordinary pilot and opponent both have the same measured-load protection.

The same 24 flights drew fire in all 24 and ended in 20 gun losses. The test now checks the cause of loss. The cockpit padlock followed the fast pass within 5.8 degrees after removing the stop that held the pilot over one shoulder. The existing short arc and headrest clearance remain.

The scripted pilot used to sample the other aircraft even outside its field of view, contrary to the description in 94443226c. Its observations now take the pilot's reaction time. Once disengaged, it can rejoin using the bearing cue. The simulation covers eight seeds at six levels for each of three devices and three pilot skills. After the passing correction new pilots won 71 of 144, lost 19 and timed out in 54. Experts won 140 of 144, with four timeouts. That leaves the top end too easy. These figures describe the simulation, not human play.

The web throttle releases its finger on blur. Cancelled touches cannot press the gun or lock. Check with node tools/test-flight-keys.mjs.

A 420-knot crossing at minus 45 degrees came within 12.4 m. While turning clear, the opponent now offsets the flight path and suspends sight tracking. All 120 closing passes stayed outside the 20 m contact threshold.

### Clear pilot view for the fight

The miniature bank cue mapped thirty degrees of pitch to a fixed distance on the glass. That did not match the view. The fight now uses the pilot camera with the cockpit hidden. The five-degree pitch marks and the velocity vector use the same projection as the terrain. The horizon leaves space for the other aircraft. The gun cross and computed lead circle replace the training funnel in combat. Speed, load, power, altitude and range sit above the crossing path. A warning takes the heading's place. Padlock keeps the canopy reference.

The old test required the fight sight to stay inside the model's glass. That is now a free-flight check. The combat check covers the screen at three sizes, three fields of view and four head angles. It caught a partly visible gun cross on a narrow screen. A sight symbol that cannot fit now drops out. The first-break pictures show 8 G on both touch and keyboard. The touch browser check also caught the target crossing the G value before the air data moved up.

### Put the moving circle on the aircraft

The old circle marked where to point the nose. It now shows a round's position at intercept time with the target's travel taken out. The sight and the rounds share the trajectory calculation. The centre remains unassisted when help engages. The cross and velocity marker give way when they would cover the aiming circle. An empty gun loses its firing cue and firing effects.

The one-round test checks the circle against five straight tracks. A crossing test checks alignment within a tenth of a screen pixel from three eye positions. A held trigger test runs through the last round. The first-break pictures at 852 by 393 and 1440 by 900 show the sight before and during the pull.

### Keyboard roll in a fight

Ordinary keyboard flying limits roll input to half travel. In a fight the first tenth of a second now gives a small correction, and a held key reaches full travel in 0.38 s. The opposite key brakes the existing roll while held. Releasing both keys centres the stick. The flight model still determines how the aircraft responds.

The same 100 ms right tap at 30, 60 and 120 Hz left 1.27, 1.26 and 1.26 degrees of bank. The previous range was 1.60 to 1.73. In a full pull with right held for 0.7 s then left, peak roll rose from 107 to 214 degrees per second. The first frame of opposite roll came after 67, 83 and 100 ms respectively. Roll and pitch share the aircraft's available lift. In this manoeuvre the faster roll left about 6 G at the end, down from about 8 G. The web keyboard check banked right to 60.8 degrees and came back to 15.2 degrees.

### Keep the load through a reversal

A full pull with the stick across and then reversed showed a 9 G command, 15.8 degrees of sideslip, 6.72 G at the end of the roll and a jump to 10.36 G after centring the stick at an entry speed of 420 knots. At 500 knots the peak reached 11.50 G. The earlier attribution of the lost G to limited lift was wrong.

The corrected law in a fight now asks for the yaw acceleration of a roll about the flight path. The tail's available moment still limits it. The coordination fades as the wing separates or the jet slips sideways. The same law applies to both pilots. The keyboard brake stays at full demand until the opposite roll slows below 30 degrees per second.

The reversal test runs both ways at three speeds. At 420 knots it measured 8.98 G at the end of the roll, 9.07 G peak and at most 0.67 degrees of slip. At 500 knots the peak was 9.11 G. At 330 knots the peak was 7.27 G. On keys at 30, 60 and 120 Hz the reversal took 100 to 108 ms and ended between 8.91 and 8.93 G. These are simulation measurements.

### Read the padlock through a rolling pass

The attitude sphere now follows aircraft pitch and bank through steep climbs and dives while the canopy reference follows the look direction. The strip grows on small displays and clears the safe edges. The bearing arrow stays below the heading on return to the nose. The touch test tracks aft through a roll and releases in both orientations.

Run `target/quick/guns raptor OUT 852x393 1 phone`. In the rolling pass the strip showed 8.8 G in amber with the horizon nearly vertical. On release the arrow cleared the heading caret and the strip disappeared.

### Give the sight priority in forward view

In dogfights the pitch ladder follows the flight path with two intervals above and below. It retains the projected horizon and labels each ten-degree step once. Rungs and numbers clear the moving gun circle. Target distance carries RNG beside its units, separate from the boxed altitude. Touch keeps the throttle on the actual lever.

Ran `first-break OUT 1366x768 1`, `first-break OUT 852x393 1 phone` and the phone rolling pass. In the daylight and night approaches the opening view had two pitch numbers instead of eight. At 8 G the flight path fell below the nose as the horizon moved down. The horizon stayed in view after releasing padlock in a steep bank. The app and padlock tests passed.

### Test the opponents after the ninth win

The previous survey ended before the repeating top of the ladder. Run `cargo test --locked --profile quick -p guns-app --test dogfight expert_against_aces -- --ignored --nocapture` to fly eight seeds against each top pilot with the remote, pad and keys. The original top pilots fired in none of 72 fights. The scripted expert won 64.

The top pilots now look back as far as the expert can. With room below they roll into a descending break on the first delayed look. The runner pulls less and extends. In close they compensate for their own angular rate when following the moving sight. They still use the existing jet, reaction delay, sight error, burst and range rules. The first nine opponents retain the previous steering.

The expert won 14. The opponent shot the expert down 39 times. Six more fights ended at the ground and 13 had no winner. No aircraft collided. The nearest sampled separation was 81 m. Of the 39 shootdowns, 20 were against the remote, 18 against the pad and one against keys. These are scripted outcomes. The large difference still needs investigation. The ordinary test now requires the top turner to bring down an expert with gun hits.

### Make a small pitch correction on keys

Run `cargo test --locked --profile quick -p guns-app --test dogfight -- keyboard_pitch_corrections first_break_needs_no_override keyboard_roll_in_a_break --nocapture`. A 100 ms tap of Down used to move the nose 3.51 degrees at peak and leave it 1.72 degrees higher. Up gave 0.88 and 0.43. Down now travels to full stick in 200 ms. The same tap peaks at 0.94 degrees and settles at 0.46 at 30, 60 and 120 Hz. Up is unchanged. A held pull gave 5.12 G at half a second and 8.80 G at one second, previously 6.32 and 8.89 G. The gentler onset buys control of the sight. No extra key is needed.

The keyboard script used to hold a key continuously for a requested 40 percent roll or 50 percent pitch. It now accounts for how far a press moves the stick. Against the first six sampled opponents the scripted expert won 40 of 48 with eight timeouts. Against the repeating aces it won once, was shot down 13 times and left ten unresolved. Expert pad and remote outcomes did not change. No collisions were recorded, though one runner pass came within 18.8 m measuring both aircraft on the same displayed frame. The opening turner also ran to time in all eight expert keyboard fights. These are issues to follow up.

The browser keyboard test entered a dogfight, raised the flight path from 0.05 to 15.48 degrees with Down and lowered it to 12.44 degrees with Up. The touch check still fired without moving the lever and selected padlock.

### Break the opening circle and clear a low crossing

The first pilot could orbit the last sighting for more than 30 seconds with the other jet directly behind. After 13 seconds without contact he now reverses his search for three seconds when he has height and no predicted crossing. The search uses his own bank and time out of sight. Low over the terrain, a pilot seeing a jet close from below and behind rolls out and climbs for two seconds past the last warning.

The first column from the three `scripted_pilots_on_` tests covers 72 opening fights. Before this change 32 ended with the player winning, three ended in collisions and 37 timed out. After it 58 ended with the player winning and 14 timed out. All eight regular and all eight expert keyboard runs finished. The eight beginner keyboard runs still timed out. In a second set of eight seeds per device none of the 24 beginners collided either.

Run `the_runner_climbs_clear_of_a_slow_crossing_near_the_floor` and the ignored `expert_against_aces` survey. The two close keyboard passes previously reached 18.8 and 31.0 m. Both now stay over 50 m with the closest at 67.8 m. No collisions in the 72 ace fights. These distances compare centres in the same rendered frame.

### A single gun sight through the merge

The dogfight uses an unobstructed flight display. It does not claim to reproduce the real aircraft's avionics. Free flight still uses the modelled cockpit. Put the moving ring over the other aircraft. A broken ring means beyond the game's recommended 900 m range. A solid ring is in range. When a burst is predicted to hit, the ring thickens, turns yellow and clears its centre so the fighter remains visible. The fixed gun cross appears only without a computed sight. Padlock keeps the target and the bottom strip clear of gun marks. Neither the rounds nor the aim assistance changed.

The remote's orientation lesson and easy flying offer were obscuring the first turn. They now stay out of combat. The controller diagram and physical cockpit also used to appear for a few seconds after a win. The result now takes the heading position, dropping the old target marks and keeping the pilot view into the next merge.

Run the dogfight picture sequence at 1366x768. The renderer now settles on the same simulation tick for each capture. The first firing solution at 16.7 s showed the aircraft inside the ring at 3.9 G. At 18.0 s the result replaced the heading while the horizon and air data stayed visible. Checked the first break by day and night at 1366x768 and 852x393 and the browser touch controls and padlock through a crossing in silent mode. All 376 app unit tests passed, including the range boundary, crossing sight and view through the result. The signed phone update to build 516 and its offline bundle were verified.

### Keep control through a reversal

For 2.2 seconds after a win the view stayed up but the controls reverted to free flight. Keep the dogfight stick, coordinated roll, pitch protection, touch throttle and button assignments until the next merge. Leaving the fight still restores the ordinary controls. The test `a_win_does_not_interrupt_a_loaded_reversal` compares two flights at 60 Hz across touch, keys, pad and remote, one with a win at the start of the reversal. The attitude, load and throttle samples agree on every frame.

On both touch paths a movement of four to twelve points could steer and then pause on release. In a fight a drag now consumes the tap, including a return to centre or a last movement delivered with the lift. The native gun and lock buttons also ignore cancelled presses and stay held until the last finger lifts.

Build 517 was signed, installed over 516 and checked against the offline bundle. The native phone harness passed 11 tests, including a flight to the end and the new cancellation and gesture checks. The app passed 377 unit tests, 21 dogfight and eight padlock tests. A diagonal pull reached 8.78 G after one second. The six web input tests passed locally. In the silent 852x393 browser flight an eight-pixel correction banked 3.38 degrees without pausing. A right turn reversed through level, a deliberate tap paused, and the gun and lock kept the lever at half travel. Checked the daylight view in both colour schemes and the padlock strip through the pass.

### Pick up a distant aircraft and return to the sight

On the scripted rearward pass, releasing padlock took 2.34 to 2.37 seconds to get back within two degrees of the nose. A release towards the forward sight now eases through the remaining angle in a time set by how far the pilot has turned. Normal glances and the spring used to look into turns keep their own response.

Cockpit padlock in a dogfight can now narrow the camera field of view once the target settles near the centre. The whole scene and the field of view on the canopy reference use the same projection. The aircraft stays at its modelled size. The view opens back out on approach, when looking away and on release. A distant light against terrain is still easier to locate by its brackets than by the aircraft outline.

Run `release_restores_the_sight_after_a_pass` at 30, 60 and 120 Hz. The same pass reached 1.79 times normal magnification, was back to 1.00 at 346 m and returned within two degrees of forward and one percent of normal scale in 0.67 seconds at all three rates. Inspected the scripted cockpit crossing, shoulder, lock and release at 852x393 and 1366x768 and the silent browser crossing on Metal. The 378 app unit tests, 21 dogfight, nine padlock and 11 phone tests passed. Build 518 was installed and checked against its offline bundle.

### Keep the flight path in sight

The dogfight uses a functional display. In the opening pass the fixed cross used to suppress the velocity vector even without a solution. Now the velocity vector follows the aircraft's travel and the fixed cross yields when close to it or the target. A firing solution still has priority. An empty gun clears both gun cues. Free flight retains its separate glass and training funnel.

The heading ticks and air data boxes are gone. The selected units sit above airspeed and altitude. Looking aft keeps the fixed data and removes the forward ladder. Padlock retains its own strip with smaller target corners. Three old checks required the previous blank aft display or a cross over the target or with no ammunition. The revised checks also require the cross to return when clear and the forward ladder to stay out of the aft view.

Inspected the opening, turn, pass and release at 852 by 393 and 1366 by 768. At 8 G the cross sat above the flight path, while level flight kept the velocity marker on the horizon. Distant aircraft are still hard to see over land. The silent browser run covered both colour schemes at both sizes, firing at constant power and locking and releasing. Passed 379 app, 21 dogfight, 9 padlock and 11 phone tests. Two optional dogfight surveys were skipped. Verified the signed update from build 518 to 519 and checked the bundled offline page against the generated one. No live flight on the device.

Workspace tests and scripted demo passed. The full gate remains red on pre-existing Clippy findings in traffic and trainer code.

### Keep sight of the fighter against land

At long range the small aircraft filter spread even resolved wings into the next pixel. It now narrows as the aircraft grows, keeping the broad filter for subpixel aircraft. The F-22's shaded paint gets darker at small projected widths, with normal lighting restored by 48 pixels. Sun glints, cloud cover, haze, depth and the gun solution stay independent of that adjustment. The daytime flash spreads less, with its old spread retained at night.

Run `target/quick/guns contact target/contacts 852x393 1` and repeat at 1366x768 in a second folder. Compare the same dogfight fighter against the background without it, moving in eighths of a pixel with the strobe off. Mean peak absolute luma difference over land at 350, 650 and 1200 m rose from 29, 21 and 15 to 54, 39 and 22 on the small frame and from 39, 34 and 25 to 60, 57 and 44 on the larger frame. At 2000 m the downhill sample was 64 m below ground and stayed within one level of the empty scene. These are image measurements for one aspect and lighting setup. Distant contacts remain small.

Inspected the contact sheets, day and night break, merge, crossing, shoulder, lock, release and chase. The aircraft is easier to distinguish against the hills in the crossing. The silent browser run covered light and dark at both sizes and padlock through the pass. Workspace tests and demo passed on the first rendering change. The full gate still failed on existing flight and traffic lints. After the strobe adjustment 92 renderer, 379 app, 21 dogfight, 9 padlock and 11 phone tests passed with two optional surveys skipped.

Verified the signed update from build 519 to 520 on the phone and compared its offline bundle with the generated page. Flight captures were made on the development machine.

### Fly the fight from the sight

The dogfight is a full-screen flight display. The F-22 model in free flight is still an approximation. The layout follows the [velocity, altitude and heading conventions in the Viper simulator guide](https://dcs.man-sim.org/en/f16/07.hud/) and its [use of a simpler sight in a dogfight](https://dcs.man-sim.org/en/f16/18.ata/). These are interface references. The scale intervals, colours, gun cues and controls belong to this game.

Read calibrated airspeed at left, altitude above sea level at right and magnetic heading at the top. The tapes move past fixed pointers. The winged circle shows the velocity vector. Put the plain ring over the aircraft. A broken ring means beyond gun range, solid means in range, gold means a burst is predicted to hit. VC is closing speed along the line of sight. Positive closes, negative opens. The solution uses both aircraft's velocities, bullet flight time and drop. The angular cutoff for the small physical glass no longer hides a crossing shot that fits on the full screen. The sight falls away when the target leaves the screen, goes behind the jet, the gun runs out or padlock takes over.

In a fight W and S move the throttle. Release to keep its setting. Pushing from below full dry power stops there. Press W again to light the burner. Holding S through idle deploys the speed brake. The caret shows the command while the engine catches up. H explains gun cues and uses the selected hand and pitch direction. On the left layout T and G move power, X toggles padlock, Space looks around and Shift fires. On the right P and L move power, J toggles padlock, Enter looks around and Space fires. Touch has its own card. The remote keeps automatic power.

Run the dogfight, padlock and phone tests. For the time each opening gives the pilot to fire, run the ignored opening_windows test with --nocapture. Each count is in frames at 60 Hz. The test separates the player's shots from the other jet's and keeps the first pilot's original delay.

In the first set of pictures the extra scale labels competed with the firing ring. The numbers beside the moving ticks now drop out on touch and when the sight comes into range. In range the velocity marker and true horizon stay, with space around the target. The first browser pass also showed a crossing taking the speed off the screen. Now the value appears above the aircraft until it clears the pointer. The H card no longer has the moving sight behind its text. Inspected the day and night break, shoulder check, crossing, padlock, release, chase and the full sequence through a hit and next merge. A distant aircraft over land can still be hard to pick out inside the corners.

The two low crossings measured 92.8 and 229.0 m minimum separation. The runner had rolled straight back across the pursuer after the pull, getting as close as 45.9 m. It now unloads and extends until clear, with a time limit on stale contact. No collisions in the separate 72 expert fights against the top three opponents. A held pull on the keyboard reached 8.79 G after a second without an override.

On the six sampled rungs the keyboard pilot won 18 of 48 as a beginner, 36 as a regular and 48 as an expert. The earlier counts were 12, 31 and 48. The first opponent remains difficult on keys. In eight beginner openings the longest continuous opportunity was 53 frames, just short of the pilot's reaction delay. No rounds fired, seven undecided, one loss. This is a test pilot, not a playtest by a person.

The application, dogfight, padlock and phone checks passed. The silent browser run used Metal 3 at phone and laptop sizes in light and dark. The lever held at 37 percent while firing, stopped at 50 percent on the next push and reached 98 percent on the second. Verified the signed in-place update from 520 to 521 and matched the offline page to the build. The flight pictures come from the development machine.

The full workspace tests and scripted demo passed. The full gate still fails on existing loop lints in guns-engine. The separate application lint run reported eight warnings, all in untouched files.

### Read the shot without a second set of sights

The dogfight is a functional full-screen HUD from the pilot's eye. Free flight has the physical cockpit. Neither claims to reproduce operational Raptor display pages. The [public cockpit photograph](https://www.airandspaceforces.com/PDF/MagazineArchive/Documents/2002/September%202002/0902raptor.pdf#page=7) is a reference for the panel arrangement. The [Viper simulator guide, HUD control panel](https://www.digitalcombatsimulator.com/upload/iblock/3dc/5p9ejw7gi488n9zd15csrxxs8os2dflk/DCS_F-16C_Early_Access_Guide_EN.pdf#page=93) describes keeping digital readouts with the moving scales switched off. These are references for the layout and the option.

The dogfight starts with calibrated speed on the left, altitude above sea level on the right and magnetic heading above. Pause and choose HUD SCALES to toggle the moving scales. The setting survives a restart. Sound stays on the first settings page. The winged circle is the velocity vector. The white corners locate the other aircraft. Fly the plain ring onto it. Dashes mean outside gun range, a solid ring means in range, and a gold ring means the game predicts a hit. The white corners clear the centre of a good shot. Lock uses the separate canopy reference.

In free flight with the jet's own stick, GUN SIGHT in pause selects the practice funnel. It also comes up during a burst. The old drawing divided by distance a second time after projection. The two rails now span the projected width of the game's fighter at the sampled depths. The round's trail is relative to the moving aircraft, so the aircraft's speed is not added to the muzzle speed a second time. The marks at 300 and 600 metres fall on sampled points. The game still uses the same rounds, stick inputs, damage and hit rules.

The panel's attitude display uses angular elevation and bank. The compass now marks its true heading with T, below the compass rose. The power bars show lever command and delivered power relative to the dry detent. The old numbers showed lever travel as though it were an engine percentage. The two repeaters identify their units.

For pictures, run raptor at 1366 by 768 and again at 852 by 393 with the phone argument. The downward look in the fight is now look-down.png. The tool leaves the dogfight and checks that the physical cockpit is present before saving glass.png and instruments.png. It also fires a practice burst on keys. In the first pictures the pitch figures were cut off beneath runway range and the free flight gun cross sat over the velocity vector. In the next set the dashed ring looked nearly solid on the small screen. The out-of-range dashes are now shorter and the ladder allows for the larger sight on touch.

On the development GPU the corrected shot showed a single open gold ring around the aircraft. At phone size the visible gaps in the distant ring were clear of the ladder in the break. Checked the nine touch layouts through the pause switch and back into the same fight. Inspected the contact, merge, bank, padlock, release, next opponent and both cockpit angles. The silent local browser build on Metal 3 saved both scale settings and resumed. Inspected light and dark screenshots at phone and laptop sizes. The throttle held during gunfire and stopped at dry power until a second press. The 456 focused tests passed. Verified the signed phone update from 521 to 522 and its matching offline bundle. No live flight was flown on the device.

### Keep the flight path in view in the turn

In the free flight demo the pitch bars stopped above the numbers and took the flight path marker with them. The speed and altitude now leave a clear space between them. The marker can descend through that space at its projected position until its wings would touch the numbers or the frame. The regression check covers level wings and 55 degrees of bank both ways at 852 by 393 and 1366 by 768.

In the scripted 3.8 G turn the winged circle was visible between 395 knots and 3120 feet. It also stayed clear in the 4.3 G turn flown with keys in the local browser build. Inspected the demo, both sizes of the cockpit and pass, practice burst, low look, padlock and release. The silent browser run on Metal 3 covered both colour schemes, both scale settings and resuming the same fight. These are development captures. Verified the signed update from 522 to 523 on the phone and matched the offline bundle. The installation check leaves the app closed.

All 457 focused checks passed, with three optional surveys skipped. A held pull reached 8.79 G in one second on keys. The full workspace tests and demo passed. The full gate still stops on three existing loop warnings in guns-engine. The separate application lint reported eight warnings outside the changed files.

### Keep a reference through the firing pass

In a close shot the HUD keeps the horizon. If the horizon leaves the ladder, the nearest visible numbered pitch bar replaces it. The bar leaves a gap around the aircraft and the gun solution. Previously even a brush against the sight could remove both halves of the horizon on a phone. The G and power group now gives way only over the rows it actually uses, and can move clear of a crossing. The target corners stay white in padlock. A gold ring in the forward view is the firing cue. Very close range now reads in tens of feet or single metres. A pass at 12 metres used to say zero feet.

The touch throttle shows IDLE, DRY, MIL or AB inside the existing handle, using the same detent as the flight controls. The amber half of the track selects the burner. The handle shows the command. The touch pilot now fires with the gun input and leaves the lock button alone when slowing down. In the phone test one thumb stays on the stick while the other moves the lever to full power and then fires. Across nine safe area layouts the regular pilot scored four hits, won and reached the next merge with a fresh belt. Gun and lock inputs did not change the power setting.

### Give the first turner a way out of a blind circle

The first turner breaks at 900 metres instead of 1,000. After 13 seconds without sight of the player, he rolls towards level for up to six seconds before looking back across the turn. Regaining sight, the ground and a predicted close pass take priority. Other rungs keep their previous manoeuvres. The gun, hit rules, pilot reaction times and aircraft limits are unchanged.

Run the dogfight tests opening_windows and opening_from_the_menu with --ignored --nocapture. In the eight seeded openings on keys the first pilot went from no shots to two wins. On those two passes he had 80 consecutive frames to fire at 60 Hz. The other six still ended undecided. The gamepad pilot won six and the remote pilot won eight. Holding Down reached 8.79 G after one second without an override.

The menu test uses the actual first opponent, 30, 60 and 120 Hz, different delays on the first input and different aiming errors. The first 96 fights went from 27 with a shot, 22 with a hit and 19 wins to 41 with a shot, hit and win. The median time to first shot among those who fired increased from 42 to 56 seconds. A further 96 gave 51 with a shot and 50 wins. We used both sets to reject earlier timings that led to collisions. The selected timing had no collisions in the 192 runs. The closest approach was 17 metres. These are scripted flights.

The separate low valley check found another collision in an earlier version after 55 seconds. Run guns dogfight with the folder, dimensions, detail 1 and keys, pad, remote or touch. In the final pictures the remote pilot tracked, fired, hit and met the next jet. The keyboard, gamepad and touch beginners in that valley still did not fire in two minutes. On the straight padlock pass at all three frame rates the closest point was 365 metres at normal magnification. Release took two thirds of a second. Inspected the cockpit, practice burst, panel, rolling pass, lock and release at laptop and phone sizes, the demo and all four dogfight sequences on the development GPU.

The 462 focused tests passed, followed by both optional opening surveys. Verified the signed in-place phone update from 523 to 524 and matched the packaged offline page to the generated one. The installer leaves the app closed. No live phone flight was flown.

On the silent local browser build with Metal 3, slid the handle from MIL to AB and back, checked the accessible value and used the gun and lock. Power held at the selected position. Both display settings saved and resumed the same flight. Inspected phone and laptop captures in both colour schemes. On a direct crossing, G stayed visible but moved to the foot of the display while speed went to the top of the column.

### Keep G beside speed in a crossing

When a crossing pushes a digital readout up, the rows under it go with it if they will clear both the aircraft and the firing cue. The same check keeps range and closure by altitude. The optional moving scales keep their own space. The test covers both display sizes with and without power, rounds and height above ground.

In the silent browser replay on Metal 3 the aircraft passed under 451 knots and 1.0 G together. At 457 knots the pair had returned to their usual position. Inspected both colour schemes at phone and laptop sizes, plus the practice sight, panel, rolling padlock, release and the four low valley flights. The previous low valley results held. In the menu flight the scripted touch pilot won on each of nine layouts. All 463 focused checks passed. The signed in-place update from 524 to 525 passed the installed version and offline page checks. The installer left the phone app closed.

The workspace tests and demo passed. The full gate still reports three existing loop errors in guns-engine under Clippy. The separate app lint found eight warnings in untouched files.

### Start the Canyon fight clear of the training floor

Canyon used the free flight height of 930 metres. That put the two jets 565 and 562 metres above the terrain. The first opponent was already below his 5,000 foot floor and could not finish his normal break or blind search. Both maps now use the height of the camera exercise and at least 2,500 metres over the start. Each keeps its own location and heading. The player can still fly low. Run guns dogfight with low after the hand to replay the original valley pass.

With the higher start a keyboard replay at 120 Hz found the turner banking back across a jet that came into sight just behind his right wing. The two touched after 83 seconds. The existing roll out and climb for a close crossing from below now applies at any height. Minimum separation changed from 11.8 to 30.8 metres. The pilot kept flying for the full two minutes. The separate trial of climbing faster below the floor gave fewer wins and another collision, so it was set aside.

Compared 24 first pilots per hand at 30, 60 and 120 Hz, with delays up to three quarters of a second. With touch at military power the four hands together went from 19 fights with hits and 18 wins in 96 starts to 62 with hits and 61 wins. Ground losses went from 17 to zero. The median first shot among those who fired came later, at 56 seconds against 26. The touch pilot alone went from 11 wins to seven at military power. Advancing the lever after a second gave 22 in 24 on the new start. There were no midair collisions in the 240 Canyon runs including both heights and both touch settings, or in the 192 Alaska menu flights. These are scripted outcomes.

Run the Canyon and crossing tests in dogfight.rs. In the original valley replay all four hands still have the old entry height. In the standard fight all four scored four hits and won with the touch pilot advancing power during the approach.

### Keep the last thumb movement on the throttle

A quick flick could end between two pictures and leave the old setting in place. The phone and browser now hold the final position for the next reading. In a fight tap the upper mark for full burner, the middle for dry power and the lower for idle. Drag from anywhere on the lever to adjust power by hand. A cancelled touch cannot select a stop.

Run the phone tests and test-flight-keys.mjs. All 468 focused application and phone checks and seven local browser input checks passed. The phone tests kept the stick over through taps, a flick and a cancelled touch on nine layouts. On both maps the touch pilot on each layout advanced power, fired, won and started the next fight. In the separate Canyon picture run the touch pilot at dry power saw the gold ring but held fire for the full two minutes. The keyboard pilot fired and saw four hits after 57 seconds.

Inspected both heights with keys, pad, remote and touch. The gold ring stayed clear of the speed and height boxes through the turn. The rolling padlock kept the aircraft above the strip. In free flight the practice sight stayed on the glass. Checked the silent local browser on Metal 3 at phone and laptop sizes in light and dark. The three taps set full, dry and idle power, then a fourth returned to dry. Gun and lock left it there. Both scale settings saved and the same fight resumed each time.

The workspace tests and demo passed. The full gate still reports three loop errors in guns-engine under Clippy. A separate app lint reported eight warnings in untouched files.

Verified the signed in-place phone update from build 525 to 526 and matched the offline page to the build. The installer left the app closed. The flight pictures came from the development machine.

### Keep the aircraft visible through a burst

The centre dot could hide a distant fighter. At closer range the white corners cut across the gold ring, and the edge of the ring covered the aircraft as it crossed. The sight now leaves a gap over the jet without moving the aim point. Each corner gives way as a pair of strokes. The flight path marker keeps its place when the sight clears the wings and fin. An earlier check against one big circle hid it on the first keyboard hit.

The crossing test in page.rs checks 2,178 positions at 350, 800 and 1,500 metres on phone and laptop layouts. The first run found only one corner left during a pass at 1,500 metres. With more space between the corners and the sight there are at least two complete corners until the shot is on. The separate edge test checks that a visible shot at the top of the screen does not grow a direction arrow.

The renderer draws the glowing rounds in the scene. Their streaks use the last sixtieth of a second of motion relative to the pilot, or less for a new round. The exposure, glow and falloff are choices for the picture. Each end has its own depth. The gun, hit rules and controls are unchanged.

Run guns contact with the output folder, 852x393 or 1366x768, and detail 1. The check uses the low valley because the higher menu entry put every sample in clear air. At both sizes the crossing and end-on lights showed against land and sky through 1,200 metres. At 2,000 metres downhill, 64 metres below ground, the brightest difference in red was one step. Run guns first-break with phone or keys and append burst to see live rounds in the turn and during a switch to night. The lights and instruments show in the dark picture. The ground is nearly black just after the switch.

In guns dogfight with touch-full the pilot advanced power one second in, fired, scored four hits by 30.1 seconds and met the next fighter at 36.7 seconds. At dry power the same touch pilot went two minutes without firing. The keyboard pilot won with four hits at 57.4 seconds. Inspected the low and normal starts, the practice sight, instruments, padlock and release. Checked the silent local browser build on Metal 3 at both sizes in light and dark. The flight pictures are development captures. All 565 focused checks passed, with four optional surveys skipped.

The full workspace tests and demo passed. The full gate still stops at three existing loop errors in guns-engine under Clippy. Verified the signed in-place update from 526 to 527 on the phone and matched the packaged offline page to the generated one. The installer left the app closed.

After switching the padlock test to the shared maths and the light comparison to four-channel pixels, all nine padlock tests passed again. The two contact runs gave the same measurements as before. The separate lint of guns-render, guns-app and guns-tools reported nine warnings in unchanged files.

### See a loss of airspeed early in the turn

In one Canyon replay the touch pilot was down to 248 knots and 3.8 G after twelve seconds at maximum dry power. The keyboard and touch pilots at that setting went two minutes without firing. A low reading on the G meter can come from losing speed in the turn. The first pull in the separate instrument check reached 8.8 G at dry power.

An arrow beside calibrated airspeed now shows gain or loss. With the moving scales on, the tip points six seconds ahead at the current rate until it reaches the end of the scale. See the source and game choices in facts.md. With the scales off, a longer arrow means a faster change. The padlock strip keeps just the direction. A steady speed, a head turn away from the nose or a contact over the number clears the forward arrow. The measurement runs at the flight tick and starts fresh each fight. It has no authority over the controls.

The touch lever used to read IDLE with the speed brake out. From the top the marks now select full burner, maximum dry power, idle and brake. The lower white mark brings the brake in. The bottom amber mark sends it out. The phone test waits for the surface to move and checks its position after idle, brake and idle on nine layouts. It also tries a flick and a cancelled touch with the stick held over.

Run guns first-break with the output folder, size, detail 1, phone or keys, and burst. Add scales, metric or both. Inspected all four combinations at 852x393 and 1366x768. During a jump to night the ground used to go black because the exposure was still set for daylight. On the phone layout, the patch from (110,285) to (740,390) ranged from 0 to 1 in eight-bit greyscale on the first night picture. It now ranges from 7 to 31. Sudden changes of sun height and explicit camera cuts reset the light meter in each view. A continuous turn retains adaptation.

In the silent local browser on Metal 3, checked phone and laptop layouts in light and dark. Tapped AB, MIL, IDLE, BRAKE, IDLE and MIL. The lever read 100, 50, 25, 0, 25 and 50 percent of travel. No label overflowed its handle. Gun and lock left the lever in place. Both scale settings saved and the same fight resumed. Checked partial power, dry and burner on keys.

Compared the same 24 opening pilot seeds on each map at 30, 60 and 120 frames per second in turn. Starts were delayed by zero to three quarters of a second in steps of a quarter. With two minutes per fight the touch pilot fired in 16 of 48 at maximum dry power. If the pilot tapped full burner after losing speed at more than ten knots a second for nine tenths of a second, it fired in 37 and hit in 36. Two of those 48 trials ended in a collision. Selecting full burner at one second gave shots in 38. Easing the pull below 325 knots when the trend was down gave shots in 25. These compare scripted inputs. They tell us nothing about a person's reaction to the arrow. In 60 runs with unchanged inputs the recorded results matched the previous build.

Run the two airspeed_trend checks in the dogfight test. The first test originally assumed that the jet would accelerate as soon as the pilot let go. After pulling straight up, it was still climbing and slowing at 1 G three seconds later. The check now compares the trend against measured speed through the climb and tests recovery by lowering the nose under power. The other test repeats the delayed power change with the first touch pilot. It selected burner at 3.38 seconds in Alaska and 3.07 in Canyon, with a hit at 30.53 and 30.48 seconds respectively.

Verified the signed update to build 528 over 527 on the phone. The packaged offline page matched the generated page. Left the app closed. All flying and pictures came from the development machine.

All 579 focused checks passed, including 16 phone and seven local browser input tests. Four optional surveys were skipped. At 30, 60 and 120 frames per second the arrow agreed with the last half second of recorded speed through the pull, climb and recovery. Inspected the full fights through the next opponent on keys and touch. Six of the seven demo pictures were identical. In the banked cockpit picture no colour channel changed by more than four steps.

The workspace tests and demo passed. The full gate still stops on three existing loops in guns-engine under Clippy. A separate lint of the four changed crates reported nine warnings, all in unchanged files.

### Change power without losing the shot

The early fight in 0cd436d96 put the whole pull in the pilot's hand even when rolled onto a wing. The protected pull in 8989beebf restored pitch travel at the edge of a circular stick. Keep that travel. The issue here is having enough speed for it to work, and being able to shed speed in a crossing without having to find the previous throttle setting again.

A tap on 1, 2 or 3 selects idle, maximum dry power or full burner in combat. The right hand has 8, 9 and 0. The lever goes there on the press, even if released before the next picture. W and S still move it from there. The engines take time to follow. Hold B, the left bumper on a two-handed pad, or BRAKE below LOCK on glass for drag at the chosen power. Let go to retract. At the bottom of the lever the old brake still works. An amber BRAKE beside G follows the actual travel. The separate hold has no wheel brake function.

The six moving surfaces use the directions in the Edwards paper linked in facts.md. The amount of travel is a choice for the picture. The mix leaves room for the pilot's roll and yaw. There is no second application of drag. Run guns jets brake with a picture path, 1000x485 and --detail 1 for the comparison from aft.

The three control runs at military power applied the brake for 1.8 seconds. On keyboard, pad and glass it reached 97 percent and the jet was 4.58 knots slower than on the unbraked pass. Power matched. The jet may still accelerate.

For a separate keyboard survey the same first pilot flew 24 seeds on both maps for up to two minutes at 30, 60 or 120 frames per second. The twelve old keyboard and 48 dry-power runs in common with the previous survey matched line for line. Of 48 fights using the old keyboard throttle, the pilot fired in 22, won 21 and lost none. At military power he fired in one and won none. A single tap of 3 a second in gave 27 with shots, 26 wins and four losses, including a collision. Waiting for the speed trend used in the touch survey gave six with shots and three wins. Switching directly between idle and burner gave nine with shots. Holding B for the pilot's calls to slow down after lighting the burner gave 27 with shots and two collisions. These are trials of scripted pilots. No automatic change of power follows from them.

The first full check caught a mismatch. The control card described the left bumper, but the diagram's live binding table still described open flight. The two now use the same rows. Kept X in the diagram for its separate override. All three tests comparing the diagrams with actual inputs passed on the next run. The H card groups flight, power, view and guns. Checked the two columns at 1280 and 1024 wide and the single column at 900 square and in portrait. H paused and resumed.

Checked the silent local browser on Metal 3 with light and dark phone and laptop layouts. Three 48 pixel controls down the right, with no movement of GUN or LOCK. A cancelled hold left MIL selected and the brake came back in. The gamepad test held burner through a brake cycle and the paused controller picture showed SPEED BRAKE. The paused menu still had pitch marks showing through the centre. On the aft comparison both the outboard surfaces and the rudders came up into view as the flaperons went down. The hinge checks cover the three models. Rechecked the first break, padlock, release, gun pass, free flight glass and instruments. The two pilots in guns dogfight scored the fourth hit at 30.1 seconds on touch with burner and 57.4 seconds on keys, then met the next jet. On the protected pull the display read 8.8 G after three seconds at all three frame rates.

589 focused Rust tests passed before the diagram correction, then 398 app and three diagram tests. Four optional surveys skipped. The ten web input checks and the Mac keyboard check passed. The full workspace tests and demo passed. The full lint stage still fails on pre-existing loops in the engine and helicopter. The separate lint run on the changed crates found nine warnings in untouched files. Verified the signed in-place install from build 528 to 529 and compared the offline page. The phone stayed closed.

### Clear the sight behind the pause menu

On the paused gamepad picture the pitch line ran through STEER and the pitch numbers through two other choices. The whole combat sight now clears while the pilot reads the menu, including the controls. The pad drawing stays available in pause. Resume restores the instruments. G and the deployed brake indication also have an extra gap, checked on glass and keyboard.

All ten padlock tests passed, including the new keyboard pause and resume check. In the silent local browser on Metal 3 the gamepad brake retracted, the menu had no flight marks and the sight returned at the same burner setting. Checked phone and laptop layouts in both appearances. Six of the seven demo pictures matched before and after exactly. The banked free flight picture looked unchanged. The full workspace tests and demo passed. The lint step still reports errors in unchanged guns-flight and guns-life. The signed update from 529 to 530 was verified on the phone and the offline page matched. The app was left closed.

### Check the nose without losing the other aircraft

In the dogfight, tap LOCK on glass, A on the pad or T on the keyboard to track the other aircraft. From there, press the same control to turn forward. A short tap releases the lock. Hold for at least 0.28 seconds and let go to look back at the moving aircraft. On left-hand keys use X. On right-hand keys J also works. On the remote a hold still slows the aircraft. The source for the forward glance and the choice of controls are in facts.md.

The normal flight display returns as the camera looks ahead. It uses the existing flight path and gun calculation. Looking ahead takes priority over head tracking. Changing devices, pausing or losing the target cancels a pending return. The controls page explains the gesture. It stays out of the way during the fight.

In the padlock tests the pilot looks more than 90 degrees away from the nose before checking ahead. After a second holding the control the camera pointed straight ahead to two decimal places. A second after release, the target was 0.14, 0.17 and 0.19 degrees from the centre at 30, 60 and 120 frames per second on keys, pad and touch. A short tap still released it. Checked simultaneous power and gun inputs on both one-handed layouts. The opening pull without an override reached 8.79 G on keys and 8.88 G on touch and pad.

The dogfight and padlock suites passed 46 tests with four optional surveys left out. The 18 phone bridge tests passed. In silent local Chromium on Metal 3, checked laptop and phone layouts in light and dark. With the sun on a cloud the old pale press hid the white LOCK lettering. A held LOCK or GUN now has dark lettering on a light background. BRAKE is amber while pressed. The touch lever stayed at military power and the keyboard at full burner during the glance. The awareness bar came back on release. Inspected the control card at wide and narrow sizes. Six of the seven free flight pictures matched exactly. The banked view looked the same.

Verified the signed update from build 530 to 531 on the phone and compared the offline page with the build input. The app stayed closed on the device.

The workspace tests and demo passed. The lint stage failed on three existing indexed loops in guns-engine. The separate lint check of guns-app and guns-ffi completed with eight warnings in unchanged code.

The ordinary survey flies eight seeds with keys, pad and remote against opponents 0, 1, 2, 4, 6 and 8 for up to 90 seconds each. The opponents fired in 10 of 144 beginner trials and in none of the 288 regular and expert trials. In the separate expert_against_aces survey the repeating opponents fired in 52 of 72 trials and shot down the expert in all 52. No collisions in the ace trials. This measures the scripts. It raises a question about the step up to the aces.

### Return fire before the aces

The old survey omitted the eighth opponent. Run the dogfight tests and then run last_three_before_the_aces and expert_against_aces with --ignored --nocapture. The new survey covers each of the last three opponents at all three pilot skills on keys, pad and remote. It reports the mean longest time out of sight and how often the opponent came within five degrees of a shot in range. It checks every run for collisions.

Before the change the regular and expert pilots saw no return fire in those 144 runs. They never gave the opponent even that five degree opportunity. Some keyboard fights went most of a minute without contact. The normal checks passed even when a collision was the only keyboard beginner loss. The new survey caught the collision at the seventh opponent. The closest approach for that group of eight went from 13 to 46 metres and the opponent now won once by gunfire.

Giving all three an early descending break led to collisions in one trial and 94 undecided fights out of 144 in another. Only the last roller takes that route now, with height to spare. The three look 130 degrees from the nose and follow the moving sight on the opening turn. After 20 seconds, outside gun range, they go back to working towards the trail position. The same reaction delay, aim error, firing time, gun, range, flight controls and ground recovery apply. Checked both sides of the blind spot for each level.

No collisions in the final 216 runs. The last roller fired in 22 of 24 expert runs and eight of 24 regular runs. The regular pilot won four, lost eight and was still flying at 90 seconds in twelve. The expert won three, lost twenty and was still flying in one. Against the seventh and eighth opponents the regular and expert pilots still saw no return fire. On the ninth, nine beginner losses were ground impacts. These results leave a steep step. A scripted pilot follows the same habits on every attempt. Its results do not measure how a person flies.

The 36 groups of ammunition and damage reports for the four earlier opponents sampled in the short test matched the previous build. All nine groups of ace results matched, including times and closest distances. Ran 33 dogfight tests, 13 opponent unit tests and both optional progression surveys. Inspected all seven free flight pictures. Six matched exactly and the banked view looked unchanged. Rebuilt the silent local site and checked the control card, forward sight and padlock return on Metal 3 in Chromium, including light and dark layouts at phone and laptop sizes.

The workspace tests and demo passed. The full lint check stopped on the same three indexed loops in guns-engine. Clippy on guns-app alone completed with eight warnings in unchanged files. Verified the in-place update from 531 to 532 on the phone, including the signature and offline page. The app was left closed.

### Recover once in a fast dive

The dogfight uses the heading space for an amber X and PULL UP. During the automatic pull the words change to AUTO GCAS. Height above the terrain replaces range and closure in front and range on the padlock strip. Both warnings work with hints off. The steady warning and the recovery timing are game choices, described in facts.md.

The hazard in the ninth fight was visible in the flight record. In one dive the jet was still dropping at 401 m/s when the automatic pull began. Matching that pull briefly could hand the jet back while the pilot was trying to roll. On the remote it took over nine separate times and still struck the ground. A longer forecast alone did not help. A harder pull in one trial produced 15 G. Keep the existing pull and give the pilot the stick back once the path at least levels out. The override still wins. Applying the same change to free flight cost an extra crash in the hills test, so the change is confined to dogfights.

For comparison, flew the ninth opponent with eight seeds on keys, pad and remote, at both beginner and regular skill, up to 90 seconds each. In build 532 there were 10 ground impacts and 181 separate recoveries. After the change the same 31 flights needed recovery, once each. No ground impacts and the same seven losses to gunfire. The highest sampled load during recovery or the first picture after fell from 11.85 to 8.32 G. With the forecast enabled the 48 final reports still matched the changed handback alone. Each recovery had an advance warning. These are scripted trials.

Run steep_dive_warns_then_recovers_in_one_pull. The first warning led the takeover by 1.50 seconds on the pad, 1.95 on the remote and 5.23 on keys. The keyboard pilot taps the stick throughout the dive. Releasing the warning at the first safe prediction made it come and go eight times. It now stays on through that pull. The lowest heights were 42, 44 and 46 metres. The unit checks cover a low level pass, the override, the time of engagement and four display sizes with and without lock.

For pictures run first-break with 1366x768 1 keys terrain and 852x393 1 phone terrain lock. Also checked scales metric and lock tunnel. The first scripted pursuit left very little visible outside the instruments due to blackout. The tool now also flies a deliberate dive over the river in daylight. In the forward view the amber warning cleared the mountains and the aircraft arrow, and in padlock the sky filled the view while the attitude indicator and 2285 feet above the ground showed the dive. The range came back on release. Checked all seven free flight pictures. Six were identical and the banked view looked the same.

The ground, gentle, controls, padlock and dogfight tests passed, including the two optional surveys. No ground impacts or collisions in 216 trials against the last three regular opponents. There are still long fights without a decision. The ninth opponent timed out in 13 of the 24 regular trials. The local browser ran silently in Chromium on Metal 3. Checked touch, keyboard, pad, the return from the forward glance, brake release, and phone and laptop pictures in both appearances.

Workspace tests and demo passed. The full lint step stopped on four existing errors in guns-flight. The separate check of guns-app and guns-tools completed with eight warnings in unchanged files. Verified the signed in-place phone update from 532 to 533 and compared the bundled offline page. Left the app closed.

### Know when to ease off and when the stick comes back

The body change in 867946194 takes the stick away for 15 seconds, then allows eight more seconds for vision to recover. The old tunnel warning stayed on while the stick was already released and even while the pilot had no control. Turning off G DIMS YOUR SIGHT during a blackout stopped the recovery clock as well. The new menu regression reproduced the frozen stick on the preceding build. It now verifies that vision clears, the resumed jet rolls and the blackout does not return on switching the effect back on.

With coaching on, UNLOAD now takes the heading position as colour drains during a sustained pull. It clears when the load comes off. BLACKOUT counts down the actual time until the controls work again even with coaching off. A terrain warning retains the X and height above the ground. AUTO GCAS takes the slot during the recovery itself. The flight controls and load model are unchanged. In first_break_needs_no_override the straight pull reached 8.79 G on keys, 8.88 on pad and touch, and 8.89 on the remote after one second.

Run a_brief_release_on_the_warning_keeps_the_pilot_in_control and the optional responding_to_the_load_warning survey. The test pilot waits 0.4 seconds after the warning, then eases off for 1.4 seconds without stopping the roll. The comparison pilot holds on. The game never performs this release for the player.

Against the ninth opponent, eight seeds on each of keys, pad and remote gave 24 pairs per skill, with the effect disabled for six pairs at each skill. Of the 54 with the effect on, 49 blacked out at least once when holding the pull. None did when responding. A separate trial of the same response at the old tunnel threshold still gave two blackouts. With the regular pilot, holding the pull gave four wins and 13 undecided at 90 seconds. Easing off gave 15 wins and five undecided. Neither arm had a collision or ground loss. These are scripted results. The beginner never fired against this opponent in either arm and 21 of the 24 runs easing off were still open at 90 seconds. That pilot only watches the forward 60 degrees each side and waits for 0.9 seconds of continuous aim. The ninth opponent is a poor measure of the first fight.

Run first-break with 852x393 1 phone load lock or 1366x768 1 keys load after the output directory. In the turn at 7.7 G the river and contact were still visible under the warning. The countdown started at 15 and the heading came back while the view was still dark. In the steep dive the ground warning and height stayed clear of the padlock strip. Inspected portrait with portrait safe areas in both views. In the free flight comparison the banked picture looked unchanged and the other six matched. The silent web check ran on Chromium with Metal 3. Checked light and dark at phone and laptop sizes, the power stops, touch lock and forward glance, keyboard return, and pad pause and resume.

Workspace tests and demo passed. Full lint stopped on three existing errors in guns-engine. Checking guns-app and guns-tools separately gave eight warnings in unchanged files. Verified the signed phone update from 533 to 534 in the device app list and compared the bundled offline page with the generated page. Left the app closed.

### Pick out the aircraft inside the corners

Compared the original sight, darker paint with less fading and a larger image of the same moving mesh. At 1,198 m on the opening pass at 852 by 393 the darkest part of the aircraft was 32, 48 and 81 luminance levels below the same sky respectively. At 1,592 m darkening only gained three levels. The view now enlarges the distant fighter, preserving the original paint and a steady centre on the sight. The size falls back to normal on approach or when the pilot zooms in. The daylight glint had covered the fuselage during the crossing. Giving it the same spread as the daytime strobe reduced the brightest spot over the sky from 56 levels to 19 at 647 m. The lights and wing vapour follow the visible mesh. The gun solution and hit volume never change. Free flight and the exterior camera have their ordinary projection.

From core, run guns contact with an output folder and 852x393 1 pass, 1366x768 1 pass and 2556x1179 phone pass. The last uses the phone rendering preset on the development machine. The four crops are from 1,600, 1,200, 900 and 650 m. The other aircraft then crosses out of view. The same pass is drawn with and without the other aircraft, with the same corners, to check that a dark outline survives even when a reflection is bright. Omit pass for the separate valley test with a banked fighter, an eighth of a pixel at a time. The closest sample there is 350 m. The last downhill sample is behind the ground.

At 1,200 m over land the mean peak difference from the background rose from 22 to 35 on the small frame and 44 to 52 on the laptop. The samples at 350 m matched and the hidden fighter at 2,000 m differed by at most one level. These are measurements of one bank and lighting setup. The contact is still small at long range. Inspected the day and night break, crossings, the close crops, the seven free flight comparisons and the touch fight through the next pass. The other aircraft was visible in the gap in the gold ring. The first hit came at 30.0 seconds, the fourth at 30.1 and the next opponent at 36.7. The free flight bank looked the same and the other six pictures matched.

The 100 renderer, six crossing and 13 padlock tests passed. The silent local browser ran on Chromium with Metal 3. Checked light and dark on phone and laptop layouts, touch lock, a forward glance and return, keyboard power and gamepad brake release and resume.

The final opening check passed at all three sizes. Workspace tests and demo passed. Full lint stopped at three existing errors in guns-engine. The separate renderer and tools pass found one warning in unchanged space code. Verified the in-place phone update from 534 to 535, checked the signature and compared the offline page. The flight images came from the development machine. Left the phone app closed.

### Keep the direction pointer clear of the phone controls

On the clear combat display the old pointer followed a ray from the centre of the safe area. That put a level bearing above the centreline on a phone with a bottom inset. In the browser with 59 points clear on either side the left pointer ran through the first digit of airspeed at 852 by 393. At 667 by 350 the gun button covered the altitude unit and the lock button covered closure. The upright picture had the pointer across the altitude itself.

The pointer now follows a bearing from the camera centre out to the available edges. The air data and the pointer use the same contact position. Keep room on either side of the instruments for the pointer, lever and buttons. On an upright phone the instruments go above the controls. No new labels. Run a_pointer_keeps_its_bearing_between_the_thumbs_and_air_data for both sides, diagonal bearings and unequal insets. All 29 sight and combiner tests passed.

### Come back after losing sight of a slow pursuer

The earlier search in 146a7ae04 and the level extension in 92570b2ac left the opening opponent changing direction every few seconds. The slow touch pilot could see him straight ahead for most of a minute without either jet coming within reach. Keep the extension and turn on the original side of the pass for up to 12 seconds. Repeat if necessary. Only the first opponent changes. There is no steering from the actual position of a hidden aircraft. The flight controls, gun and power settings are unchanged.

Compared three searches on each map with eight more pilots on keys, gamepad, remote and touch, the latter both at dry power and advancing the lever after a second. The original gave 46 wins in 80 flights at 90 seconds. A steady turn back across the original break gave 61 but failed the separate Canyon crossing at 19.3 m. Resuming the original break indefinitely gave 57 and passed that crossing at 31 m. The mean longest loss of contact for the opponent fell from 34.9 to 21.3 seconds in Alaska and from 28.5 to 21.1 in Canyon. Six pilots fired by 30 seconds in each comparison. Changing the pull or power before the first turn made some openings much longer. Left that part alone.

Run the_opening_opponent_finds_a_slow_pursuer_again. In this replay the longest loss of contact was 24.6 seconds and the next pass was in range at 71.5 seconds. The lever stayed at full dry power. This measures an opportunity, not a guaranteed hit.

An indefinite turn still let a faster pursuer catch the jet from behind. In the 30 Hz keyboard replay the opponent saw the player again only 46 metres away and the jets collided at 89.8 seconds. Changing just the length of the straight leg from six seconds to zero, three, four and a half or eight always reproduced the collision. Added that case and a second close approach from Canyon to a_pursuer_outside_the_search_turn_has_room_to_pass. The two cases now use the same flight as the menu survey.

With the sweep limited to 12 seconds the closest points in the new tests were 295.6 m and 322.8 m. The original Canyon crossing cleared by 236.6 m. In opening_from_the_menu the same 192 flights at 30, 60 and 120 Hz went from 92 to 150 firing by 90 seconds and from 91 to 145 wins. All 91 previous wins were retained. No collision, ground loss or other defeat. Wins in 48 flights rose from 19 to 30 on keys, 30 to 47 on pad, 11 to 21 on touch at dry power and 31 to 47 on remote. The remaining 47 were undecided at 90 seconds. Only five fired by 30 seconds and 42 by one minute on each build. This helps after a missed pass. The slow opening and the touch disadvantage remain.

Ran guns dogfight with 852x393 1 touch-full and touch, 393x852 1 touch and 1366x768 1 keys. The first hit was at 30 seconds with the lever advanced, 104.4 seconds with the lever at dry power in both orientations and 57.4 seconds on keys. Inspected the pass, sight, hit, result and next opponent. In the free flight pictures six matched and the banked picture looked unchanged. In the browser the direction pointer moved between the controls and the air data. On one upright crossing the G reading moved down past the controls. Added a diagonal test and moved the spare position just above the digital readout. All 29 focused checks passed again.

The signed phone update went from build 535 to 536. Verified the installed version, signature and bundled offline page. The pictures came from the development machine and the phone was left closed.

Inspected the final upright pass through twelve bearings and a second crossing that put G above the speed box. The silent local browser run on Chromium with Metal 3 passed the power stops, brake release, lock, forward glance and return, both scale choices and resume. Checked light and dark at phone and laptop sizes. Workspace tests and demo passed. Full lint stopped at three existing errors in guns-engine. Checking guns-app and guns-tools separately gave eight warnings in unchanged files.

### Give a short trigger press one shot and readable feedback

A picture can arrive before the next flight step. The following picture replaced a tap with a release. The new test first left 480 rounds in the gun. At low frame rates a press and release reported together could instead fire a whole picture's worth. Carry the press to the first flight step. Only a hold continues through the others. Drop any pending press when the hands change, the player leaves the flight or the pilot is out.

The phone and browser now send a completed tap of GUN as a press of the same button as the gamepad gun. A finger still down keeps the existing trigger axis. The other uses of the round button, including the throttle in free flight, keep their previous behaviour. A cancelled touch does nothing. Start the sound on the first round. Leave the count under the load reading for one second after the last round so the player can read it after looking up from the sight.

Ran the three short_trigger tests with the blackout, first break touch and one-hand tests. One tap between steps used one round on both keyboard layouts, pad, remote and touch. Holding for a tenth of a second at 30, 60, 120 and 240 Hz used ten rounds with two sound cues. Releasing, switching to a gamepad or pausing added no round. Checked the sound counters silently. All 29 sight and combiner tests passed.

The first return pass still takes work. With the same beginner on two maps and eight starts per control, 43 of 80 flights had a firing cue on that pass. In 36 it lasted more than three tenths of a second. In the 16 keyboard flights the nose stayed outside the firing cone. Of 16 touch flights at dry power, eight had a cue. With the lever advanced after a second, 13 did. Tried changing when the first opponent eases off, his pull and his speed in 25 comparisons. No consistent improvement across controls. Kept the existing opponent, player controls for the stick and power, gun range and aim assistance.

The old browser input failed the new complete tap test. After the change all 11 tests in test-flight-keys passed. Ran a_complete_gun_tap_between_phone_pictures_fires_once, dogfight_buttons_follow_the_last_finger_and_ignore_cancellations and buttons_are_presses_and_nothing_is_left_held_when_the_app_goes_away through the native phone input. All three passed. Completed the same gesture twice on the local browser build in silent Chromium on Metal 3. The display showed GUN 479, then GUN 478, then cleared. The lever stayed at MIL. Inspected light and dark at 852 by 393 and 1366 by 768, then the hold, release, padlock, forward glance and return. Checked the stick, brake, settings and resume on keys and pad too.

In the four scripted flights checked the sight and the count across the hit, the result and the next pass. The last count remained readable on the upright phone. Six free flight pictures matched and the banked one looked unchanged. In first_break_needs_no_override the straight pulls reached 8.79 to 8.89 G at the one second mark. All 192 opening_from_the_menu results matched the prior build, including 150 first shots and 145 wins by 90 seconds. No collision. The median first shot among the pilots who fired was 63.8 seconds.

Updated the installed phone app from 536 to 537 and verified the installed version, signature and offline page. Left the phone app closed. All captures were on the development machine. Workspace tests and demo passed. Full lint stopped on the same three loops in guns-engine.

### Pull again without starting the turn over

The keyboard started the entire 200 ms ramp on every press. Run a_brief_lift_between_pulls_keeps_the_keyboard_in_the_turn. It repeats 200 ms at full input and 33 ms off without a scripted pilot or an override. At the fourth release the keyboard was at 4.87 G and the pad at 8.07 G. The keys now reach 7.75 G at 30, 60 and 120 Hz. Letting go still commands neutral at once. Only the outer half of travel returns gradually, reaching the middle in at most 100 ms. An opposite input starts fresh. The scripted keyboard pilot measures what his keys delivered, including the gaps. His view of the fight, aim, delays and thresholds are unchanged.

Giving every tap that memory changed a close fight against the roller and the pilot who unloaded on the warning was shot down. Starting short taps from centre kept that pilot alive. A 100 ms pitch tap still moved the nose 0.94 degrees at most and settled at 0.46. A 100 ms roll tap changed bank by 1.26 to 1.27 degrees. Test the 100 ms gap as well. Floating point rounding at half travel had made that gap count differently at different frame rates.

In opening_from_the_menu, starting the first fight 48 times per device, the number of keyboard pilots firing inside 90 seconds rose from 32 to 47, with 47 wins instead of 30. Four fired by 30 seconds, up from none. Among the pilots who did fire, median time to fire went from 65.6 to 65.2 seconds. Pad, remote and touch counts held steady at 47, 48 and 23. No collisions in 192 starts. In a separate comparison across both maps with 32 starts apiece, the first return pass offered a firing cue in 22 of 64 flights, up from two. 63 fired within 90 seconds, up from 50.

Looked through guns dogfight at 1366x768 1 keys and 852x393 1 touch-full. In the keyboard flight the gold circle came up at 28.8 seconds instead of 55.7. The pilot missed that chance and hit later at 75.2 seconds instead of 57.4. The brackets cleared the aircraft through the turn and the count stayed visible through the result. The phone flight hit at 30 seconds and met the next opponent at 36.7. In silent local Chromium on Metal 3, five short pulls at full power raised the nose by 9.4 degrees. The opposite key took the bank from 50.5 degrees right through level to 4.1 left. Inspected phone and laptop sizes in light and dark, the forward glance from padlock and the return to the other aircraft. The flight data moved back to the bar below the contact. All pictures were taken on the development machine.

The original keyboard flight in steep_dive_warns_then_recovers_in_one_pull no longer reached the automatic recovery. Logging the descent showed that continuing to pull cleared the terrain by 1,256 m. Kept that flight in keyboard_pursuit_can_fly_out_of_the_dive_without_help. It warned for 42 frames at 60 Hz and cleared once. To reproduce the emergency in the same turn, release Down at a descent of 275 m/s and leave the roll alone until the automatic pull starts. The warning led that pull by 0.93 seconds. It pulled once, reaching 7.88 G, and cleared by 37 m. Pad and remote still warned 1.50 and 1.95 seconds ahead. The recovery logic and all the checks on the automatic pull are unchanged.

The 29 hand and pilot tests, 14 focused flight tests and 29 sight and dogfight page tests passed. The six matching free flight pictures and the banked pair looked unchanged. Installed the signed update from 537 to 538 on the phone, checked the installed build number and signature and compared the bundled offline page with the generated one. Left the app closed.

The 144 opening records on pad, touch and remote matched the previous build exactly. Workspace tests and the demo passed. Full lint stopped on the same three loops in guns-engine. Checking guns-app and guns-tools separately found eight warnings, all in unchanged files.

### Roll without moving the pitch centre

The menu survey above sends stick positions straight to the game. The pad pilot also uses the throttle, while the touch pilot leaves the lever at dry power. Running the same early turn through the phone exposed a separate problem. At 72 points down and 72 across, the phone moved both centres. Bringing the thumb back across left 29% opposite roll and only 71% of the requested pitch. Back at the original touch point it still rolled and pushed. Both the browser and phone input tests reproduced it.

In a dogfight the first thumb can now reach both stops. Going past a stop moves only that axis, so it responds as soon as the thumb moves back. The camera finger, tilt steering and free flight keep their circular travel. Thrust, stick shaping in the flight controller, the gun and opponents are unchanged. Kept the original 72 point throw. Tried reaching full travel sooner in seven ways. Some helped shorter drags at the cost of spoiling shots with the longer ones.

Run rolling_a_full_pull_keeps_the_other_axis_and_the_centre and a_thumb_stops_the_roll_without_losing_the_pull in the guns-ffi phone tests, plus node --test tools/test-flight-keys.mjs from the root. The first returned to zero on each axis, including after reaching the opposite corner. In the second, after twelve frames at the corner and sixty pulling straight back, roll rate went from 184.3 to minus 0.1 degrees per second at 8.91 G. Returning the finger to the starting point unloaded the jet.

Compared 64 first fights through the phone input code. Use the opening_from_the_menu timing with seeds 8 to 23 on both maps and 60, 30 or 120 Hz by seed modulo three. Start a finger at 238 by 201 on an 852 by 393 sheet. Move by 72 times each of the scripted beginner's stick axes. Use the gun button when the pilot squeezes. Fly once at military power and once with a tap at the top of the lever after a second. Through the old circular stops none got a shot in 90 seconds. The independent stops gave 47 firing cues on the first return pass and 41 pilots fired within 90 seconds, 16 at military power and 25 with the burner. No collisions, closest pass 21.4 m. This measures a particular diagonal gesture. With only 56 points of travel, none of the sixteen shorter circular gestures in a separate Alaska comparison fired in time.

Installed the signed phone update from 538 to 539, verified the version in the installed apps list, checked the signature and compared the bundled offline page with the generated one. Left the app closed. All flight replays and captures were on the development machine.

All 21 phone tests and 13 browser control tests passed. The first automatic browser test ran on a worker without the imported web controls module, so the comparisons ran locally. The initial web patch was 198 bytes over the budget. Sharing touch release handling and tightening the comments left the web folder at 199,779 bytes. Rebuilt locally and tested in silent headless Chromium on Metal 3. In the running page the stick went from full right and back to straight back, then full left and back, then neutral. The lever stayed at MIL. Checked light and dark at phone and laptop sizes. The target stayed clear of the centre of the sight during the bank. Padlock moved the instruments to the foot of the view and they came back on a forward glance. Six free flight pictures matched and the banked pair looked unchanged.

Workspace tests and the demo passed. Full lint stopped on the same three loops in guns-engine. Separate checks of guns-ffi and guns-web reported no warnings in the changed files.

### Projected light and a sight that follows a turn

The earlier HUD put a black edge behind each stroke. The shot circle also assumed the other jet would fly straight for the entire time the round was out. The opponent already allowed for the player's turn.

In pilot view the flight display is a projection of one green source. Use the bracket keys in flight or Settings, More, HUD Light from pause. The arrow keys and a controller adjust the level. The phone has minus and plus targets and the centre resets the setting. Power changes in ten steps and the setting survives a restart. The firing cue brightens and thickens. The chase camera, padlock reference, menu and touch controls keep their usual colours. The functions and the flight layout are for play. The [optics reference](../docs/game/hud-optics.md) describes the measurements, the display compromise and the optical assumptions.

Ran the source and coating survey on a CPU in Colab. Only the Python model and the two public CIE tables travelled. The results matched the locally generated coefficients. For the chosen 545 nm source the model passes 76.86% of daylight and reflects 78.75% of the source. The 2,057 source and filter combinations covered a relative gain of 0.2551 to 1.0746. Compared the compact edge profile with 8,878 independent samples at angles from zero to 45 degrees. Peak error was 2.06 percentage points of coverage and RMS error was 1.05. The reference fits the optical model. It does not measure an aircraft.

The sight now holds the measured change of velocity over the last flight step for the predicted flight of the round. The same motion gives the circle, the cue and the direction used by the existing assistance. The gun, aim assistance angles, hit volumes and opponent are unchanged. Pictures do not measure acceleration. Store the jet samples before judging a win so the arrival of another aircraft clears the old track.

Run the_circle_leads_a_hard_turn_in_either_direction and measure_the_turn_on_steps_and_start_fresh_after_a_win. A round aimed down the tangent missed in all three circular passes and a round aimed at the new solution passed within three metres in each. In one_shot_at_the_turn the first pad pilot on the fifth opponent over Alaska, seed 2, waited beyond 850 m for a cue while the other jet pulled above 6 G. One trigger step, one hit. The first canyon turn also ended in a win on all four devices.

For a separate comparison keep the trigger up for the first 70 seconds at 120 Hz over both maps, with beginner and regular pilots on all four devices, rungs 0, 4 and 8 and seeds 0 to 2. Take the opening fight from the menu and use fight_seeded for the others. At intervals of six steps, keep samples inside 900 m and within 15 degrees of the straight solution with two seconds of recorded flight left. Replay a single round in Sky against those positions, ignoring terrain. Compare each solution with the aircraft at its own intercept time.

In the 144 flights there were 38,133 such samples. The median prediction error fell from 4.04 m to 0.24 m. For 15,130 samples with the target pulling at least 4 G, the median went from 8.37 m to 0.52 m, and the 95th percentile from 18.64 m to 3.35 m. Of 1,220 firing cues in those turns, 139 would have missed from the pilot's actual attitude with assistance. All 1,017 new cues in that subset hit in replay. These are adjacent samples from the same passes. They cannot establish a live hit probability. A sudden change of turn can still defeat the projection.

In opening_from_the_menu on the same seeds, 164 of 192 pilots fired by 90 seconds and 159 won, previously 165 and 162. On keys median time to the first shot fell from 65.2 to 63.2 seconds. Keys, pad and remote each kept their 47 wins. Touch went from 21 to 18. Repeated the 64 phone gestures from the previous entry through the touch adapter. Forty won, previously 41. One fewer at dry power, still 25 with the lever advanced. The first return pass offered 41 cues instead of 47. No collisions. Keep this separate from results on a physical phone.

Looked at the complete 1366x768 keyboard and 852x393 touch-full passes before and after. At 30% the mountains and clouds showed through the numbers and the horizon stroke became faint against haze. At 60% the dark aircraft stayed clear as the bright rim crossed it. At full drive the first digit of the speed was more distinct against cloud. In light and dark phone browser captures, range and closure were the hardest to read against a bright horizon. The phone test tapped both adjustment targets, reset the light and resumed the same flight. The Mac input check held a rolling pull through both bracket taps. The 14 browser input tests, the native header check and all 22 phone tests passed.

Compared the full-screen projection with the pass that only shades occupied 64 by 64 pixel tiles. All seven keyboard frames at 1366 by 768 and all seven touch frames at 852 by 393 matched byte for byte. The six overlay tests include a stroke entirely outside the screen in a partial edge tile. The Metal readback showed the same intensity at the joint and along the line, unchanged adjacent cloud and an opaque control drawn on top.

On the development GPU at 1920 by 1080 the median time per overlay draw including submission was 0.296 ms for the tiled projector and 0.206 ms for the outline in the same run. The earlier full-screen run measured 0.733 ms and 0.284 ms respectively under different load. Each result uses eleven timed batches of sixty draws after warm-up. These figures cover the sample instruments alone. They do not establish the cost of a frame on a television.

The local browser build kept a rolling pull through the brightness changes. Inspected the seven final demo frames. The green marks stayed on the cockpit glass through the bank. The chase and remote views kept white figures. Workspace tests, the demo and the size checks passed. The full lint check still stops on three loops in guns-engine. Separate lint runs for the five affected application, rendering and platform crates reported no warnings in the changed files.

Built Release for the phone. The update helper and a second device query verified the change from build 539 to 540 on the paired phone. The strict signature check and the comparison with the freshly generated offline page passed. Left the app closed. The unsigned Release builds for generic tvOS and macOS both succeeded. The television build has no on-device timing here.

### Hold a turn and read the horizon

The winged circle stays on the velocity vector while it fits. At a display limit it carries an X. The pitch bars have short outer strokes pointing back to the horizon, and the spacing opens up past 60 degrees. See the source and the game-specific limits in docs/game/hud-optics.md. The tests project both ends of every bar in five banks up to inverted, check the slot between the readouts and count the two extra strokes on a limited marker.

On a 72 point stick the axes have separate stops. Rolling through a part pull used to add pitch. Starting each pass at the same speed and moving 54 points sideways while holding 36 points back changed the delivered load from 4.12 G to 4.50 G. Now it goes from 6.06 G to 6.02 G in either direction. At 24 and 45 points back the corresponding figures are 3.24 to 3.20 and 8.09 to 8.04. The full pull still delivers 8.91 G as the roll stops. The tests check all 145 vertical positions and both directions of roll through the phone adapter. The tilt sensor keeps its own response.

In opening_from_the_menu all 144 keyboard, pad and remote records matched the previous build. The 48 touch passes went from 18 wins to 25. More fired overall, 26 against 22, but fewer fired inside 40 seconds, 10 against 14. None collided. In a separate comparison drive the phone adapter at 60 Hz for 90 seconds, using the first pilot on both maps, with and without burner. At 72 points per axis the first 64 runs, seeds 8 through 23, went from 40 wins to 49. Seeds 24 through 39 went from 38 to 47. These are scripted pilots.

For seeds 0 through 7 also try 56 and 64 points per axis and circular throws of 70 and 72 points. Of seven pitch curves tested across those 128 starts and the first 64, the chosen curve had 138 wins and one collision. The pilot pulling through a crossing in burner over Alaska on seed 3 hit the other jet after 74.7 seconds. The other curves had 126 to 131 wins and no collisions. The choice preserves the first quarter of travel for fine aim and reaches a hard turn within a diagonal drag. The opposing pilot and the collision rules were unchanged.

The phone uses native Liquid Glass on supported systems for the flight keys, throttle handle and return button. The browser and the offline apron use a filtered backdrop only inside controls. Increased contrast and reduced transparency use opaque fills. The apron keeps Fly first in the tab order. Walking up to the kart changes the emphasis without reordering the strip. The camera shifts the picture enough to clear the strip on small landscape screens without changing the walk direction. The in-flight projector, touch rectangles and the receiver for a second finger stay separate from the material.

In headless Chromium on Metal, entered the fight, held the gun and brake, toggled padlock, checked both instrument formats, adjusted the light and resumed. A full pull remained full through both stops in roll and released to zero. The buttons were 48 pixels across before and after enabling high contrast. That setting removed the blur and made the background opaque. Checked the iOS overlay separately with the production Swift controls over the same firing-pass image on the phone simulator. The gun went pale and the brake went amber under a hold. With Increase Contrast the circles were solid black with a white outline. This checks the controls over a captured frame. It does not measure frame rate on a phone.

Inspected light and dark captures at 1366 by 768, 852 by 393 with phone insets, 667 by 375, 480 by 270 and 320 by 568 on the development GPU. The button strip initially covered a boot. The revised view cleared it and the close camera left room for the pilot's arms. Tab and Enter reached flight. On the packed offline page the camera switch, kart start, pause, resume and return worked, and the Fly link kept its native destination. In the seven demo frames only the two cockpit views changed. Both kept the projected marks inside the glass. The banked pass showed the ends pointing back to level. Checked the terrain warning and the padlock strip on the same run.

The signed update helper took the paired phone from build 540 to 541. A separate device query confirmed 541, the strict signature check passed, and the offline page matched the regenerated pack byte for byte. Left the game closed on the phone. Both generic Release builds, macOS and tvOS, succeeded without signing. No device frame timings were taken.

### A clear forward view and an editable flight deck

Reproduced the supplied picture at the first second of the scripted flight. It showed large numbers, a runway caption, the controller diagram and two control hints over the scene. The free-flight jet now starts with a clean view. The pilot can still call up the pad with L3 and pause. A profile with few landings gets the same free-flight instruments. An active lesson keeps its prompts.

Rebuilt the combiner and its mounts in the game mesh. The crowned edge, twin posts, recessed fasteners and lower optical bench sit around the usable aperture. The updated cockpit is 22,932 bytes smaller. Regenerating the GLB produces the same bytes. The Blender scene generator packs the game airframe, flight deck and four textures, gives the exterior canopy a reversible clearance adjustment and supplies three cameras. Reopened the packed scene and rendered both the exterior and the mount in Cycles. The supports no longer project through the canopy.

The instruments use a live F-16 photograph and the public display conventions listed in facts.md. Only the hardware reference shows an F-22A. In the opening picture the speed and altitude indices now face in across the flight path. On the banked pass the ladder rotates against stationary tapes. The lower negative pitch strokes are dashed and the horizon crosses the velocity circle's station. The speed and altitude digits remain inside the glass when looking down or across. Bright cloud still reduces the contrast of the additive projection.

Checked the cockpit, practice, combat, shoulder, padlock, crossing, release and instrument views at 1440 by 900 and 852 by 393 on Metal. The combat view deliberately keeps the unobstructed sight and separate padlock strip. The first two demo pictures changed. The next five matched. Checked the keyboard and touch journeys in both appearances with silent headless Chromium. The bundled camera worker processed blank frames. Synthetic head angles moved the view right and down, recentring brought it back, and stopping ended the video track. Also checked a cancelled permission request, leaving the page and loss of tracking. No physical camera was used.

The signed device helper advanced the paired phone from 541 to 542 without uninstalling or launching. A separate device query confirmed build 542. The signature and offline page comparison passed. The public site still lacks the tracking pack. No public deployment.

The Mac Flight preview has a separate bundle identifier and local development signature. Verified the copied app, build number 542, camera usage description and View menu strings without opening a camera. The unsigned TV Release build also succeeded. Compared the cockpit GLB in all three Apple products against the source byte for byte.

The workspace tests and scripted flight passed. All 27 focused instrument, controller and head-pose unit checks and 36 integration checks passed. The full gate still reports the three existing engine loop lints. The app and tools lint report has the same warnings as the preceding build.

### Cloud contrast and camera direction

On white, the old projection ran out of room for green and lost the thinner markings. At 60% on Metal the centre stroke changed from RGB 207,255,215 to 184,255,193 on white. Over dark ground it went from 30,193,71 to 25,192,70. The weakest sample of a one-pixel graduation on white gave green minus red of 40 over eight offsets. The GPU check now covers all ten drive levels. The overlay alone took a median of 0.353 ms per draw at 1920 by 1080 including submission, against 0.306 ms in the earlier run under different load. No claim about total frame time.

Looked at the first two demo frames beside the previous pair. The view through the combiner lost its green wash. In the bank the scales stayed upright and the horizon moved between them. Over the brightest part of the cloud the speed was easier to pick out. The fine strokes can still fade in direct glare. The other five pictures matched. The 14 keyboard and touch fight records also matched. In silent headless Chromium on Metal, held a pull through a change from 60% to 30% to 100% and back. On touch, fired, braked, entered padlock, looked forward, reacquired, changed the light and resumed the same flight. Inspected laptop and phone captures in both appearances.

The earlier direction test fed known angles to the game. Rendered an upright unmirrored face in Blender and fed the images to both detectors. This caught an inverted pitch axis on the Mac. Relative to neutral the Mac now read 15.9 degrees up and 17.3 down for 18 degree nods. A turn to the right moved the view past the right post. Recentre returned to the glass. Looking down exposed the panel, hands and lap. Also checked the blank frame, stop, pending permission cancellation and leaving the page. No camera was opened. Real lighting and latency remain unmeasured. The public site still lacks the tracking model.

The signed update helper advanced the paired phone from 542 to 543 in place and left the app closed. A second device query, strict signature check and byte comparison of the offline page passed. Built both the unsigned TV Release and the locally signed Mac Flight preview. Checked the copied Mac preview's signature, build 543, bundle identifier, camera purpose and executable. The cockpit mesh in each product matched the source. No site deployment.

The workspace tests, scripted flight, seven renderer overlay tests and 33 focused flight display tests passed. Full lint stopped on the three existing loops in guns-engine. Separate application and tools lint warnings and their locations matched the preceding build.

### Project the same flight in Blender

The projector command uses the same demo clock, camera and overlay as fly. It exports only the luminous lines and draws the world behind them separately. The two additional scenes in the packed file share the detailed pilot station. Open Level flight or In the turn in the scene selector. See docs/game/hud-optics.md for the commands and limits.

Reopened the scene in background Blender and checked the six embedded images, independent exterior and both pilot cameras. Reprojected the spline endpoints through each camera at 1920 by 1080. All 848 level and 856 banked endpoints matched the game to within 0.001 pixel. The first Cycles pictures had duplicate digits from a single refractive surface and lost the decimal points on zero-length strokes. A thin transmitting material and end caps along the corresponding rays cleared both faults. Checked the second pair at full size. The banked ladder follows the horizon and the speed and altitude stay upright. The 10 degree label passes close to the nose symbol in this bank. These are two fixed poses. The simulator handles motion.

### Keep the attitude references in a pull

The dive replay exposed two independent failures. With the nose at about 45 degrees and the flight path at 28 the old ladder could be empty, even with most of the glass in view. The limit around the velocity vector now applies to the open view. The framed view admits bars whose directions are on the glass. The crossed velocity marker stays at the boundary. In the bank the 10 degree label used to touch the nose. The label moves along its own bar to clear the reference.

Used the T-38C manual’s F-16 display description linked in docs/game/facts.md for the solid outer elbows in a climb, dashed inner elbows in a dive and the dashed horizon at the edge. The dive bars turn down and out by half their marked angle. The horizon follows world level through a roll. The edge cue has no pitch number. Tested its direction at 73 banks and seven pitches, and checked the projected 50 degree bar in the high incidence case at two sizes. These are public display conventions on the game’s airframe.

The second failure was in the automatic look into a turn. At 6.9 G on the small screen it looked up 23.93 degrees and cropped the bottom row. Limit only the automatic target before the head spring, accounting for the widening field of view. The same picture now looks up 14.49 degrees. Mach, fuel and distance survive. The turn and roll test retained at least 4.4 percent clearance below both lower corners across four fields of view. Held pulls on keyboard and pad still looked up over 20 degrees at the desk. Manual look, camera input, padlock and the chase view keep their travel.

In combat the moving sight and the aircraft can cover two different places on one tape. Tested 1,008 combinations of height, device, direction, display setting, contact and sight position. The digits move with their units and lose the scale pointer while displaced. A height reading on its own can replace a group that no longer fits. Keyboard and touch replay logs matched the previous flights after excluding load time and output paths. Both reached the next fight with the same shots and hits.

Reopened the packed file in background Blender. All eight images were packed. Reprojected 844 level, 858 turning, 1,014 dive and 976 climb spline endpoints through their own cameras. The largest difference was under 0.001 pixel. In the rendered dive the broken horizon is above the winged circle. It moves to the lower edge in the steep climb where the 40 to 55 degree bars are readable. The true horizon still runs through the centre gap at level. The climb and dive are still poses from the new attitude replay. The commands are in docs/game/hud-optics.md.

Inspected the game pictures and the browser build on Metal in light and dark at laptop and phone sizes. Followed a right turn of the head, recentred, looked down at the panel and let the detector lose the face. The image returned to the forward view. Disabling tracking ended the video track. Exercised touch brake and power stops, trigger, lock, release, scales, brightness, reset and resume. The low drive setting is deliberately faint against sunlit clouds.

Ran the native and browser detectors on the same synthetic frames without opening a camera. On an 18 degree nod up and down the native adapter returned 15.9 up and 17.3 down. The web adapter returned 16.8 up and 15.1 down. The web lifecycle checks passed, including cancelling a pending permission request and leaving the page. The public site still returned 404 for the tracking model. No deployment or live webcam latency test.

The project phone helper installed Release build 544 over 543 on the paired phone. Verified the version with another device query, checked the signature and compared the embedded offline page. Did not launch it. The desktop preview is a separate locally signed build 544. Checked its copy, signature, executable, camera purpose and version. The unsigned TV Release built too. All three packages contain the source cockpit mesh.

Workspace tests, the scripted demo, picture checks and quick gate passed. Full lint stopped at the same three range loops in guns-engine as on the starting revision. After removing an unnecessary conversion in the new test, all 39 focused HUD, sight and head pose tests passed. App and tools lint warnings and locations matched the previous build. All 28 controls, gaze and padlock checks passed.

### Bring the framed cockpit into the dogfight

The open HUD remains the starting view. V switches to the cockpit. C and the right stick still give an immediate chase view and return. On the phone, pause and tap View. Pressing the View setting also visits all three seats. The chase toggle, next opponent and a restart preserve the pilot's choice. Padlock temporarily clears the frame for the shoulder view and relative position strip. The final outside shot after losing still takes precedence.

The sight uses the same computed ray in both views. The framed view drops a circle that cannot fit and uses a small steering chevron for a contact outside the optical window. Trying a pass on the phone exposed a missing heading when the contact crossed just above centre. The heading can now use the scale row, while a chevron by itself leaves both tapes in place. A crossing contact has priority over the pointer. A displaced number loses its pointer and graduations together. For a terrain alert the heading gives way. An alert survives looking away from the entire glass.

Checked the optical bounds including the stroke caps while moving the eye at three display sizes. The laptop can use finer lettering. The phone keeps its size. The scripted opening fights matched the original replays at every saved instant, including the first solution, first hit and next opponent. The keyboard pilot won once with 39 shots and four hits. The touch pilot won twice with 84 shots and seven hits. The two views also returned the same aircraft state and shot count on each of 600 frames. Dimming, switching seats and locking and releasing worked with both one-handed layouts and the standard keyboard.

Inspected the game and the browser on Metal at laptop and phone sizes in both appearances. On the phone layout, changed view, turned scales on and off, dimmed and reset, then resumed with the same throttle. In the browser dogfight a synthetic camera turned right, recentred, looked down at the panel and lost the face. The worker returned to neutral and stopped the track. No physical camera was used.

The packed Blender model now has seven scenes. The last two pair the computed HUD with an outside plate from the first pass and the first lead solution. Reopened the file, checked all ten packed images and rendered all six pilot views. Projected 5,578 curve endpoints back to their respective cameras. The maximum difference from the flight tool was below 0.001 pixel. This compares the exports with the game, not a real aircraft.

Both the native camera adapter and the browser detector returned the expected signs for all four changes of head direction. The browser also stopped capture on cancellation and page exit. The Apple builds succeeded. The phone helper installed release 545 over 544 and a separate device query confirmed 545. Verified the signature and embedded page. The cockpit model matched the source in all three bundles.

The first full run caught the missing key in the C interface test. Added V to the cross-language flag comparison and reran it. The workspace tests, picture check, quick gate and scripted demo passed. The full lint check stopped at the same three range loops in guns-engine as in the starting build. The app and tools lint reports match their previous baseline.

### Keep the panel clear when the outside view gets cheaper

The first attempt removed the cockpit from the light meter. That exposed bright ground behind the panel and darkened the whole view. Leaving the panel in the scene and shading its opaque surfaces again in the enlargement pass restored the sky. The two passes share the exposure, glare, film and vision functions. The HUD projection still comes after the scene. The extra pass requires a loaded F-22 cockpit and ordinary enlargement. It does not run for the open view, chase, padlock, split screens or temporal scaling.

A downward glance showed the keypad covering the bank pointer. In the forward view it also covered the last digit of the speed repeater. Repositioned the attitude dial and gave the upper displays outboard columns with the units below. In the final forward shot I could read 437 and 11812, with KT and FT underneath. The HUD rounded altitude to 11810. The keypad now stays in focus when looking down, and the row of white switches above it remains distinct. The phone forward view sees less of the panel. It retains the speed and altitude on the glass.

With the same eye at 1600 by 900 and half-size scenery, compared the horizontal changes in the green channel in a 260 by 120 patch across the keypad with a native render. Mean absolute error dropped from 4.24 to 0.30 on the eight-bit scale. At 60 and 75 percent it was 0.28 and 0.23. In the outside patch the mean of the colour channels changed from 155.27 to 155.30. No display stayed lit in blackout. The largest difference from the open blackout was one level. In split view the left pilot could still see the panel while the right half stayed black. The first two demo pictures changed and the five outside and menu pictures matched.

Timed the cockpit at the 0.60 setting on M5 Metal with other jobs active, three seconds each, previous build then two new runs then the previous build again. Median frame times in order were 11.51, 14.52, 13.12 and 15.91 ms. The corresponding 95th percentiles were 31.33, 21.20, 24.60 and 21.15 ms. The new median GPU times were 14.37 and 14.58 ms against 13.26 and 11.17 ms. The extra geometry and shading cost time. Neither revision met the frame time budget under this load. These measurements do not establish performance on a phone or a TV.

The Blender pilot scenes now have the exact instrument sheet from the same replay instant as each HUD. Both paths use the same shader and screen rectangles. The sheet contains the light of the six screens before the cockpit lighting and camera response. The new Instrument check scene uses a downward head pose. In the game and the Blender view I could read 448 knots and 11814 feet with 226 true on the compass. The values belong to the saved pose. The central screen is the game's attitude instrument, not a claim about operational display software.

Reopened all eight scenes. The exterior uses the level pages and the seven pilot scenes have their own materials on the same six meshes. Checked the 18 packed images, the mesh locations and each sheet name. All 5880 HUD endpoints projected to within 0.001 pixel of the flight tool. The down view retains only the bottom of the HUD. The vertical field, brightness and limits are described in docs/game/hud-optics.md.

The quick gate, workspace tests, pictures and scripted demo passed. The full lint run stopped on the three existing loops in guns-engine. The renderer and tools lint reported only the existing views loop in space.rs.

Inspected the final browser flight and touch captures on Metal at phone and laptop sizes in light and dark. Checked seat changes, lock, release, throttle, brake, trigger, dim, reset and resume. The keyboard and touch journeys passed. Ran the packed page from its local preview launcher with a synthetic input track. The right turn cleared the cockpit frame, recentring brought the glass back, the nod exposed the panel and the blank frame returned the view to neutral. Stopping ended the video track. The detector, controller and worker matched the files used for the four direction and lifecycle checks. The Mac adapter passed the same poses. No live webcam test. The public model URL still returned 404. Nothing was published.

All 42 focused application tests passed. The project phone helper installed the signed version 546 over 545. Requeried the paired phone, verified the signature and checked the embedded page against a fresh export. Left the app closed. Built the unsigned TV release and the locally signed Mac preview. Verified the copied Mac executable, signature, camera purpose and version. The cockpit model matched the source in all three products. No frame timing on either mobile or TV hardware.

### Keep level in view through a firing pass

In the keyboard replay at 29.0 seconds, the old sight showed a small 10 degree bar on the right. The centre of the horizon was outside the central window even though a long stretch of level crossed the left side. The new projection intersects the entire line of level with the window, leaves the angular gap at the track and cuts out room for the contact, the sight and the velocity marker. Only a clear stroke longer than the aiming radius counts during a firing pass. If none fits the ladder can keep one numbered bar. The velocity marker can now travel between the side readings when the lower middle of the instrument is free.

At 1440 by 900 and 852 by 393, swept pitch from −20 to 20 degrees and bank from −180 to 180. Independently sampled rays at zero elevation. Of the 112 views where the centre was out of the test window but a clear run of level remained, the old display missed 104 and the new one missed none. Checked both ends of each qualifying stroke in world space. The open sight retained its angular span and gap through a roll and across north. The velocity check covers a clear window, gear in transit, low ammunition and a vector below the glass. All 45 focused cases passed.

Compared the same keyboard pass with and without the frame. Both finished with 39 rounds, four hits and one win at 80.6 seconds. Touch with throttle advanced finished with 84 rounds, seven hits and two wins at 43.8 seconds. With the lever untouched the scripted pilot saw a brief shot but never fired in 120 seconds. The times, rounds and hits matched at each saved point before and after the display change. In both cockpit sizes I could follow the solid line up the left side in the turn. The aiming circle and the aircraft stayed clear of the line. In the demo only the turn picture changed.

Reopened the packed Blender file. All 5806 projected line endpoints across the seven pilot scenes matched their game positions to within 0.001 pixel. Checked the six instrument materials per view and all 18 packed images. Inspected the cockpit and exterior renders.

Timed four three-second cockpit runs at the 0.60 setting on M5 Metal alongside other builds. Median frame times were 13.23 ms before, 11.56 and 14.30 ms after, then 13.52 ms before. The 95th percentiles were 17.89, 31.43, 36.39 and 26.53 ms. The longer frames still miss the budget under load. This does not establish a change in throughput.

The quick gate, workspace tests, picture check and demo passed. The full lint stage stopped at the same three range loops in guns-engine as before. The separate application and tools check found no warning in the changed code.

Inspected the silent browser renders in light and dark at laptop and phone sizes on Metal. Exercised keyboard and touch view switches, dim and reset, throttle, brake, trigger, padlock and return. Ran the copied local web launcher. The model accepted byte ranges and the server kept files outside the web folder private. With a synthetic video stream, a right turn took the view past the frame, recentring returned the glass, a nod showed the instruments and face loss restored neutral. Stopping ended the track. Verified that the preview contains the same camera worker, controller and detector as the build. The public model still returned 404. Nothing was published.

Both native and browser camera adapters passed the four direction checks with synthetic poses. Checked cancellation while permission was pending, stop and page exit on the browser. No live webcam was used. The project helper installed the signed phone release over build 546. A separate query returned 1.0.0 build 547. Verified the app signature and the embedded page against a fresh export. Left the app closed. Built the TV release and a locally signed Mac preview, checked the copied executable and camera purpose, and compared the cockpit asset with the source in all three products. No on-device flight or TV timing claim.

### Read the speed loss and reverse the throttle at a stop

The first touch pilot in the comparison keeps military power unless given a second thumb. The keyboard pilot works the throttle. At 3.8 seconds the dry touch pass showed 387 knots and 8.8 G. At 12 seconds it showed 244 knots and 3.7 G. The same touch inputs at military power still went 120 seconds without a shot. Adding full burner at one second still gave seven hits and two wins at 43.8 seconds. The keyboard replay still gave four hits and a win at 80.6 seconds. All events in the three pairs match build 547. No change to power selection, lift, the opponent or the firing solution.

The open display and padlock already showed speed change. The framed cockpit had lost it. In that cockpit the prediction now starts at the point of the calibrated airspeed index. The scale moves 12.5 display units per ten knots or ten km/h. This is a different spacing from the open view. A short arrow shows the change with scales off. The full line gives way to the aircraft and the moving sight and goes away if the index moves aside or the eye cannot see the whole reading. The six second prediction is a game aid described in docs/game/hud-optics.md.

On the phone and browser a thumb that kept going after the lever reached either stop had to cover the extra distance coming back. With the thumb 36 points above the top and moving down a quarter of the 168 point rail, the old phone input gave 96.4 percent instead of 75. The short browser fixture gave 100 percent. Discard only the overshoot beyond the rail when the handle is at that stop. Keep a drag from elsewhere on the rail relative to its original grab point. A lift can still carry the last movement.

In the phone test the first pilot reads the line length and the pointer from projected strokes. The old build never showed a sustained loss. In the new flight the pilot reads a projected loss over 60 knots for 54 successive pictures, taps the top of the rail at 3.03 seconds and scores the first hit at 30.80 seconds. The game never makes this power change itself. This is one scripted flight on the development machine.

Inspected the phone and laptop passes with and without scales. At 387 knots the line runs down to the bottom of the speed graduations. At 244 knots the shorter prediction sits beside the index. I could see the sight through the bank with no new words over the view. Reopened the Blender file and checked all 5810 line endpoints in seven pilot views to within 0.001 pixel of the flight renderer. Inspected all eight renders and checked the packed instrument sheets.

Added a separate Blender check for the user's question of whether the marks fit the glass. Matching the exported coordinates alone cannot detect a support in the way. Cast 217701 rays along the 2905 strokes and their edges from the actual camera in the seven scenes. Every sample hit the pane and missed the mount. Shifted the support into the line of sight and then moved the glass away in separate in-memory copies. The check rejected both on the first view.

All 46 focused display and sight cases, two trend checks, 25 phone journeys and 15 browser input cases passed. Inspected laptop and phone views in light and dark on Metal. Reversing a quarter of the travel after overshooting returned exactly three quarters and one quarter power while steering, in both the browser and the native input tests. Checked the copied local browser preview with keyboard, touch, dimmer and padlock. The synthetic camera turned right, returned to centre and looked down. Both camera adapters passed the direction checks. The browser released the stream on stop, loss returned to neutral, and cancelling a pending permission request or leaving the page also worked. No live webcam was used and no site was published.

The project helper installed the signed phone release over 547. A separate query returned version 1.0.0 build 548. Verified the signature and compared the embedded offline page with a fresh export. Left the app closed. Both the Mac and TV releases built. Verified the locally signed Mac copy, camera purpose and binary, and compared the cockpit model in all three products with the source. No physical flight or TV performance measurement.

The quick checks, workspace tests, demo and picture check passed. Inspected the seven demo views. Six were identical. In the turn 393 of 518400 pixels differed with a maximum change of five levels per channel. The rising solid bars stayed clear of the airspeed index. The full lint check stopped at the same three range loops in guns-engine as before. Separate checks of the application and phone interface found no new warning. The public tracking model still returned 404.

### Keep the scales on the same rays during a pull

The packed file matched the game to less than a thousandth of a pixel, but both put the indices at the wrong angle as the pilot moved. Recovered the five sides of each air data outline in aircraft coordinates from the six forward Blender views. The airspeed tip ranged over 6.203841 degrees vertically between the dive and the tracking pass. A single pitch interval is five degrees. Every stroke still fitted the pane, so the old check passed.

In free flight and a framed fight, the scales, letters, steering and warnings now have fixed directions relative to the aircraft. Rotation projects each end of every stroke. The nearby glass limits visibility. The horizon, velocity and aiming solution already have their own rays. Map only the available space around them. A camera zoom used to change the height of a pointer corner by 5.109 milliradians on the test display. Size the stencil for the screen at the usual field of view. The ray spacing and centre are game choices documented in docs/game/hud-optics.md.

In the first attempt the bottom of the airspeed scale reached a support as the pilot sank in the seat. The mesh check reported the obstruction in the climb and the phone picture lost the range during the break. The pilot now braces while looking forward, keeping a third of the vertical movement and all of the nod, side travel and tilt. At the side window the original motion returns. The pilot still controls all view angles. No change to the aircraft model, load, power or opponent.

The old path test required a physical stroke narrower than a pixel. The renderer always uses one pixel at lower intensity below that limit. Keep the position, clearance and crossing checks and require the exact width and intensity on both sides of the limit. The simulated touch pilot now measures the tip chamfer perpendicular to the sloping speed line. A separate test reads the five joined edges of each pointer. It projects the tip and corner back into aircraft axes across forward and offset views, with changes of roll, pitch, zoom, display and eye position.

The tip and corner test now measures a maximum displacement of 0.000272 milliradians in 54 views. No missing horizon segments in the 112 qualifying banked passes. All 53 focused camera and flight display cases, eight renderer checks, 15 padlock cases, 25 phone journeys, two trend cases and 15 browser input checks passed. The pilot reading the speed loss through touch still tapped for burner at 3.03 seconds and made the first hit at 30.80. The event logs for the keyboard and both touch replays matched the previous revision.

The packed Blender file and game now agree on all 5750 stroke endpoints to within 0.001 pixel. The six forward scenes gave maximum angular spreads of 0.000022 degrees at the speed tip and 0.000018 degrees at the altitude tip. The new angular check rejected the previous file. All 202635 ray samples from the seven pilot poses hit glass and cleared the metal. A displaced support and a missing pane each failed in separate negative checks. Inspected the eight renders, the two recovery passes and the phone and laptop views. In the 8.8 G phone picture the lower readings clear both shoulders of the mount. In the demo only the two forward cockpit pictures changed. The five external, paused and remote pictures matched.

The quick checks, workspace tests, demo and picture check passed. The full lint output still reports the same three loops in guns-engine. Separate application and phone lint warnings match build 548.

Exercised the browser preview on Metal with sound clamped to zero. Inspected both appearances at phone and laptop widths. Checked both directions of turn, padlock and release, digital and scaled cockpit views, brightness changes under stick input, trigger, brake and throttle reversals. The copied local browser launcher passed the byte range and file isolation checks. The game files and detector matched the build. Turning past the frame, recentring, looking down and losing the face worked with the synthetic stream. Both camera adapters passed the direction checks. The browser stopped the track, cancelled a pending request and released it on page exit. The public model still returned 404. No live camera was used and nothing was published.

Built the TV release and checked the Mac preview’s camera purpose, local signature and copied executable. The project helper installed the signed phone update over 548. A separate query reported 1.0.0 build 549. Verified the signature and compared the embedded page with the new export. The cockpit mesh in each of the three native builds matched the source. Left the phone app closed. No on-device flying or TV performance claim.

The renderer lint run passed with the existing loop warning in space.rs at line 678.

### Stay locked through a firing pass

The locked view hid the whole sight even when looking ahead. In the opening fight the scripted pilots on keys, pad, remote and touch all had zero projected strokes at the first opportunity and the first hit. They could use data the player could not see.

Keep the tracking camera, brackets and relative position strip. After the merge, show the same projected ring as in the cockpit only when the contact and the whole ring fit the forward combiner. Both must clear the strip and the sides reserved for the hands. The brackets make room for the ring and clear when it is centred. The display does not put the fixed cross, tapes, ladder or a second range on the tracking view. Use the same HUD light control. These are choices for the game.

Run `target/quick/guns dogfight target/lock 1704x786 phone touch-full cockpit scales lock` from core. Repeat at 1440x900 detail 1 with keys, pad and remote. The switch taps the normal lock control half a second into the fight. All four showed the circle at the first opportunity and hit. None showed one during the initial approach, the pass, the turn away, the result or the next merge. The shots, hits, wins and times at the recorded events matched the previous runs on each device. Inspected the four firing views and the touch hit. Where the rim crossed a wing it had a gap. The aircraft was visible through that gap, with the other corners still showing.

In a second test only the rendered ring could cause the pilot to press the trigger. It had to stay bright for seven pictures at 60 Hz. From both choices of pilot view the eye spent 267 frames looking aft with no ring. The trigger went down at 29.47 seconds and the first hit came at 30.12. The stick still came from the scripted pilot. The test measures the cue and the control path, not a person's reaction time.

Add `clip=25` to the touch replay at 1440x810 detail 1 for six seconds at 30 pictures a second. Checked the 180-frame clip after encoding. The broken circle approached from below, crossed to the upper left, brightened in range and cleared when the fight ended. Compared all 32 stills before and after. Only the closing view, first opportunity and first hit changed on each control, with all differences local to the ring and brackets. In the free flight demo the banked picture changed by at most six levels in a colour channel. Two separate renders of the starting revision differed by six and two of the new one by eight. The other six views were identical before and after.

The workspace tests, demo and pictures passed. The full lint run still stops at the same three loops in guns-engine. The application, tools and phone lint run found only the eight existing application warnings. Checked 59 focused display, view and head tests, 15 padlock cases, the three flight cases, 25 phone journeys and 15 browser input tests. Inspected both appearances at laptop and phone sizes in silent Chromium on Metal. The local browser and native camera checks used synthetic input. The public model still returned 404. Nothing was published.

Built the TV release for a generic destination and checked the local Mac preview signature and camera purpose. The phone helper installed the signed update from 549 to 550. A separate device query confirmed 1.0.0 build 550. Verified the signed build and offline page and matched the cockpit model on all three native builds. No phone launch, live webcam or TV hardware test.

### Recentring while a laptop camera picture is being processed

A turn sent for processing before the pilot pressed the centre key could return afterwards and become straight ahead. Both laptop adapters now reject samples started before the reset and those that spend at least a quarter second in processing and delivery. This uses the same interval as the existing return towards the nose on loss of tracking. The browser checks the video callback time. The Mac checks the start of the capture callback using system uptime. Neither measures the sensor delay.

The delayed-result browser test failed against the starting adapter and passed after the change. The Swift angle check also covers the reset, timeout boundary and recovery. Ran both detectors with the four synthetic movements. Checked camera cancellation, stop, page exit and the locally packaged page in silent headless Chromium. Inspected the light and dark cockpit, the right turn, recentring and loss. The local Mac release built and passed signature verification. No physical camera test, phone change or publication.

### Smooth out the browser camera cadence

A fixed 33 ms wait after each accepted picture skipped nearly every second picture when the browser delivered a 30 Hz stream alternately on time and four milliseconds late. The browser now keeps a rolling deadline, allowing twelve milliseconds of timing variation before restarting the cadence. It keeps one picture in flight and never queues work to catch up. The actual callback timestamp still controls recentering and rejection of stale results.

Ran the delayed tracking test with synthetic callbacks for four seconds per rate. At 30 Hz the old code accepted 61 out of 120. The new code accepted 120. It accepted all 96 at 24 Hz and 120 each at 60 and 120 Hz. The fake worker checked that it had no second picture while busy. This measures scheduling with an available detector, not physical webcam speed. Checked both appearances, looking right, recentring and dropout in the silent local browser with the bundled detector and synthetic input. Direction, cancellation and stop checks passed. No public update or native code change.

### Changing windows with a gamepad

The browser released keys and fingers on blur but kept reading the pads. A button meant for another window could reach the pause menu. Keep each connected pad in its own place and send neutral controls while the page lacks focus. After returning, each pad must release its buttons and triggers and centre its sticks once. Allow a little drift. This also applies when the browser draws no picture at all between leaving and coming back.

The two-pad test failed on the old code. All 16 browser control tests passed after the change. Checked that one player can start again while another still holds the trigger, that a press in the background stays quiet and that a fresh press works. The pads were simulated.

Checked the local package with silent headless Chromium on Metal. At laptop size the keyboard flight saved the dimmer, pitched up and reversed a right bank. At phone size touch changed view, adjusted and reset brightness and resumed the same flight. Inspected both appearances at both sizes. The bundled camera detector followed synthetic poses, reset and stopped. No physical camera test or publication.

### Thin moving graduations in daylight

In the small open view the fine marks against the horizon became faint as they slid between rows of pixels. The screen correction in hud-optics.md lifts partial coverage most at an even split. It has no effect at drive settings one through three or on lines at least 2.5 pixels wide. No extra draw, scene read or dark surround.

Ran the ignored HUD light check before and after on Metal. At six tenths drive, across eight offsets the weakest green minus red value on white rose from 40 to 56, with a new maximum of 66. The five-pixel line had identical centre values at all ten settings over dark ground and white cloud. The gaps stayed white. Colour separation is one measure, and a bright horizon still makes the marks harder to read.

Compared dogfight at 852x393 detail 1 touch-full and 1440x900 detail 1 keys cockpit scales with hud=6. The recorded flight values and results matched in both. Compared the cockpit, turn and firing views. The two projected views in the demo changed and the other five were identical. The GPU check, workspace tests, demo, 16 browser input cases, 25 phone cases, 15 padlock cases, three flight tests and 59 display and camera tests passed. Full lint still failed in unchanged flight code. The separate tools, app and phone lint run completed with the existing app warnings.

Inspected both appearances at laptop and phone sizes in silent Chromium on Metal. Checked keyboard, touch, free flight and synthetic tracking, including recentring and loss. Built the generic TV release and signed local Mac preview. The phone helper verified the update from 550 to 551 and the offline bundle. No live camera, TV hardware or on-device flight test. No publication.

### Returning from a lost camera track

One stray reading after a gap turned the camera 88.5 degrees in three pictures at 60 Hz. In the same cockpit test it now held straight ahead, then moved nine degrees in the first picture of the confirmed turn. The turn continued past 145 degrees and the view came back to the nose after loss. Checked agreement, stale samples, the retained centre and the initial rate at 30, 60 and 120 Hz.

On the Mac the previous timing rule accepted 61 of 120 synthetic samples in four seconds at 30 Hz with alternating four millisecond delays. The rolling deadline accepted all 120. It accepted 96 at 24 Hz and 120 each at 60 and 120 Hz. Checked all four synthetic directions in Vision. The padlock and camera tests passed. Under load the first browser check timed out waiting for nine samples and five brief pulls moved the nose only two degrees. Follow up in the flight controls pass.

### Through the sight and over the shoulder

The forward projector was already about 30 degrees wide, but the desk view was 78 degrees vertically. See hud-optics.md for the eye point and screen calculation. Start at 42 degrees vertically on the desk and 39 on the phone or TV in the framed F-22 cockpit. Widen the whole picture when the pilot looks out, keeping small aiming corrections at the same magnification. Preserve saved widths and add narrower choices. Restore automatic scanning at the normal setting. The chase view, open HUD and padlock retain their separate roles. Two phone tests caught the camera lesson putting words outside the safe area. Keeping the lesson's own wide view fixed both.

On keys, pad and touch, flew two identical jets, with only one pilot looking away. Compared the player state every picture. Both reached 8.9 G during the scan. The view moved 133.4 degrees off the nose, opened to 78 or 66 degrees and came home. The projected strokes occupied 40.6% of the width at 1920 by 1080 and 36.6% at 1704 by 786, then 40.1% and 36.2% on return. In the recorded opening break the pilot looked right at 1.5 seconds, saw the tail and returned within 1.4 degrees of forward by three seconds. Reproduce with `target/quick/guns dogfight target/scan 1280x720 1 keys cockpit scales scan clip=0`. The separate unmodified keyboard and touch flights matched the previous outcomes and event times.

A tap between pictures was dropped. Keep the arrow until a flight step can use it. An active axis takes priority. Tested single arrows and a rolling pull against a one-picture hold at 30 Hz. The 100 ms corrections still agree at 30, 60 and 120 Hz. The touch card explains the second drag. In silent Chromium on Metal five brief pulls took pitch from 0.33 to 8.80 degrees. Checked both appearances and both screen sizes, manual views, camera loss, recovery, stop and recentring with synthetic poses.

All workspace tests, demo and picture checks passed. The cockpit and turn changed and the other five pictures matched. The full lint run still stops at three existing engine errors. The separate application, phone and tools lint run finished. Reopened the Blender file and checked 316530 rays in seven pilot views. The angular spread at either index stayed below 0.000021 degrees. Built the generic TV release and local signed Mac preview. The phone helper installed and verified the signed update from 551 to 552. Checked the offline page and read the installed build separately. No on-device flight, TV hardware test, physical webcam or publication.

### Look around without a camera

In the laptop cockpit drag on the view and keep the button down to hold it. Release to return. Both shells send the same neutral and offsets through the head turn curve. This leaves the flight axes alone and keeps the priority of padlock and manual look. The camera takes over on activation. The existing phone drag stays separate.

In silent Chromium on Metal, dragged 342 pixels across a 1366 pixel window. The held right pose stayed at 0.338 radians while the jet rolled from level to 26.45 degrees on keys. The view showed the side rail and mountains, then the seat and rear quarter on a further drag, then the banked horizon through the forward sight on release. Checked light and dark laptop and phone pictures. The phone switched to the cockpit, dimmed, reset and resumed with the same power. All 18 input and tracking checks passed, as did workspace tests and the demo. The same three engine lints stopped the full check. Built and verified the signed Mac preview. No physical camera or Mac pointer test, phone install or publication in this pass.

The first synthetic camera flight sent right angles again after loss, but the picture showed the nose and the detector was searching again. In a repeat with timestamps all four pictures taken at least 600 ms apart showed the right side and the tracker stayed active. Observed intervals between samples reached 200 ms. Recovery can still be intermittent under load.

### Look through the circuit

A pilot without a tracker can choose a reference from pause or use Shift-T or controller B. Keep tower calls on T. The view follows the procedure from the pilot eye and releases for flare, touchdown or go-around. In the first capture the camera stared at the rear seat during the break. It now looks into the turn until the aim point clears the shoulder. The strip keeps showing the actual bearing. Other references include the active low route point, fair, photographer and formation partner.

Compared locked and unlocked trainer flights on keyboard and pad. Aircraft state matched and all 9,363 sampled downwind, base and final frames stayed within five degrees of the aim point. Inspected 18 frames from the break through the next circuit. Touchdown was two metres off centreline. Checked the pause action and downwind view in silent Chromium on Metal at 852 × 393 and 1366 × 768 in light and dark. All 40 focused flight tests and 19 input and tracking checks passed.

The browser can transfer a video frame directly and falls back to a bitmap. Reject stale copies before sending. Measured median times were similar for the two paths. Stable turns have an extra 100 ms of grace for observed gaps up to 286 ms. Changes of direction after a gap still need confirmation.

The packaged web flight timed out waiting for synthetic camera input once. The repeat showed the right window, instruments, return after loss and clean camera shutdown. No physical webcam test. Workspace tests and demo passed. Three existing guns-engine lint errors remain. Built tvOS and verified the signed Mac preview 560. Verified signed phone build 559 offline only. The device was unreachable. No publication.

### Come back through the wing

The first cockpit pass changed the scale by a factor of 2.1096 in a single picture. Limit the ratio of successive image sizes using elapsed time, once per picture, and keep the same projection for the world and the sight. The limit gives the lens back to ordinary scan when the lock and its return finish. Maximum ratios in a ten second pass with lock, nose check, reacquisition and release were 1.1237 at 30 Hz, 1.0601 at 60 and 1.0296 at 120. Checked cockpit, phone, narrow fixed width and open HUD.

The first sweep showed the headrest abruptly filling the centre at frame 390. With the cockpit held clear until the view crosses the wing, frames 390 through 403 keep the other aircraft in sight. The side rail is back at 413 and the glass at 426. Vertical field was 42 degrees before the lock and again at 440. Six standard pictures were identical. I could see no change to the bank or glass on the seventh.

Shift can come up before T during a held glance. The closed lesson uses Space to call, so tested the chord with a waiting tower in the landing lesson. Plain T left the lock intact. In silent Chromium on Metal, touch lock, looking ahead and reacquisition kept power at half. Checked the light and dark phone and laptop views, changed the HUD light and reset it. Scoped lint checks completed with warnings outside the changed files.

Workspace tests and demo passed. The full lint run stopped on three existing engine errors. Built tvOS and verified signed Mac preview 561. The phone reconnected. Installed build 553 and checked the device listing and bundled offline page. No physical phone flight or publication.

### Sight line and side bar

Moved the braced eye back 80 mm and kept the same lens. The crown is back in frame. Looking down shows the keypad above the three screens. The projector has a curved housing, a closed back and inset supports. Rebuilt the mesh twice and compared bytes. These dimensions are estimates from photographs.

At 1280 by 720 with a 42 degree vertical field the level nose gives rows 278, 360 and 442 for plus five, zero and minus five. At 1.9 degrees nose up they are 309, 391 and 473. Corrected the air data pointer bias. The first turn hid the five digit altitude. Reserved the outside edge for head movement and checked the complete 11810 and 10860 boxes in the turn. The two cockpit pictures changed. Five other standard pictures stayed identical.

At lock the left column clears the throttle. On base the tower waits for confirmed gear extension and final shows vertical speed. Checked the release at flare and the return through the wing. The circuit and padlock suites passed 25 tests. The workspace tests and demo passed before the last bezel adjustment. All 55 focused tests passed with the adjustment. The full lint check still reports three engine errors. Built TV and verified the signature on Mac preview 562.

Silent Chromium on Metal passed touch lock, nose check, reacquisition, light adjustment and the circuit call. Inspected phone and laptop in both appearances. Verified signed phone build 563 offline. The last device reading was 553 and the connection was unavailable on retry. No publication.

### Light on the sight and a flight control check

Kept the Raptor panel with its existing airframe and handling. The mount had sampled a single point in a deep recess. Gave the exposed faces painted surface patches, bevelled the supports and corrected the winding on the curved housing. An early turn showed bright speckles all along the inside faces. A uniform finish on the narrow returns removed them in the same bank. The model rebuilds byte for byte. The mesh generator checks triangle orientation and texture area. Five of seven standard pictures stayed identical.

The lower page now shows neutral marks, end stops and four independently moving bars. Checked the symmetric brake mix with a differential roll input and the gear and ground exceptions. The deck check retained keypad edges at half resolution and stayed dark through blackout. Passed 55 HUD, 24 gaze and lock, and eight cockpit and pose tests. Workspace tests and demo passed. Three existing engine lint errors remain. Checked the final model at the normal and banked views, the instrument glance and the gun sight. Checked light and dark phone and laptop sizes, touch lock and approach in silent Chromium.

Built TV and verified Mac preview 566. A device timeout interrupted installation after the phone build. Rechecked the old version, signature and bundled content before resuming. Installed and verified phone build 554. No physical flight or publication.

### Read the same heading on final

The compass previously indicated true heading. Matched the HUD and side bar on magnetic heading. Checked 328 on final and 335 in the flare. On the two displaced approaches the course bar moved to x 190 and 321 and the glide diamond to y 294 and 117.5. Both cleared at flare. The remote diagram used to sit on the runway. Checked the lower right position and both speed directions. Six standard pictures stayed identical and the turning view still reads clearly.

Passed nine pose, 55 HUD, 31 gaze and circuit, seven remote and caption, two runway and 19 browser input and delay tests. Passed the five synthetic poses, neutral and stop in silent Chrome on Metal. Checked light and dark at phone and laptop sizes, lock and approach. Built TV and verified signed Mac preview 569.

### Swift cockpit from the front seat

Traced the looking-back view in a locked base turn. The far canopy bow drew through the instructor's helmet. Gave them the same depth range. Built a separate inner lining from the bow sections, with seals, posts, sill reinforcement, latches, a strapped pad and instrument bezels. Checked triangle winding and clearance. The training card reads the same three figures as the lesson. Checked it in two fifteen-degree inspection views, then checked the panel in shadow and sunlight in the ordinary view. The Swift also gets the display resolution pass when the outside view runs smaller.

Moved the bank and spacing figures to the circuit diagram. The first phone picture showed the caption touching the diagram. Shifted the diagram down and checked break, downwind, base and final in silent Chrome on Metal at phone and laptop sizes in both appearances. The base call cleared the diagram and the middle of the turn stayed clear. Checked the side strip, runway tracking and release in flare. The standard turning comparison retained the same visible framing. The other six stayed identical.

Workspace tests and demo passed. Fourteen model tests, six deck and pose tests and both runway input tests passed. Model lint clean. Workspace lint stops in the engine on three pre-existing errors. Verified signed Mac preview 572, built TV, installed and verified phone build 556 and its offline bundle. No physical flight or publication.

### Rear seat at arm's length

Replaced the Swift instructor's rigid upper body with a rounded shell, curved visor, mask, straps, valve, hose and harness. The wing axis drives the helmet turn and partial correction towards the horizon. Checked that both hose fittings stay attached at five banks and that the duplicate exterior pass hides the instructor. The first close-up showed a white strip through the mask straps. A dark inner liner closed it. The new surfaces have 9,768 outward-facing triangles. The normal and banked inspection views showed the visor catching different parts of the sky.

Checked the ordinary rear view, outside quarter, panel and forward views, then keyboard runway lock through downwind, base and final. The left bar crosses the instructor briefly as the runway comes round. Checked light and dark phone and laptop sizes on Metal in silent Chrome, including the base call. Six standard pictures stayed identical. The standard turning comparison showed no visible change. Workspace tests and demo passed. Model lint passed. The full lint check still stops on three existing errors in the engine.

Built TV and verified signed Mac preview 573. Installed and verified phone build 557 and its bundled content. No physical flight test or publication.

### Swift instrument calibration

The pitch print covered 180 degrees on a full revolution. Corrected the texture scale and aligned the
miniature aircraft and roll axis on the front eye. Applied the map variation to the trainer card.
Checked the zero, +20, −10 and 45-degree bank views at 1280 by 720. The fixed dot sits on the horizon
at zero pitch through the bank. The signed pitch steps go through the dot in the climb and descent.
The card test includes magnetic north wrap. Both model tests and all 16 selected renderer tests passed.
The workspace tests and demo passed. Full lint still reports three engine errors.

### Fighter front panel

Rebuilt the forward assembly from F-16C photo references linked in the optics notes. The game still
uses the original aircraft, flight model, eye and optical aperture. The keypad, refuelling lights and
warning scope are visual models. Two flight displays and the centre stack share the instrument sheet
with the data window, auxiliary gauges and the left approach lights. Dropping unused tangent data kept
the model folder at 21.6 MB. Rebuilding the combiner reproduced the shipped mesh byte for byte.

The first views showed solid decking behind the lower HUD and the keypad across the air data dials.
Shortened the decking and tilted the panel. Inspected forward flight, the panel, combat, approach and
rollout. The cockpit and turn demo pictures changed. The other five were identical. The updated
approach check measured the course and glide cues in both directions, clearance in flare, an amber
chevron on final and a green circle in flare. The index went dark on the ground. Across seven saved
Blender views 276588 sampled rays hit the pane clear of the mount. The two HUD pointers stayed within
0.00002 degree of their respective positions in the six views where visible.

The workspace tests and demo passed before the final index wiring. The full lint stopped on existing
flight and engine diagnostics. After wiring, 11 renderer tests, 51 HUD and fight tests and two circuit
tests passed. Checked deck edges, tunnel vision and blackout at four render scales. Checked the fighter
on Metal in silent headless Chrome at 1366 by 768 and 852 by 393 in light and dark, including a synthetic
head movement, lock and release. Checked touch base call through final in the trainer. Built TV, verified
signed Mac preview 574 and installed phone build 558. Compared the signed phone package's model, maps
and offline content with the build inputs. No physical flight test or publication.

### Forward sight and rolling pull

Compared the forward view with the USAF F-16C photo in the optics notes. Narrowed the
combiner channels and top bond, moved the heavy shoe down to the foot and separated
the bolted projector rails from the vent covers. Added grain in the paint and rubber
using the existing material maps. The outside aircraft, flight model and eye remain
unchanged. In the picture comparison the two forward views lost the broad lower webs.
The other five views matched. Bright cloud can still reduce HUD contrast.

In a dogfight the gamepad now carries a firm pull through a rolling arc. At 70 percent
travel, the 45 degree diagonal measured 3.99 G before and 5.14 G after against 5.23 G
straight back. Checked both directions, neutral release, fine aim and full travel.
No change to touch, keyboard, remote or free flight. The workspace tests and demo
passed on the control change. Lint stopped on existing flight and life diagnostics.

After rebuilding the model, checked the seat at 1600 by 900 and 852 by 393 on Metal.
Checked a simulated pad reversal through lock and release in silent headless Chrome
and a simulated head turn at laptop and phone sizes, including light and dark panel
views. Checked the trainer from a touch base call to final. Installed phone build 559
and compared all three packaged cockpit files with the inputs. No live camera or
physical controller test.

In the packed scene, the rear of a shoe obscured stroke 362 in the first pass.
Reduced its depth and moved the rear brace outboard. Repacked the scene. All
276588 samples now clear the mount across seven views. Both indices held within
0.00002 degrees across six views. Repeated the render comparisons, browser
journeys and 17 renderer tests. Verified the corrected model in signed Mac
preview 576 and phone build 560, confirmed the phone update from 559 to 560,
and built TV. Local previews only.

### Magnetic card on the pedestal

Replaced the second copy of the right screen with a round course indicator below
the attitude ball. The F-16 simulator reference is in the optics notes. The
aircraft and lubber marks stay fixed. The card carries five degree marks, tens
of degrees and four cardinal letters. The arrow and centre bar use the same
runway geometry as the right screen. No radio or knob behaviour is implied.

In the landing plates, measured the centre bar on both sides and its disappearance
in the flare. Turned the nose from 328 to 058 degrees magnetic. The card and
runway arrow turned left while the miniature aircraft stayed still. Read all four
letters against the electronic compass in those two views and the flare. Both
approach lamps and the right screen checks passed. The demo turn differed at the
pixel level without a visible change to the flying view. Inspected the panel
at 1600 by 900 and 852 by 393. The card numbers are small on a phone. The
right screen keeps the larger numeric heading.

Checked 17 renderer tests, the seven packed views and 276588 rays. Flew silent
headless Chrome on Metal with simulated controls and head turns at laptop and
phone sizes, light and dark. Verified installed phone build 561, signed Mac
preview 577 and TV build. No physical flight test or publication.

Workspace tests and demo passed. Full lint stopped on existing diagnostics in
the traffic and flight crates. The picture and quick gates passed.

### Looking down at the fighter instruments

With automatic field of view a downward look used to open the lens until the
pilot was looking at their knees. Keep a whole panel view on a shallow nod.
A deeper look settles 49 degrees below the nose with a 34 degree vertical
field in landscape. Looking out to the side, tracking a target, choosing a
fixed width and flying other aircraft keep their existing behaviour. The
first close view clipped the speed and altitude dials. Raised the view and
widened it to keep both, the attitude ball and the compass inside the picture.
Kept the scale rate limit through the wide part of the return as well.

Compared the whole panel, close view and return on Metal at 852 by 393 and
1366 by 768. The demo turn differed at the pixel level with no visible
framing change. Seven gaze, twenty padlock and eleven stick tests passed.
The jet flew identically to a second flight looking ahead. Keyboard, touch
and gamepad all reached the same pitch and field and recovered the 39 or
42 degree forward view. Inspected both sizes in light and dark in silent
headless Chrome on Metal with synthetic head poses. Checked mouse drag and
release with a fine pointer. On touch, logged the second finger lifting with
the steering finger still held and checked that the HUD came back. Verified
phone build 562 installed with matching offline content. No physical camera
or on-device flight test. The workspace tests and demo passed. Lint stopped
on existing life and flight diagnostics.
Verified signed Mac preview 578 and the TV build. Local previews only.

### Airspeed and altitude at a glance

Used the two instrument drawings in the F-16 workbook linked in facts.md.
Replaced the repeated thousand-unit dial on the left with a long approach
arc and compressed high-speed arc. The moving Mach marks pass a fixed
index. The first render crowded several numbers into that window and
lost the decimal on the 150 knot label. Spaced the decimal and kept a
single Mach reading beneath the ticks. The altimeter has a separate
centre counter and a fine wire with a broad tip. The game still uses
calibrated knots and geometric feet.

Rendered nine flight fixtures. Measured both needles and read back the
segments of the speed, Mach and altitude counters, including both limits,
the blank Mach window outside them and the carry through 10000 feet. The
approach, magnetic card and flare checks passed. The demo turn differed
at the pixel level without a visible change in framing. Inspected the
whole panel and the close view on Metal. Checked silent headless Chrome
at 852 by 393 and 1366 by 768, light and dark, including second-finger
release, mouse drag, synthetic camera poses, padlock and return. All
276588 optical samples in the seven packed views passed. The workspace
tests and demo passed. Full lint stopped on existing flight and life
diagnostics.

Verified signed Mac preview 579, TV build and installed phone build 563
with matching offline content. No physical flight test or publication.

### Fighter final approach and left auxiliary console

Added the sloping left console and animated the wheel handle along its
gate. Used the F-16 flight instruments workbook for the fixed aircraft,
approach needles and bank-stabilised crossbars. The fighter retains its
existing exterior and dynamics. The needles use the simulated runway,
without a radio receiver. Final uses the projected cockpit scales and
moves radio prompts above the heading.

Checked the panel and final on Metal. Measured the approach needles in
three offset fixtures and their absence in the flare. Checked 15 bank
and pitch combinations and the handle at both stops and halfway.
Inspected the demo turn before and after. The seven Blender views passed
276588 optical samples. Workspace tests and demo passed before the last
radio placement change. Existing flight and life lints failed. All 32
focused HUD and caption tests then passed. Silent browser captures at
852 by 393 and 1366 by 768 in light and dark show the radio call above
the heading on the straight-in. The closed circuit leg label applies to
the trainer only. Checked the fighter by flight state, gear and picture.

Verified signed Mac preview 580, TV build and installation of phone
build 565 with matching cockpit and offline bundle. No physical flight
test or publication.

### Two vertical instruments beside the attitude ball

Replaced the upper six placeholder knobs with angle-of-attack and
vertical-velocity tapes. Figures 4 and 10 in the flight instruments
workbook show the fixed pointers and moving cards. Angle of attack is
actual degrees. The colour band follows the same wing-dependent target
as the approach indexer. Vertical velocity uses world climb rate. The
two rotated texture strips fit beside the existing approach lamps.

Read back six rendered sheets, checking the approach band position,
pointers and climb/descent colours including both scale limits. Existing
landing, card, air data, approach light and optical checks passed. The
turning frame differed slightly with the same framing. Inspected the
instrument check on Metal and in silent headless Chrome at 852 by 393
and 1366 by 768 in light and dark. The 19 targeted renderer tests,
workspace tests and demo passed. Full lint still reports existing flight
and life diagnostics.

Verified Mac preview 581 signature, TV build and phone build 566.
The first device query timed out during the update. Confirmed 565 was
still installed, checked the signed bundle, cockpit and offline page,
then installed and read back 566. No physical flight test or publication.

### Gear selection, wheel travel and lock indications

The fighter now passes the selector and lock state separately from leg
position. The handle moves as soon as selected, glows red in transit,
and loses the light at the selected stop. Three lamps show the shared
down lock. The game does not simulate independent failures of the legs.
The HUD, approach lights and mobile numbers read the same state.

Exercised keyboard and controller selection through the app, reversal
during travel and an unpowered pause. A first render showed that the
ejection grip obscured the down position. Moving too far outboard hid
two lamps. Corrected the fit and checked all five states from the
design eye with tools/check-gear.py against check-deck frames at
1600 by 900 and 852 by 393. All three lamps resolve separately and
the red handle clears the seat at both stops. Inspected silent browser
captures at both phone and laptop sizes, light and dark. The demo turn
had a small pixel difference without a visible change of framing.
The seven optical views passed 276588 rays. Workspace tests and demo
passed. Full lint still reports helicopter and trainer diagnostics.

Verified signed Mac build 582, TV build and phone update from 566 to
567, with the offline bundle and cockpit checked. No physical flight
test or publication.

### Recessed displays and the opening pass

Compared the panel with the F-16C front view linked in hud-optics.
Built angled filter banks, layered display surrounds, bevelled switches
and a hood over the data window. The left page identifies each pair of
moving surfaces. The right card drops its numbers for approach guidance.
Read the live instruments in the close view and checked the panel and
forward return at phone and laptop sizes. Both changed demo pictures
kept their framing. The hood edges sit outside the forward sight.

The dogfight frame now identifies the opposing leader. The cockpit shares
the distant fighter lens and the small picture retains partial coverage
without extra blur. Internal resolution changes preserve projected span.
On the opening pass at 1749 m, 852 by 393, peak luma difference went
from 23.5 to 73.6 in the cockpit. Open view measured 35.1. Inspected
six samples at each of three cockpit sizes. The left support hides the
fighter at 1198 m and it clears the post at 996 m. Checked terrain and
sky, approach plates, padlock, and 276588 rays in seven views.

Silent browser checks ran on Metal, including light and dark phone and
laptop captures. Signed Mac preview 583 and TV build succeeded. Verified
phone update from 567 to 568, signature, cockpit and offline bundle.
No physical flight test or publication. Full tests, budgets and demo
passed. Full lint remains blocked in guns-flight and guns-life.

### Vertical references

Added the zenith star and striped nadir circle using the pitch scale
reference in facts.md. Ran the loop replay on Metal at 1600 by 900 and
852 by 393, through both verticals. Checked all twelve pictures and
unprojected the long arm, circle and twelve chords. Removed an overlap
with the dashed horizon and lightened the stripes on the phone where
they read as shading. The changed demo turn kept its framing.
24 combiner tests, approach checks and 276588 optical rays passed.
Full tests and demo passed. Lint reports existing flight and traffic
loops. Checked silent web captures at both sizes in light and dark.
Mac preview 584 and TV built. The update helper verified phone 569,
with matching offline bundle and cockpit. No physical flight test.
