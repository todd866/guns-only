# Guns Only | One world, one reference fighter

The Anchorage open world is the main game. A child who wants to drive must be able to get straight into a vehicle. Keep scenery, roads and the route to the ski area useful even for someone who never flies. Lead with flight on the web and offer the circuit immediately on a laptop. Preserve saved journeys.

**Explore Alaska together. When you climb into the fighter, fly an aircraft you can learn.** A child should be able to take off with help and find the base again. An experienced pilot should be able to switch the help off, fly by outside references and instruments, and recognise why a turn cost speed. Both fly the same aircraft.

## What to build first

Keep the grounded air base and its people. On Apple TV, keep the two players, their vehicles and the way back to exploring. On a laptop, phone or TV, keep a direct route to flying. Never make a returning pilot walk across the ramp to retry a flight. Story can give a flight a reason. It need not hold up departure.

Make **one single-seat F-16C** the reference for the playable fighter. Start with a clean aircraft in daylight over Alaska. Use the documented research configuration for early airborne tests. It does not establish a particular production block, engine fit or operational flight-control software. Select a matched cockpit, airframe and engine reference set before claiming a specific variant. Keep existing F-22 flights and saves under their own identity.

The first full trip is a local sortie. Get into a running jet at the base, taxi, take off, find a second aircraft, turn with it, recover to the runway, land, stop and return to the same base. Offer the same airborne segment as an instant restart. The existing one-on-one guns-only exercise can reuse that segment once both aircraft can fly it. Score flying and practice without depicting injury. No new weapons or combat systems.

Keep the other vehicles and shared activities working. Defer new aircraft, magical encounters, kart racing, campaign expansion and further character work while proving this trip. Keep fantasy farther from the base. A full cold start, every avionics page and certification as a training device are outside this milestone.

## The playable circuit preview

On Mac, Return from F-16 Circuit starts on initial at Elmendorf. Drive is the next row. Fly with the arrows, W and S for power and G for gear. The Flight menu’s Toggle Circuit Cues (X) switches the next-action prompt and automatic runway view together. Both start on. Neither moves the controls. The tower exchange is answered automatically. R starts again.

Without head tracking, the view looks across to the runway late in the break, keeps it in sight downwind and through base, then returns forward on final. Manual look takes priority. In View, enable Camera Head Tracking and look ahead to centre. Recenter Head Tracking resets the reference. Drag to look when the camera is off. The separate one-thumb assistance for the television remote remains available.

This is an airborne preview. It uses the F-16 research dynamics, the existing fighter rendering slot and the shared circuit and tyre models. The exterior, optical aperture, aircraft outline on the display and several panel controls still need a matched reference. Gear drag, approach cues and the ground model are provisional. The dogfight, other aircraft and older runway starts have their own physics. Do not count this as the full local sortie.

## What existed before integration

These are source snapshots. Check the revision installed on each device separately.

| Snapshot | What it establishes | Where to check |
|---|---|---|
| Main, 5da5f35ff | The older story starts with an F-22 squadron. | docs/game/README.md |
| Native integration, bdcdefc73 | The design leads with shared exploration. The fighter uses the surrogate F-22 laws. The app has a dogfight and padlock tests. | docs/game/apple-tv.md, core/crates/guns-flight/src/lib.rs, guns-app/src/flight.rs and tests/padlock.rs |
| Cockpit work, 6e370cde1 | An F-16C-inspired panel still has the older fighter's exterior, eye and optics. Some controls are scenery. Mac camera and web tracking adapters exist here. | docs/game/hud-optics.md, apps/apple/macOS/HeadCamera.swift, apps/web/tracking.js |
| Flight experiment, 357c5fe6f | A separate clean-aircraft model solves trim, integrates translation and rotation, moves the controls and responds to stick, pedals and throttle. The app still creates the old jet. | core/crates/guns-flight/src/f16/, work/f16-flight.md, core/crates/guns-app/src/flight.rs |

The panel and the model are two separate prototypes. Neither proves the other works. The numerical comparison uses the same aerodynamic tables in another integration. It checks the maths. It cannot establish agreement with a real flight. See [the evidence register](facts.md) and keep source, configuration, uncertainty and test conditions beside each claim.

### Where the experiment stops

At 357c5fe6f, `core/crates/guns-flight/src/f16/motion.rs` accepts altitude from 0 to 50,000 feet, positive airspeed up to Mach 1, angle of attack from −10° to +45° and sideslip within ±30°. These are code limits. They do not establish accuracy throughout that range. The model has fixed mass, a fixed centre of gravity and clean, gear-up aerodynamics. Zero altitude in this check says nothing about where the ground is.

