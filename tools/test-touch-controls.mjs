// Run with node tools/test-touch-controls.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { Controls } from "../apps/web/controls.js";

globalThis.matchMedia = () => ({ matches: false });

class Element extends EventTarget {
  #classes = new Set();
  clientWidth = 100;
  clientHeight = 100;
  classList = {
    add: name => this.#classes.add(name),
    remove: name => this.#classes.delete(name),
    contains: name => this.#classes.has(name),
  };
  querySelector() { return { clientHeight: this.clientHeight, getBoundingClientRect: () => ({ top: 0 }) }; }
}

const touch = (el, type, id, y = 0) => {
  const changedTouches = [{ identifier: id, clientX: 0, clientY: y }];
  const touches = type === "touchstart" || type === "touchmove" ? changedTouches : [];
  el.dispatchEvent(Object.assign(new Event(type, { cancelable: true }), { changedTouches, touches }));
};

const setup = () => {
  const [target, glass, slower, faster, lever, press] = Array.from({ length: 6 }, () => new Element());
  const controls = new Controls(target, glass, slower, faster);
  controls.slider(lever, () => 0.5);
  controls.press(press, 1);
  return { controls, target, slower, faster, lever, press };
};

test("slider release mid-drag ignores stale move and accepts fresh finger", () => {
  const { controls, lever } = setup();
  touch(lever, "touchstart", 1, 80);
  touch(lever, "touchmove", 1, 55);
  assert.equal(controls.lever, 0.75);
  controls.release();
  assert.equal(controls.lever, null);
  touch(lever, "touchmove", 1, 30);
  assert.equal(controls.lever, null);
  touch(lever, "touchstart", 2, 80);
  touch(lever, "touchend", 1, 30);
  touch(lever, "touchmove", 2, 55);
  assert.equal(controls.lever, 0.75);
});

test("slider clears on normal end and cancel", () => {
  const { controls, lever } = setup();
  for (const [id, end] of [[1, "touchend"], [2, "touchcancel"], [3, "touchend"]]) {
    touch(lever, "touchstart", id, 80);
    touch(lever, "touchmove", id, 55);
    assert.equal(controls.lever, 0.75);
    touch(lever, end, id, 55);
    assert.equal(controls.lever, null);
    touch(lever, "touchmove", id, 30);
    assert.equal(controls.lever, null);
  }
});

test("speed and press clean up down class on release, end, and cancel", () => {
  const { controls, slower, faster, press } = setup();
  const buttons = [slower, faster, press];
  const all = type => buttons.forEach((b, i) => touch(b, type, i + 1));
  // A touch the browser takes away is let go of, and does not count as a push on slower or faster.
  const finishes = [() => controls.release(), () => all("touchend"), () => all("touchcancel")];
  for (const finish of finishes) {
    all("touchstart");
    assert.ok(buttons.every(b => b.classList.contains("down")));
    finish();
    assert.ok(buttons.every(b => !b.classList.contains("down")));
    const frame = controls.read();
    assert.equal(frame.pressed, finish === finishes[0] ? 0 : 2);
    assert.deepEqual([...frame.axes.slice(4, 6)], finish === finishes[1] ? [1, 1] : [0, 0]);
    assert.deepEqual([...controls.read().axes.slice(4, 6)], [0, 0]);
  }
});

function keyboard() {
  const { controls, target } = setup();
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

test("overlapping keys hold the same control until the last key lifts", () => {
  const { down, up, check } = keyboard();
  for (const [a, b, bit] of [["KeyQ", "KeyA", 4], ["KeyD", "KeyE", 5], ["Enter", "NumpadEnter", 19]]) {
    for (const [first, last] of [[a, b], [b, a]]) {
      down(a); check(1 << bit, 1 << bit);
      down(b); check(1 << bit, 0);
      up(first); check(1 << bit, 0);
      up(last); check(0, 0);
    }
  }
});

test("a repeat after pause or a Command shortcut cannot restart a held input", () => {
  const { controls, down, up, check } = keyboard();
  for (const cancel of [() => controls.release(), () => down("MetaLeft", { metaKey: true })]) {
    down("KeyW"); down("Space"); cancel(); check(0, 0);
    down("Space", { repeat: true }); check(0, 0);
    up("Space"); down("Space"); up("Space"); check(0, 1 << 8);
    up("KeyW"); check(0, 0);
  }
});
