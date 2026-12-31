# One Alaska, two points of view

Start at the airfield. A player can go driving with a friend without hearing a word of backstory. The larger world should explain why something interesting happens on that drive. It should never require a briefing to get into the truck.

## Weather on a compressed coast

Weather is part of the environment. The road can get wet while someone is driving. Nobody has to announce it or assign a task.

Today both travellers share the driving sky's clock and wind. Each view samples visibility, coastal mist and flurries at the traveller's position. The Alaska map approximates coastal influence with a smooth transition between 22 and 32 km south of the map origin. That approximation belongs to this stretch of Turnagain Arm. Extending it down the Pacific would put every southern city in the same fog.

For the proposed Pacific map, translate in three steps.

1. **Place the weather.** Give each real coastal region an area on the game map. Use Isobar to extract broad patterns such as a front reaching the outer islands before the mainland. Keep the order and rough extent of events. Rebuild their footprints over the actual in-game coast, passes and rain shadows. Blend neighbouring air masses across an area wide enough to see from the air. Avoid switching presets at a town line.
2. **Time the weather.** Give a front a track and arrival times on the shared simulation clock. Preserve its identity through a crossing. For example, a 12 km game stretch traversed by a front in 20 minutes gives a 10 m/s advance. A separate local wind of 6 m/s can carry the low clouds. Compressing distances by a factor of twenty does not imply multiplying winds by twenty. Keep an identifiable bank of cloud moving consistently as it crosses the road. Never move a front because a player crossed a trigger, changed vehicle or skipped a journey.
3. **Resolve local effects.** Use playable terrain heights, exposure, surface temperature and water proximity. Keep metres, seconds and velocities in physical units. Integrate wetness and snow cover over time, including when neither player is present. Let rain end before the road dries. Feed the same local conditions to the surface, tyres, aircraft and renderer. A dense fog bank has a location that both players can enter and leave.

First check a fixed stretch of coast and a ridge, then fly above both. Swap which player is on the ground. Replay it with one view, two views and a fast travel arrival halfway through. The weather at a given point and tick must agree. Check that an aircraft can see the transition ahead, a stationary vehicle sees it pass, and returning to a wet road does not reset it.

The existing Rust observation example separately tests a mistaken weather report. Lean proves that an observer without direct access learns nothing extra from the underlying fact, and that a report alone never counts as sight. This is a test fixture. The live weather channel still gives accurate conditions.

## What owns what

* **Physical conditions** belong to the existing Rust simulation. Give a condition a place, simulation tick and units. Vehicle motion and weather have one authority. Both cameras read it. Nearby scenery in guns-life can disappear when it leaves view, so keep lasting changes outside the scenery cache.
* **Decisions** belong to individual actors with limited knowledge. For the pass, the road crew has one plough and two calls. Give the decision model the calls, travel times, fuel and priorities. Record which job it chose and when. A town council can change a priority. It cannot change the weather by voting.
* **Reports** have a speaker, place and time. Keep a report separate from what happened and what each person witnessed. Decide visibility per player in simulation space, independent of camera quality. Compare evidence for the same place and time. Yesterday's sighting stays yesterday's. Keep knowledge with a character when controllers change hands.
* **Magic** needs an explicit fictional rule, scope, cost, duration and way to end. For example, a borrowed key might open a locked hut until sunrise. Two simultaneous uses must spend one key at most. Prove that invariant before connecting the effect to the door. This is a design example, outside the opening game.

## Bringing in research

Start with a question a player could notice. Fit a small model offline, then export a reviewed table or a bounded Rust rule with a version, inputs, assumptions, units, valid range and fallback. Keep a small replay that shows when the model makes a difference. Compare against the simpler rule and drop extra complexity when it changes nothing useful. Keep private research, downloads, credentials and unreviewed data out of the public build.

| Candidate | First experiment | Check before use |
| --- | --- | --- |
| High-dimensional physics | Reduce an expensive model to a response curve for one measured vehicle behaviour | Compare units, residuals and edge cases against reference data. Outside the fit use the existing solver. |
| Game theory | Compare two drivers choosing separate or overlapping snow routes under different incentives | Use exact small games as reference cases. Check that switching the order of players preserves equivalent results. |
| Learning and politics | Replay a season of dispatch choices under two fictional funding policies | Bound learning updates, record the seed, and show the resulting wait times. A policy experiment is fictional world building. |
| Folklore | Test a temporary permission such as the key | Prove expiry and single spending in Lean. Check the same transitions in Rust, including simultaneous use, save and return. |

Advance the shared world once per simulation step. Resolve simultaneous actions in a stable order. Run slow decisions on scheduled simulation ticks or offline. Record model versions and outcomes needed for replay. Keep the same rules on Apple TV and Mac. Spend extra Mac capacity on detail. No network or language model is required.

## Acceptance

For a dispatch experiment, compare the plough’s route before and after switching controllers and returning from an activity. Replaying with one camera or two must give the same dispatch decision. Check on the TV with both players far apart. Keep the route playable if the model is missing. A radio line can suggest a detour. It cannot silently move a car, change a seat or accept an invitation.

The first checked rule lives in [Observation.lean](../../core/lean/Observation.lean) and [observation.rs](../../core/crates/guns-app/src/observation.rs). From the repository root, compare the Lean output with the committed fixtures and run the Rust cases.

```sh
lean --run core/lean/Observation.lean | diff -u core/lean/vectors/observation.txt -
(cd core && cargo test --locked -p guns-app --lib observation::tests)
```

## Further experiments

Keep research optional. Leave the first trip from the hangar to the cars clear.

### Local wind

Isobar's mountain wind work separates the background wind profile from the terrain effect. Start with one invented, offline profile over one ridge. Use metres above sea level, east and north velocities in metres per second, and mark missing layers explicitly. A wind **from** the west at 10 knots moves air east at about 5.14 m/s. Check that direction against a windsock, drifting snow and flight model. Sample the air at the aircraft for physics. Moving a camera or fast travelling a friend cannot change the wind there.

Keep the terrain calculation outside the frame loop. Bake a small table of local velocity changes and interpolate at the simulation tick. Missing or out-of-range inputs fall back to the existing weather. Save the profile version, seed and time with the trip. Keep real forecasts and their data licences outside the game until reviewed. A short session should work offline in any season.

### The plough and the ferry

Two roads share one plough. A ferry with a fixed sailing time changes which road the crew clears first. Children can follow the plough, take a longer route, or race the ferry to the next dock. Give a late ferry a visible queue of trucks. Let the council boast that average waiting time is unchanged while the same truck is still there the next morning.

Use 42's work on incentives and what an aggregate hides to test that joke. Compare the wait at each stop with the average across both. Run both dispatch policies on the same snowfall and arrivals. A change in who waits should be visible in the queue. Keep a passable alternative for someone who just wants to drive.

### A hut that remembers one door

For later folklore, imagine a hut with entrances in two distant valleys. The brass key remembers only the last door it touched. Stamp it at the other entrance and the old impression fades as the new one appears. A child can predict where the next trip will lead by looking at the impression. A player already in transit keeps the destination they chose. Anyone inside can always walk back out where they entered.

This borrows the idea of distinct histories sharing a limited record from Nine Fourths. It is a fictional rule. Give it a visible cost, test simultaneous stamps and save midway through a crossing. Keep the player's own travel history separate from the key. For ordinary vehicles, keep the measured handling model and require evidence before changing it.