The recorded full-pull test at 1,000 feet and 800 feet per second reached 8.44 g after 1.5 seconds without an override. That is one simulated response from the experimental controller. It does not establish the response of the installed game or a real F-16. For the reported 4 g problem, replay identical start conditions with a fresh profile and an existing save. Compare raw input, assistance, requested load, applied limit and achieved load before changing a gain.

## What the pilot should be able to trust

| Area | What the simulation owns | What we may simplify |
|---|---|---|
| Motion | One fixed-step state for position, velocity, attitude, rates, engine and actual surface positions. Forces change speed and direction. Power takes time to arrive. | Begin at fixed mass and centre of gravity in still air. Disclose the limits. |
| Controls | Stick and pedals command a documented game control law. Full aft stick requests the available normal pull without a second button. Actual load depends on flight state. | Offer gentler input curves and explicit assistance. Record what the helper commanded. Never change gravity, energy or time to rescue a turn. |
| Air data | Derive calibrated speed, Mach, altitude, angle of attack and load from the same state. Distinguish air motion from ground motion, pressure altitude from terrain clearance, and commanded load from measured load. | Start with standard atmosphere. Identify the load measurement point. Leave unsupported instruments dark. |
| Ground | Wheels contact the actual terrain. Gear state, braking, steering and changing lift determine when the jet leaves or meets it. | Start with a running engine and a dry runway. Gear-down aerodynamics and contact need their own evidence. |
| Cockpit | Match the seat, sight line, canopy, glare shield, combiner, front panel and external model to one reference set. Instrument labels and needles must agree with their data. | Model visible hardware in depth. Only present a switch as usable if it changes a simulated state. |
| Views | The world, glass and flight cues share a projection. Looking around never steers the aircraft. | Offer a separate unobstructed flight view. Keep coaching, captions and controls outside the optical display. |

### A practical test for the glass

The waterline follows the nose. The zero line follows the local horizontal. The flight-path marker follows the velocity reference selected for the mode. Label that reference in the test. In a level flight path with positive angle of attack, the nose and the marker should separate.

At zero bank with the eye looking along a level nose, a minus-five-degree mark belongs **five degrees below the waterline**. Raise the nose five degrees and the horizon is now five degrees below the nose. The minus-five mark is ten degrees below it. Do not space marks by a fixed fraction of the phone screen. For a centred view the offset from centre is focal length in pixels times the tangent of the angle. For bank and head movement, project the world directions through the actual camera. Compare against an independent angular grid, including a banked case, at two fields of view. Clip to the glass without squeezing or pinning the symbols.

Use a single dimmable colour. Check legibility against cloud, dark terrain and low sun. Keep the central view clear. Compare the same eye position with an identified cockpit photograph before adding detail. Do not reuse the F-22 optical field as an F-16 measurement.

### Looking without losing control

On a laptop, offer opt-in camera tracking, recenter and immediate manual look. Check macOS and the browser separately, including denied permission and loss of face. On a phone, keep steering active under the first thumb while the other looks around. On TV, keep a remote-only route.

With tracking off, let padlock follow the relevant reference when requested. Use the other aircraft in a turn, the leader in formation and the runway on recovery. Show the relative bearing and elevation at the side of the view. Keep the selected reference stable through crossings. On loss, indicate loss and allow an immediate return to the forward view. Manual look takes priority. Never silently steer or choose a new target.

## Order of integration and evidence

1. **Fly the research aircraft in the app.** Use a separate airborne start in the supported envelope. Feed real device inputs into the F-16 tick. Record input, assistance, surface travel, engine response, pose and load. Drive the camera, exterior, instruments and replay from that tick. Test trim, power changes, a climbing turn, release and recovery. Reject a run outside supported data explicitly. Never substitute F-22 physics mid-flight.
2. **Prove the pilot view in that flight.** Compare the recorded state with the HUD and panel at the same tick. Capture forward, down, across the turn, padlock and return. Check the angular examples above and a full pull while looking away. Keep the prototype labelled until the geometry and indications agree.
3. **Close the circuit.** Add verified gear, ground and low-speed behaviour. Exercise taxi, take-off, approach, go-around, touchdown and braking. Check terrain clearance, energy and wheel contact through the transitions. The clean airborne model alone cannot pass this step.
4. **Return to the game.** Repeat the sortie from the base and from quick flight. Check restart, pause, saved aircraft identity and return to both parked vehicles with controller assignments intact. Test two independent fighters before claiming shared fighter flight. A race in other aircraft is insufficient.

For each pass record the source revision, aircraft configuration, input trace, expected result, observed result and device. Keep numerical tests, rendered frames, physical controller checks and installed builds separate. Verify laptop camera use, phone readability and TV couch play on their own hardware. A screenshot cannot prove handling. A passing flight test cannot prove a readable cockpit.
