// Run with node --test tools/test-flight-keys.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { Controls } from "../apps/web/controls.js";

globalThis.matchMedia = () => ({ matches: false });
function keyboard() {
  const target = new EventTarget();
  const button = () => Object.assign(new EventTarget(), { classList: { remove() {} } });
  const controls = new Controls(target, new EventTarget(), button(), button());
  const send = (type, code, flags) => target.dispatchEvent(Object.assign(new Event(type, { cancelable: true }), { code }, flags));
  return {
    controls,
    down: (code, flags) => send("keydown", code, flags),
    up: code => send("keyup", code),
    check: (held, pressed) => {
      const { keys, keysPressed } = controls.read();
      assert.deepEqual([keys, keysPressed], [held, pressed]);
    },
  };
}

test("a rolling pull retains a brief shot and padlock press", () => {
  const { down, up, check } = keyboard();
  const turn = 2 | 8 | 64;
  down("ArrowDown"); down("ArrowRight"); down("KeyW");
  down("Space"); up("Space"); down("KeyT"); up("KeyT");
  check(turn, turn | 1 << 8 | 1 << 12);
  check(turn, 0);
});

test("overlapping aliases release only on the last physical key", () => {
  const { down, up, check } = keyboard();
  for (const [a, b, bit] of [["KeyQ", "KeyA", 4], ["KeyD", "KeyE", 5], ["ShiftRight", "ShiftLeft", 23], ["Enter", "NumpadEnter", 19]]) {
    down(a); check(1 << bit, 1 << bit);
    down(b); up(a); check(1 << bit, 0);
    up(b); check(0, 0);
  }
});

test("blur and system shortcuts cannot leave the gun firing", () => {
  const { down, up, controls, check } = keyboard();
  down("Space"); controls.release();
  down("Space", { repeat: true }); check(0, 0);
  down("Space"); check(1 << 8, 1 << 8);
  down("MetaLeft", { metaKey: true }); check(0, 0);
  down("Space", { metaKey: true }); up("Space"); check(0, 0);
});

function touchControls(tapStop) {
  const element = () => Object.assign(new EventTarget(), {
    clientWidth: 852, clientHeight: 393, querySelector: () => ({ clientHeight: 100, getBoundingClientRect: () => ({ top: 150 }) }),
    classList: { add() { this.down = true; }, remove() { this.down = false; } },
  });
  const [glass, lock, gun, lever, brake] = Array.from({ length: 5 }, element);
  const controls = new Controls(new EventTarget(), glass, lock, gun, brake);
  controls.slider(lever, () => 0.5, tapStop);
  function touch(el, type, identifier, clientY = 200, clientX = 120) {
    const touches = [{ identifier, clientX, clientY }];
    el.dispatchEvent(Object.assign(new Event("touch" + type, { cancelable: true }), { changedTouches: touches, touches }));
  }
  return { controls, glass, lock, gun, lever, brake, touch };
}

test("losing focus during a firing turn releases all fingers and permits a fresh throttle drag", () => {
  const { controls, glass, gun, lever, touch } = touchControls();
  touch(glass, "start", 1); touch(glass, "move", 1, 250, 170);
  touch(lever, "start", 2); touch(lever, "move", 2, 150);
  touch(gun, "start", 3);
  const { axes } = controls.read();
  assert.ok(axes[0] > 0.6 && axes[1] < -0.6 && axes[5] === 1);
  assert.equal(controls.lever, 1);
  controls.release();
  assert.equal(controls.lever, null);
  assert.equal(gun.classList.down, false);
  assert.deepEqual([...controls.read().axes.slice(0, 6)], [0, 0, 0, 0, 0, 0]);
  touch(lever, "start", 4); touch(lever, "move", 4, 225);
  touch(lever, "end", 2);
  assert.equal(controls.lever, 0.25);
  touch(lever, "end", 4);
  assert.equal(controls.lever, null);
});

