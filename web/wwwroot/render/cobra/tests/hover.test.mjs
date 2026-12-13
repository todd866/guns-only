import test from "node:test";
import assert from "node:assert/strict";
import { hoverReference, hoverGoal } from "../hover.js";
import { advanceCobraPilotControls, createCobraGroundedPilotControlState } from "../cobra_pilot_input.js";

test("a pad to the east appears ahead while tracking east, to the right while tracking north", () => {
  const vehicle = { yaw_rad:0, velocity_x_mps:1852/3600, velocity_z_mps:0, collective:.6, vertical_speed_mps:.3048 };
  const practice = { pad_east_m:8, pad_north_m:0, skid_height_m:3.048, hover_s:0, best_s:0, landings:0 };
  let ref = hoverReference({vehicle,practice});
  assert.equal(ref.pad.x, 8);
  assert.ok(Math.abs(ref.drift.x-1) < 1e-9);
  assert.ok(Math.abs(ref.skid - 10) < 1e-9);
  assert.ok(Math.abs(ref.vsi - 60) < 1e-9);
  vehicle.yaw_rad = Math.PI/2;
  ref = hoverReference({vehicle,practice});
  assert.equal(ref.pad.y, -8);
  assert.ok(Math.abs(ref.drift.y+1) < 1e-9);
  assert.equal(hoverReference({vehicle}), null);
});

test("hover medals are awarded at the hold thresholds", () => {
  assert.equal(hoverGoal(4.99).tier, 0);
  assert.deepEqual(hoverGoal(5), {tier:1,next:15});
  assert.deepEqual(hoverGoal(15), {tier:2,next:30});
  assert.equal(hoverGoal(30).tier, 3);
});

test("Shift and L3 give the same fine lever and cyclic authority", () => {
  const intent = {collectiveRate:1, rightCyclic:1, yaw:-1};
  for (const device of ["keyboardIntent","analogAxes"]) {
    const state = advanceCobraPilotControls(createCobraGroundedPilotControlState(),
      {[device]:intent, fine:true, deltaSeconds:.25});
    assert.equal(state.collective, .025);
    assert.equal(state.rightCyclic, .25);
    assert.equal(state.yaw, -.25);
  }
});

import { padPoints, canFinish } from "../hover.js";
test("only a completed circuit on stable skids can be logged", () => {
  const state = { free_flight:true, practice:{landings:0,last_pad_m:null}, vehicle:{contact_kind:"stable-surface-contact"} };
  assert.equal(canFinish(state), false);
  state.practice = {landings:1,last_pad_m:1.3};
  assert.equal(canFinish(state), true);
  state.vehicle.contact_kind = "airborne";
  assert.equal(canFinish(state), false);
  assert.deepEqual([null, -1, 0, 1, 1.3, 6, 11, 1e12].map(padPoints), [null,null,100,100,97,50,0,0]);
});

import { circuitGoal, circuitCue } from "../hover.js";
test("precision medals need both an uninterrupted hover and a counted landing", () => {
  const goal = (best_s, best_pad_m, landings = 1) => circuitGoal({best_s, best_pad_m, landings});
  assert.equal(goal(30, 0, 0).rank, 0);
  assert.equal(goal(30, null).rank, 0);
  assert.equal(goal(4.999, 1).rank, 0);
  assert.equal(goal(5, 5).medal, "Bronze");
  assert.equal(goal(30, 3.01).rank, 1);
  assert.equal(goal(15, 3).medal, "Silver");
  assert.equal(goal(30, 1).medal, "Gold");
  assert.equal(circuitCue({circuit:goal(30, 1.01)}), "LAND WITHIN 1 m");
  const m = {circuit:goal(0, null), skid:5, speed:1, vsi:-51};
  assert.equal(circuitCue(m), "SLOW DESCENT");
  assert.equal(circuitCue({...m,vsi:50}), "HOLD 5 s");
});
