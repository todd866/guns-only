import assert from "node:assert/strict";
import test from "node:test";
import { Controls } from "./controls.js";

globalThis.matchMedia = () => ({ matches: false });

function setup() {
  const target = new EventTarget();
  return { target, controls: new Controls(target, new EventTarget(), new EventTarget(), new EventTarget()) };
}

function pad(index, a = false) {
  const buttons = Array.from({ length: 16 }, (_, i) => ({ pressed: i === 0 && a, value: 0 }));
  return { index, connected: true, mapping: "standard", axes: [0, 0, 0, 0], buttons };
}

test("a held button stays with its player when another pad goes away", t => {
  let pads = [pad(0, true), pad(1, true)];
  t.after(() => { delete navigator.getGamepads; });
  navigator.getGamepads = () => pads;
  const { controls } = setup();
  const first = controls.read();
  const id = first.more[0];
  assert.equal(first.device, 1);
  assert.deepEqual([...first.more.slice(1, 3)], [1, 1]);
  pads[0] = null;
  const alone = controls.read();
  assert.deepEqual([alone.device, alone.buttons, alone.pressed, alone.pads], [0, 0, 0, 1]);
  assert.deepEqual([...alone.more.slice(0, 3)], [id, 1, 0]);
  pads[0] = pad(0, true);
  const back = controls.read();
  assert.equal(back.pressed, 1);
  assert.deepEqual([...back.more.slice(0, 3)], [id, 1, 0]);
  pads[1] = null;
  controls.read();
  pads[1] = pad(1, true);
  const replacement = controls.read();
  assert.notEqual(replacement.more[0], id);
  assert.equal(replacement.more[2], 1);
});

test("a lower browser index cannot displace the pilot", t => {
  let pads = [null, pad(1, true)];
  t.after(() => { delete navigator.getGamepads; });
  navigator.getGamepads = () => pads;
  const { controls } = setup();
  controls.read();
  pads[0] = pad(0);
  const frame = controls.read();
  assert.deepEqual([frame.buttons, frame.pressed, frame.more[1]], [1, 0, 0]);
});

test("a replacement between frames cannot carry over a burst or steering", t => {
  const { controls, target } = setup();
  let pilot = pad(0, true);
  navigator.getGamepads = () => [pilot];
  t.after(() => { delete navigator.getGamepads; });
  assert.equal(controls.read().pressed, 1);
  for (const [index, id] of [[0, "new"], [0, "new"], [2, "other"]]) {
    if (pilot.id === id) target.dispatchEvent(Object.assign(new Event("gamepaddisconnected"), { gamepad: pilot }));
    pilot = { ...pad(index), id };
    pilot.buttons[5].pressed = true;
    pilot.axes[1] = 0.8;
    for (const value of [0.9, 0.25, 1]) {
      pilot.buttons[7].value = value;
      const frame = controls.read();
      assert.equal(frame.buttons | frame.pressed, 0);
      assert.ok(frame.axes.every(v => v === 0));
    }
    pilot = { ...pad(index), id };
    controls.read();
    pilot.buttons[5].pressed = true;
    assert.equal(controls.read().pressed, 1 << 5);
  }
});

test("a replacement guest has a new identity and waits for neutral", t => {
  const { controls, target } = setup();
  const pads = [pad(0, true), pad(1, true)];
  navigator.getGamepads = () => pads;
  t.after(() => { delete navigator.getGamepads; });
  const first = controls.read().more[0];
  target.dispatchEvent(Object.assign(new Event("gamepaddisconnected"), { gamepad: pads[1] }));
  pads[1] = pad(1, true);
  const next = controls.read();
  assert.notEqual(next.more[0], first);
  assert.deepEqual([...next.more.slice(1, 3)], [0, 0]);
  assert.deepEqual([next.buttons, next.pressed], [1, 0]);
  pads[1] = pad(1);
  controls.read();
  pads[1] = pad(1, true);
  assert.deepEqual([...controls.read().more.slice(0, 3)], [next.more[0], 1, 1]);
});
