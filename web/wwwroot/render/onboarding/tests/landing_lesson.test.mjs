import assert from "node:assert/strict";
import test from "node:test";
import { landingCue, landingGrade, landingBest } from "../landing_lesson.js";

const stopped = { practice_completed: true, runway_recovery_phase_name: "RECOVERED", ground_speed_kts: 0,
  runway_touchdown_contact: true, runway_touchdown_survivable: true, runway_touchdown_cross_m: 0,
  runway_touchdown_sink_mps: 1, lesson_flare_m: 235 };

test("cue waits for a fresh pull, then yields to rollout", () => {
  const state = {lesson_remaining_m: 500};
  assert.match(landingCue(state).text,/225 m/);
  state.lesson_remaining_m = 275;
  assert.equal(landingCue(state, "Down").text, "FLARE · Down");
  state.lesson_pull_held = true;
  assert.match(landingCue(state).text,/Release/);
  state.lesson_flare_m = 220;
  assert.match(landingCue(state).text,/Flare set/);
  assert.match(landingCue(stopped).text,/braking/);
  assert.equal(landingCue({lesson_remaining_m:null}).active, undefined);
});

test("landing credit requires a measured survivable touchdown and physical stop", () => {
  assert.equal(landingGrade(stopped).score, 100);
  for (const delta of [{ground_speed_kts:1},{runway_recovery_phase_name:"ROLLOUT"},
    {runway_touchdown_survivable:false},{runway_touchdown_contact:false},{practice_completed:false},
    {lesson_flare_m:null},{runway_touchdown_sink_mps:null},{runway_touchdown_cross_m:null}])
    assert.equal(landingGrade({...stopped,...delta}).score, null);
  assert.ok(landingGrade({...stopped, lesson_flare_m:258}).score < 100);
});

test("a lower score or an abandoned approach preserves the best completed run", () => {
  let value = "0";
  const previous = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  Object.defineProperty(globalThis, "localStorage", {configurable: true, value: {
    getItem: () => value, setItem: (_, next) => { value = next; },
  }});
  try {
    assert.equal(landingBest(86),86);
    assert.equal(landingBest(40),86);
    assert.equal(landingBest(null),86);
    assert.equal(landingBest(93),93);
  } finally {
    if (previous) Object.defineProperty(globalThis,"localStorage",previous);
    else delete globalThis.localStorage;
  }
});

test("feedback records the actual flare and avoids calling a moving rollout zero", () => {
  for (const [m, label] of [[255,"Early"], [235,"On target"], [210,"Late"]]) {
    assert.equal(landingCue({lesson_flare_m:m}).feedback, m + " m · " + label);
  }
  assert.equal(landingCue({...stopped, ground_speed_kts:.2}).text, "Rollout · braking · 1 kt");
  assert.equal(landingCue({...stopped, runway_touchdown_survivable:false}).text, "Hard landing");
});