test("rolling through a hard pull leaves pitch and the original centre alone", () => {
  const { controls, glass, touch } = touchControls();
  controls.fighting = true;
  touch(glass, "start", 1);
  function stick(dx, dy) {
    touch(glass, "move", 1, 200 + dy, 120 + dx);
    return Array.from(controls.read().axes.slice(0, 2));
  }
  assert.deepEqual(stick(0, 72), [0, -1]);
  for (const side of [1, -1]) {
    const corner = stick(side * 72, 72);
    assert.deepEqual(stick(0, 72), [0, -1]);
    assert.deepEqual(corner, [side, -1]);
    assert.deepEqual(stick(0, 0), [0, 0]);
  }
  assert.deepEqual(stick(96, 36), [1, -0.5]);
  assert.deepEqual(stick(78, 36), [0.75, -0.5]);
  touch(glass, "end", 1, 236, 198);
  const released = controls.read();
  assert.deepEqual([...released.axes.slice(0, 2)], [0, 0]);
  assert.equal(released.pressed, 0);
});

test("looking round, tilting and free flight keep their circular travel", () => {
  for (const mode of ["look", "tilt", "free"]) {
    const { controls, glass, touch } = touchControls();
    controls.fighting = mode !== "free";
    controls.tilted = mode === "tilt";
    if (mode === "look") touch(glass, "start", 1);
    touch(glass, "start", 2);
    touch(glass, "move", 2, 272, 192);
    const at = mode === "look" ? 2 : 0;
    const [x, y] = controls.read().axes.slice(at, at + 2);
    assert.ok(Math.abs(x - Math.SQRT1_2) < 1e-6 && Math.abs(y + Math.SQRT1_2) < 1e-6, mode);
    controls.release();
  }
});

test("reverse from beyond both power stops without letting go of the stick", () => {
  const { controls, glass, lever, touch } = touchControls(() => assert.fail("a drag is not a tap"));
  controls.fighting = true;
  touch(glass, "start", 1); touch(glass, "move", 1, 250, 170);
  for (const sign of [-1, 1]) {
    const end = 200 + sign * 50;
    touch(lever, "start", 2, 200);
    for (const over of [12, 36]) {
      touch(lever, "move", 2, end + sign * over);
      assert.equal(controls.read().lever, 0.5 - sign * 0.5);
    }
    touch(lever, "move", 2, end + sign * 11);
    const first = controls.read();
    assert.equal(first.lever, 0.5 - sign * 0.25);
    assert.ok(first.axes[0] > 0.6 && first.axes[1] < -0.6);
    touch(lever, "end", 2, end - sign * 14);
    assert.equal(controls.read().lever, 0.5);
    assert.equal(controls.read().lever, null);
    // No intervening animation frame. Only the last command should survive.
    touch(lever, "start", 3, 200);
    touch(lever, "move", 3, end + sign * 36);
    touch(lever, "end", 3, end + sign * 11);
    assert.equal(controls.read().lever, 0.5 - sign * 0.25);
    assert.equal(controls.read().lever, null);
  }
  touch(glass, "end", 1, 250, 170);
});

test("a throttle stop or a flick between pictures survives once, with the stick still held", () => {
  const { controls, glass, lever, touch } = touchControls((from, down, height) => {
    assert.deepEqual([from, down, height], [0.5, 0, 100]);
    return 1;
  });
  controls.fighting = true;
  touch(glass, "start", 1); touch(glass, "move", 1, 250, 170);
  touch(lever, "start", 2, 150); touch(lever, "end", 2, 150);
  const sample = controls.read();
  assert.equal(sample.lever, 1);
  assert.ok(sample.axes[0] > 0.6 && sample.axes[1] < -0.6);
  assert.equal(controls.read().lever, null);
  touch(lever, "start", 3); touch(lever, "end", 3, 175);
  assert.equal(controls.read().lever, 0.75);
  touch(lever, "start", 4, 150); touch(lever, "move", 4, 210); touch(lever, "end", 4, 150);
  assert.equal(controls.read().lever, 0.5);
  touch(lever, "start", 5, 150); touch(lever, "cancel", 5, 150);
  assert.equal(controls.read().lever, null);
  touch(lever, "start", 6); touch(lever, "end", 6, 150);
  controls.release();
  assert.equal(controls.read().lever, null);
});

