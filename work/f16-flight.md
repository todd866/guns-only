title: Fly the F-16 from a measured trim point
area: world
rank: 1
size: 3h
state: underway
branch: native-raptor-view
needs:
skills: rust, flight dynamics
files: core/crates/guns-flight/src/f16/ core/crates/guns-flight/src/lib.rs core/crates/guns-tools/src/f16.rs core/crates/guns-tools/src/main.rs
---
## Why

The F-16-style panel is still attached to the F-22 flight model. Give the
new aircraft its own forces, moments, single engine and reproducible checks
before substituting it in a flight.

## Good looks like

Recover a documented clean F-16 equilibrium without fitting to the answer.
Hold it for ten seconds. Match an independent body-axis integration after
a stabilator pulse and after crossing the dry-power detent both ways.

## Prove it

From core run the guns-flight f16 tests and target/quick/guns f16.
Document the data boundaries, any disagreement and what is still missing.

## Checked result

Six tests passed. At 1,000 feet and 502 feet per second the free trim
solution was 0.038896 rad pitch, minus 0.7495 degrees stabilator and
0.139485 throttle. Each of the twelve ten-second runs held height to
within 0.01 m. Two runs of the CLI produced identical output.
After the stabilator pulse the pitch rate at 0.25 s was 2.1648 degrees
per second against 2.16486 in the independent integration. At five
seconds the throttle run reached 350.544 knots against 350.576.

Workspace tests and demo passed. Full lint remains blocked in existing
flight and traffic code. No aircraft selection or app deployment in this
change. The plant still needs lateral dynamics, the flight control system,
gear, a wider envelope and a matching airframe before use in a sortie.

## Roll and yaw

Added coupled body rates, engine momentum, product of inertia, signed
control tables and world velocity with a quaternion attitude. Kept the
vertical-plane solver as a separate reference. Starting at the same
equilibrium, applied aileron alone, rudder alone and both for 0.25 s.
Against a separate 1 ms RK4 integration with body velocities, Euler
angles and the benchmark's rounded inverse inertia, release rates
agreed within 0.03 degrees per second. Bank, pitch and heading at one
second agreed within 0.02 degrees. Held trim for ten seconds on four
headings. Checked straight up and down and rejected invalid inputs.

Workspace tests and demo passed. Replaced a disallowed power operation
with multiplication and reran all nine F-16 tests successfully. Targeted
lint then reported only existing cub, helicopter and trainer errors.
The workspace also reports a guns-life lint failure. No app or device
change. Controls here are surface positions. The remaining work includes
pilot control laws, ground contact, envelope and aircraft integration.

## Commanded surfaces

The F-16 can now take actuator demands with separate stabilator, aileron
and rudder rates. The measured-position replay remains independent.
Checked the transition from rate limit to lag inside one tick, reversals,
throttle response and rollback at the top of the engine table. A quarter
second of minus five degrees aileron demand produced a right roll.
The rate fell below 30 percent of the release value in the next 0.75 s
and the bank remained above five degrees. All 11 F-16 tests passed.
This change has only the focused suite and standard gate. The full gate
has not been rerun on this revision. No cockpit, app or device change.

## Manual control response

Aircraft::fly takes the game's stick inputs and commands the moving surfaces.
The first pitch response oscillated on release. Reduced the rate feedback
and incidence gain. A two-second full pull without override at 1,000 feet
returned 5.67 and 8.44 g after 1.5 seconds from 502 and 800 feet per
second respectively. After release both stayed within 0.15 g of one g
through the last second of the three-second recovery. Half roll stopped
near 40 degrees of bank. Both combined inputs held 4.72 g at 55 degrees
bank. The pedal check ran both ways. All 14 focused tests passed.
The standard gate ran, not a fresh workspace suite. The control gains are
simulation choices. No aircraft selection, app or phone build changed.

## Airborne circuit preview

The F-16 Circuit entry starts the research aircraft on initial for Elmendorf 06.
The measured flight state drives the existing fighter cockpit and HUD. View
owns camera tracking on Mac. Flight offers the circuit guide and common
controls. Drive remains one row away. The guide uses the same pilot law as
manual flight and works the controls, power and gear. The independent
dogfight still uses the older jet. See docs/game/flight-scope.md for limits.

The front journey tests followed the guide on remote and keyboard through
initial, break, downwind, base, final and rollout to rest. A separate test
checked a head turn against aircraft attitude, gear movement, restart,
a loaded turn and switching to Drive. The 14 flight and three head pose
checks passed. The test input is synthetic. The physical camera was not used.

On the first render the tower obscured heading and reported wind even though
the model uses still air. The second render showed a calm call on the right
and the heading clear. The front and panel views both read 300 knots and
1,700 feet. Reproduce with guns raptor OUT 1366x768 1 keys instruments viper.
The before gate reached compilation after the first edits, so its reference
images were drawn with the existing pre-edit executable. The after picture
gate passed. The ordinary gate and focused tests do not replace the full
workspace suite. No site or phone release.

## Manual circuit and runway view

The keyboard guide in the first preview has been replaced. Circuit Cues
starts on and changes only prompts and the view. The cockpit looks across
late in the break, keeps the runway in sight downwind and on base, then
faces forward on final. A camera reference or manual look takes priority.
The remote retains its one-thumb flying assistance.

With the same keyboard inputs for 3,100 frames the aircraft had identical
positions, velocities, attitudes, gear travel and throttle with cues on
and off. It stayed wings level through the break point without input.
Eight front tests and twenty padlock tests passed. The remote replay
covered all legs and a synthetic head pose displaced the automatic lock.
The before and after picture checks passed. The runway was visible across
the left side on downwind and ahead on final. Capture those views with
guns raptor OUT 1366x768 1 keys viper circuit. No physical camera test.
