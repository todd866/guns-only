title: Account for the older flight, driving and ski branches
area: testing
rank: 120
size: 2h
state: done
needs:
skills: rust, javascript
files: work/home-1.md
---
## Why
Good work on older branches reaches no player until it is in the one line everybody plays.

## Good looks like
Every branch in the table is either brought in, or has a reason a reader can check for leaving it out.

## Branch review

Counts include shared history on each side branch outside the merged line. The rows overlap.
The merge of `second` is `2760327e4`. The earlier handoff used `7720066b3` as the parent
of the first recovered change. The requested `f16-in` reference was unavailable.

| Branch | Commits | Decision and evidence | What a player notices |
|---|---:|---|---|
| go-fact-links-a2 | 1 | Brought `761f9705b` | Readers can check the sources in the facts guide. |
| shift-fire-fix | 57 | Overtaken by `one_hand_can_fire_from_a_forward_glance_and_reacquire` | Shift fires on the left layout and Space on the right. |
| seat-guide-fix | 54 | Here already in `guide_seat` and `the_second_hand_can_open_and_close_the_flight_guide` | The player who opens the guide can close it. |
| test/onehand-power | 60 | Here already in `one_hand_can_look_change_power_and_track_without_firing` | A pilot can adjust power and look around one-handed without firing. |
| job/flight-checks | 28 | Brought `b8132b77f` for gamepad handover. Left the old offline loader because it cached a different opening. | A surviving controller keeps its seat and held buttons cause no fresh press. |
| job/frame-watch | 2 | Brought `a9ccfc547` | No visible change. Timing reports flag slower views. |
| tools/frame-parts | 5 | Brought `f6fea0bfb` | No visible change. Paired drives can compare shaders. |
| native-tv-frame-history | 1 | Here already in `FrameHistory` and `television_keeps_detail_at_fifty_but_reacts_to_missed_frames` | The TV keeps detail at its normal refresh rate. |
| native-axle-landing | 90 | Here already in `a_single_lifted_tyre_matches_the_road_gradually` and `cross_unwinds_and_yields_to_the_stick` | Tyres regain speed gradually over ruts and steering unwinds. |
| native-rally-couch | 4 | Here already in `mirror_normal`, `parked_pad` and `heath_cover` | Drivers can see the lane behind and read parked controls in both panes. |
| integration/tv-mine-culling | 22 | Here already in `each_pane_keeps_crossing_faces_and_rejects_rock_behind_its_own_camera` | Each pilot sees the rock in their own view. |
| job/pack-textures | 1 | Left because the old bake duplicates over 80 MiB of textures and assumes a different aircraft file order. | The current jet and cockpit keep their existing load path. |
| job/alpine-return | 1 | Left because the only change was a completion note for an earlier phone build. | No change to the return trip. |
| job/alpine-sun | 1 | Left because the only change was an earlier build’s timing report. | No change to the forest drive. |
| job/alpine-boot-fit | 7 | Brought `33b43a6e5`, `c93d480ee` and `65494a4bc`. Restored the original pay label in `187d7d086`. The old charter harness is absent. | Skis follow banked lips, trees clear the lodge and chair lanes are marked. |
| integration/couch-ski-stops | 2 | Here in `7e00a9a20`, reconciled with the five-button guide in `2760327e4`, lint fix `997bad4bc` | Either player can invite and the host’s stop sets the gear. |
| alpine-slide-flurry | 1 | Here already in `fall_contact` and `fall_slide_leaves_no_phantom_trails` | Low snow spray clears when the rider recovers. |
| alpine-trace-15 | 1 | Left because the second-finger trace needs the removed `touchCharter` harness. | No change to touch controls. |
| fighter-speed-tape31 | 156 | Overtaken by `speed_trend_matches_the_moving_ticks_and_stops_at_the_end_of_the_scale` and `pitch_label` | Speed trends follow the tape and pitch numbers clear the nose. |
| flight-glance-loop30 | 154 | Overtaken by `the_head_stays_with_the_jet` and `hold_while_locked_checks_the_nose_and_reacquires_the_moving_target` | The pilot keeps a steady view until a manual look or padlock. |
| jet-round-audio53 | 191 | Brought `0b8ba88da` for passing rounds. Kept the current firing controls. | A close miss sounds once on the correct side as the pilot turns. |
| story/ether-crossing | 5 | Left because the ferry strike and supernatural backstory expand the wider world beyond the grounded opening. | No new story or on-screen words. |

## Prove it

The initial app and renderer run stopped at the word test. The inherited ski label introduced an
unlisted word. Restoring the existing label fixed it without changing the test or its list.
The first web lint run flagged an optional lookup in the ski invitation code. Both lint runs passed after the fix.

- `node apps/web/test-controls.mjs` passed all four simulated gamepad tests.
- `cargo test --locked --profile quick -p guns-app --test player_sees` passed all 14 checks after the browser change.
- `cargo test --locked --profile quick -p guns-audio` passed 51 tests.
- `cargo test --locked --profile quick -p guns-app -p guns-tools` passed 1,908 tests with 24 ignored, including a second clean run of the 14 player view checks. Rally, first drive, save and couch tests stayed unchanged.
- `cargo test --locked --profile quick -p guns-render` passed 227 tests with two ignored.
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings` passed.
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings` passed.

The audio checks measured samples silently. No listening test, hardware trial or live browser session was run.
No new pictures were inspected. The software renderer helper looks for files outside this checkout.