test("a gun tap between pictures is one press and keeps the throttle alone", () => {
  const { controls, gun, touch } = touchControls();
  controls.fighting = true;
  const read = () => {
    const { pressed, buttons, axes } = controls.read();
    return [pressed, buttons, axes[5]];
  };
  touch(gun, "start", 1); touch(gun, "end", 1);
  assert.deepEqual(read(), [1 << 5, 0, 0]);
  assert.deepEqual(read(), [0, 0, 0]);
  touch(gun, "start", 2); touch(gun, "cancel", 2);
  assert.deepEqual(read(), [0, 0, 0]);
  touch(gun, "start", 3);
  assert.deepEqual(read(), [0, 0, 1]);
  touch(gun, "end", 3);
  assert.deepEqual(read(), [0, 0, 0]);
  controls.fighting = false;
  touch(gun, "start", 4); touch(gun, "end", 4);
  assert.deepEqual(read(), [0, 0, 1]);
});

test("cancelled touches cannot queue a shot or lock, and a second finger cannot release the gun", () => {
  const { controls, gun, lock, touch } = touchControls();
  touch(gun, "start", 1); touch(lock, "start", 2);
  touch(gun, "cancel", 1); touch(lock, "cancel", 2);
  assert.deepEqual([...controls.read().axes.slice(4, 6)], [0, 0]);
  touch(gun, "start", 3); touch(gun, "start", 4);
  controls.read();
  touch(gun, "end", 4);
  assert.equal(controls.read().axes[5], 1);
  touch(gun, "end", 3);
  assert.equal(controls.read().axes[5], 0);
  touch(lock, "start", 5); touch(lock, "end", 5);
  assert.equal(controls.read().axes[4], 1);
  assert.equal(controls.read().axes[4], 0);
});

test("a fine steering correction cannot also pause the fight", () => {
  const { controls, glass, touch } = touchControls();
  controls.fighting = true;
  for (const dx of [4, 8, 12]) {
    touch(glass, "start", 1);
    touch(glass, "move", 1, 200, 120 + dx);
    assert.ok(controls.read().axes[0] > 0);
    touch(glass, "move", 1, 200, 120);
    touch(glass, "end", 1);
    assert.equal(controls.read().pressed, 0, "returning to centre after " + dx);
  }
  touch(glass, "start", 2); touch(glass, "end", 2, 208);
  assert.equal(controls.read().pressed, 0, "last movement arrived with release");
  touch(glass, "start", 3); touch(glass, "end", 3, 202);
  assert.equal(controls.read().pressed, 1, "deliberate pause");
  controls.fighting = false;
  touch(glass, "start", 4); touch(glass, "move", 4, 208); touch(glass, "end", 4, 208);
  assert.equal(controls.read().pressed, 1, "menu taps retain their tolerance");
});

test("a throttle stop between frames works while braking, including overlapping number keys", () => {
  const { down, up, check } = keyboard();
  const brake = 1 << 27;
  for (const [a, b, pad, bit] of [["Digit1", "Digit8", "Numpad1", 24], ["Digit2", "Digit9", "Numpad2", 25], ["Digit3", "Digit0", "Numpad3", 26]]) {
    down("KeyB"); down(a); up(a); check(brake, brake | 1 << bit);
    down(b); down(pad); check(brake | 1 << bit, 1 << bit);
    up(b); check(brake | 1 << bit, 0);
    up("KeyB"); up(pad); check(0, 0);
    down(a, {metaKey: true}); check(0, 0);
  }
});

test("a brake hold leaves the stick and power alone and ends on cancellation or blur", () => {
  const { controls, glass, brake, touch } = touchControls();
  controls.fighting = true;
  touch(glass, "start", 1, 250);
  touch(glass, "move", 1, 289);
  touch(brake, "start", 2);
  touch(brake, "start", 3);
  touch(brake, "end", 2);
  const held = controls.read();
  assert.equal(held.buttons, 1 << 4);
  assert.equal(held.lever, null);
  assert.ok(held.axes[1] < -0.5);
  assert.deepEqual([...held.axes.slice(4, 6)], [0, 0]);
  touch(brake, "cancel", 3);
  assert.equal(controls.read().buttons, 0);
  assert.equal(brake.classList.down, false);
  touch(brake, "start", 4); controls.release();
  assert.equal(controls.read().buttons, 0);
  assert.equal(brake.classList.down, false);
});

