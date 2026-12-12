import test from "node:test";
import assert from "node:assert/strict";
import {createFlightMenu} from "../../pad/flight_menu.js";
import {faceIndex} from "../../pad/flight_layout.js";

function rig(id) {
  const doc = {activeElement:null};
  let dialog, time = 0, lost = 0, actions = 0;
  const button = (top,click) => ({
    offsetParent:{}, classList:{add(){},remove(){}}, click,
    focus(){doc.activeElement = this;},
    getBoundingClientRect: () => ({left:5,top,width:20,height:20}),
  });
  const first = button(5, () => {}), fly = button(55, () => {dialog = null;});
  const panel = {querySelectorAll: () => [first,fly]};
  dialog = panel;
  const poll = createFlightMenu({
    root: () => dialog, initial: () => first, doc,
    back: () => {dialog = null;}, pause: () => {dialog = dialog ? null : panel;},
    lost(){lost++;}, action(){actions++;},
  });
  const pad = {id,connected:true,mapping:"standard",index:2,axes:[0,0,0,0]};
  return {doc,fly, pad, get lost(){return lost;}, get actions(){return actions;},
    setDialog(open) { dialog = open ? panel : null; },
    get open(){ return dialog !== null; },
    step(indices = [], focused = true) {
      pad.buttons = Array.from({length:17}, (_,i) => Number(indices.includes(i)));
      return poll([pad], time += 16, focused);
    },
  };
}
for (const id of ["Standard", "8BitDo SN30"]) {
  test(id + " navigates, launches, pauses and requires neutral before flying", () => {
    const r = rig(id);
    r.step();
    r.step([13]);
    assert.equal(r.doc.activeElement, r.fly);
    const confirm = id === "Standard" ? 0 : 1;
    assert.equal(faceIndex(id,"A"),confirm);
    assert.equal(r.step([confirm]),null);
    assert.equal(r.step([confirm,7]),null);
    assert.equal(r.step(),r.pad);
    r.step([2]); r.step([2]);
    assert.equal(r.actions,1);
    assert.equal(r.step([9]),null);
    r.step();
    assert.equal(r.step([faceIndex(id,"B")]),null);
    assert.equal(r.step(),r.pad);
    r.step([7]);
    r.pad.connected = false;
    assert.equal(r.step(),null);
    r.step();
    assert.equal(r.lost,1);
  });
}
test("a background controller cannot confirm or advance until released", () => {
  const r = rig("Standard");
  r.step([13],false);
  r.step([0],false);
  r.step([0]);
  assert.equal(r.doc.activeElement,null);
  r.step();
  assert.ok(r.doc.activeElement);
});

test("keyboard pause and resume also require a neutral pad before changing control", () => {
  const r = rig("Standard");
  r.setDialog(false);
  r.step();
  r.step([13]);
  r.setDialog(true);
  r.step([13,9]);
  assert.equal(r.open, true);
  r.step();
  r.step([7]);
  r.setDialog(false);
  assert.equal(r.step([7]), null);
  assert.equal(r.step(), r.pad);
});

test("resuming with Start retains disconnect protection even at hands-off trim", () => {
  const r = rig("Standard");
  r.step(); r.step([9]); r.step();
  r.step([7]); r.step(); r.step([9]); r.step();
  assert.equal(r.open, true);
  r.step([9]); r.step();
  assert.equal(r.open, false);
  r.pad.connected = false;
  r.step(); r.step();
  assert.equal(r.lost, 1);
});