test("both standard pads keep a brake hold separate from the triggers and report it once", t => {
  const { controls } = keyboard();
  const pads = [0, 2].map(index => ({
    connected: true, mapping: "standard", index, axes: [0.5, -1, 0.25, 0.5],
    buttons: Array.from({ length: 16 }, (_, i) => ({ pressed: i === 4 || i === 7, value: i === 7 ? 0.75 : 0 })),
  }));
  const original = Object.getOwnPropertyDescriptor(navigator, "getGamepads");
  Object.defineProperty(navigator, "getGamepads", { configurable: true, value: () => [pads[0], null, pads[1]] });
  t.after(() => {
    if (original) Object.defineProperty(navigator, "getGamepads", original);
    else delete navigator.getGamepads;
  });
  const axes = [0.5, 1, 0.25, -0.5, 0, 0.75];
  for (const pressed of [16, 0]) {
    const input = controls.read();
    assert.equal(input.buttons, 16);
    assert.equal(input.pressed, pressed);
    assert.deepEqual([...input.axes.slice(0, 6)], axes);
    assert.deepEqual([...input.more], [2, 16, pressed, ...axes]);
  }
  pads[0].buttons[4].pressed = false;
  const released = controls.read();
  assert.equal(released.buttons, 0);
  assert.equal(released.more[1], 16);
});

test("each pad must release its controls after a window switch", t => {
  const { controls } = keyboard();
  const pads = [0, 2].map(index => ({
    connected: true, mapping: "standard", index, axes: [0, -1, 0, 0],
    buttons: Array.from({ length: 16 }, (_, i) => ({ pressed: i === 0, value: Number(i === 7) })),
  }));
  const original = Object.getOwnPropertyDescriptor(navigator, "getGamepads");
  Object.defineProperty(navigator, "getGamepads", { configurable: true, value: () => pads });
  t.after(() => {
    if (original) Object.defineProperty(navigator, "getGamepads", original);
    else delete navigator.getGamepads;
  });
  assert.equal(controls.read().pressed, 1);
  controls.release();
  const quiet = input => {
    assert.equal(input.pads, 2);
    assert.equal(input.buttons | input.pressed, 0);
    assert.ok(input.axes.every(x => x === 0));
    assert.deepEqual([...input.more], [2, 0, 0, 0, 0, 0, 0, 0, 0]);
  };
  quiet(controls.read(false));
  for (const p of pads) p.buttons[0].pressed = false;
  quiet(controls.read());
  for (const p of pads) p.axes[1] = 0;
  quiet(controls.read());
  pads[1].buttons[7].value = 0;
  controls.read();
  pads[1].buttons[0].pressed = true;
  const next = controls.read();
  assert.equal(next.axes[5], 0);
  assert.equal(next.more[2], 1);
  pads[0].buttons[7].value = 0;
  controls.read();
  pads[0].buttons[7].value = 1;
  assert.equal(controls.read().axes[5], 1);
  // A hidden tab may never draw the intervening frame.
  controls.release();
  quiet(controls.read());
  pads[0].buttons[7].value = 0;
  pads[1].buttons[0].pressed = false;
  quiet(controls.read(false));
  pads[0].buttons[9].pressed = true;
  quiet(controls.read(false));
  quiet(controls.read());
  pads[0].buttons[9].pressed = false;
  controls.read();
  pads[0].buttons[9].pressed = true;
  assert.equal(controls.read().pressed, 1 << 12);
});

test("HUD dimmer taps leave a held pull alone", () => {
  const { down, up, check } = keyboard();
  down("ArrowDown");
  check(2, 2);
  for (const [key, bit] of [["BracketLeft", 28], ["BracketRight", 29]]) {
    down(key);
    down(key, { repeat: true });
    up(key);
    check(2, 1 << bit);
    check(2, 0);
  }
  up("ArrowDown");
  check(0, 0);
});
