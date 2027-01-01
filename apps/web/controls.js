// Bits match guns_core::input.
const PAD = 1, KEYBOARD = 3, TOUCH = 4;
const A = 0, LB = 4, RB = 5;

const KEYS = {
  ArrowUp: 0, ArrowDown: 1, ArrowLeft: 2, ArrowRight: 3, KeyA: 4, KeyD: 5, KeyW: 6, KeyS: 7, Space: 8,
  KeyG: 9, KeyH: 10, KeyR: 11, KeyT: 12, KeyC: 13, KeyP: 14, KeyI: 15, KeyJ: 16, KeyK: 17, KeyL: 18,
  KeyQ: 4, KeyE: 5, KeyX: 21, Tab: 22, ShiftLeft: 23, ShiftRight: 23,
  Enter: 19, NumpadEnter: 19, Escape: 20,
  Digit1: 24, Digit2: 25, Digit3: 26, KeyB: 27, BracketLeft: 28, BracketRight: 29, KeyV: 30, KeyZ: 31,
  Digit8: 24, Digit9: 25, Digit0: 26, Numpad1: 24, Numpad2: 25, Numpad3: 26,
};
// Standard gamepad. Triggers 6 and 7 are axes.
const BUTTONS = [0, 1, 2, 3, 4, 5, null, null, 13, 12, 6, 7, 8, 9, 10, 11];

function padButtons({ buttons }) {
  let held = 0;
  BUTTONS.forEach((bit, i) => { if (bit !== null && buttons[i]?.pressed) held |= 1 << bit; });
  return held;
}

// Browser sticks are positive down.
function padAxes({ axes: [x, y, u, v], buttons }) {
  return [x, -y, u, -v, buttons[6].value, buttons[7].value];
}

// CSS pixels and milliseconds.
const SLIDE = 4, REACH = 72, TAP = 12, TAP_MS = 450;

function onLift(element, action) {
  for (const type of ["touchend", "touchcancel"]) element.addEventListener(type, action);
}

export class Controls {
  #codes = new Set();
  #keys = 0;
  #keysPressed = 0;
  #buttons = 0;
  #rest = false;
  #blocked = new Set();
  #primary;
  #used = new Set();
  #lost = new Set();
  #others = new Map();
  #device = 0;
  #axes = new Float32Array(9);
  #glass;
  fighting = false;
  tilted = false;
  #fingers = new Map();
  #taps = 0;
  #held = [0, 0, 0];
  #speedTaps = [0, 0]; // Brake is hold only.
  // Last touch, -1..1 right and up.
  #last = [0, 0];
  #lever = null;
  #lastLever = null;
  // Blur can swallow touchend.
  #releaseTouches = [];

  constructor(target, glass, slower, faster, brake) {
    this.#glass = glass;
    target.addEventListener("gamepaddisconnected", event => this.#lost.add(event.gamepad.index));
    this.#feel(glass);
    this.#hold(slower, 0);
    this.#hold(faster, 1);
    if (brake) this.#hold(brake, 2);
    if (matchMedia("(pointer: coarse)").matches) this.#device = TOUCH;
    target.addEventListener("keydown", event => {
      // A Command shortcut can swallow the key-up for a held trigger.
      if (event.metaKey) {
        this.#codes.clear();
        this.#keys = this.#keysPressed = 0;
        return;
      }
      const bit = KEYS[event.code];
      if (bit === undefined || event.ctrlKey || event.altKey) return;
      event.preventDefault();
      if (event.repeat) return;
      this.#codes.add(event.code);
      this.#keysPressed |= (1 << bit) & ~this.#keys;
      this.#keys |= 1 << bit;
      this.#device = KEYBOARD;
    });
    target.addEventListener("keyup", event => {
      if (!this.#codes.delete(event.code)) return;
      this.#keys = 0;
      for (const code of this.#codes) this.#keys |= 1 << KEYS[code];
    });
  }

  #feel(glass) {
    const on = (name, act) => glass.addEventListener(name, event => {
      if (event.cancelable) event.preventDefault();
      for (const touch of event.changedTouches) act(touch, event);
    }, { passive: false });
    on("touchstart", ({ identifier, clientX: x, clientY: y }, event) => {
      this.#device = TOUCH;
      const alone = event.touches.length === 1;
      // Only the first finger flies.
      const flies = ![...this.#fingers.values()].some(f => f.flies);
      this.#fingers.set(identifier, { from: [x, y], at: [x, y], began: event.timeStamp, flies, sliding: false, tap: alone });
      if (!alone) this.#fingers.forEach(f => { f.tap = false; });
    });
    on("touchmove", ({ identifier, clientX: x, clientY: y }) => {
      const f = this.#fingers.get(identifier);
      if (!f) return;
      f.at = [x, y];
      const [dx, dy] = [x - f.from[0], y - f.from[1]];
      const far = Math.hypot(dx, dy);
      f.sliding ||= far >= SLIDE;
      f.tap &&= far <= TAP;
      // Roll and pitch reach their stops independently.
      if (f.flies && this.fighting && !this.tilted) {
        f.from[0] = Math.max(x - REACH, Math.min(x + REACH, f.from[0]));
        f.from[1] = Math.max(y - REACH, Math.min(y + REACH, f.from[1]));
      } else if (far > REACH) {
        f.from = [x - dx * REACH / far, y - dy * REACH / far];
      }
    });
    on("touchend", ({ identifier, clientX: x, clientY: y }, event) => {
      const f = this.#fingers.get(identifier);
      if (!this.#fingers.delete(identifier)) return;
      this.#last = this.#share([x, y]);
      // The last move can arrive with the lift.
      const steered = f.sliding || Math.hypot(x - f.from[0], y - f.from[1]) >= SLIDE;
      if (f.tap && !(this.fighting && steered) && event.timeStamp - f.began < TAP_MS) this.#taps |= 1 << A;
    });
    glass.addEventListener("gesturestart", event => event.preventDefault());
    on("touchcancel", ({ identifier }) => this.#fingers.delete(identifier));
  }

  #holdControl() {
    this.#device = TOUCH;
    this.#fingers.forEach(f => { f.tap = false; });
  }

  #hold(button, way) {
    const held = new Set();
    const reset = () => {
      held.clear();
      this.#held[way] = 0;
      button.classList.remove("down");
    };
    this.#releaseTouches.push(reset);
    const letGo = event => {
      for (const touch of event.changedTouches) held.delete(touch.identifier);
      if (held.size) return;
      reset();
      if (way < 2 && event.type === "touchcancel") this.#speedTaps[way] = 0;
    };
    button.addEventListener("touchstart", event => {
      event.preventDefault();
      for (const touch of event.changedTouches) held.add(touch.identifier);
      this.#held[way] = 1;
      if (way < 2) this.#speedTaps[way] = 1;
      button.classList.add("down");
      this.#holdControl();
    }, { passive: false });
    onLift(button, letGo);
  }

  slider(element, where, tapStop) {
    const track = element.querySelector("i");
    let from, down = null, tap, top;
    this.#releaseTouches.push(() => { down = null; });
    element.addEventListener("touchstart", event => {
      event.preventDefault();
      if (down) return;
      const [touch] = event.changedTouches;
      down = { id: touch.identifier, x: touch.clientX, y: touch.clientY, time: event.timeStamp };
      tap = this.fighting;
      top = track.getBoundingClientRect().top;
      this.#lever = from = this.#lastLever ?? where();
      this.#lastLever = null;
      this.#holdControl();
    }, { passive: false });
    const sample = event => {
      const touch = [...event.changedTouches].find(t => t.identifier === down?.id);
      if (!touch) return false;
      const dy = down.y - touch.clientY;
      tap &&= Math.hypot(down.x - touch.clientX, dy) < SLIDE;
      const h = track.clientHeight, y = touch.clientY - top;
      const at = this.#lever = Math.min(1, Math.max(0, from + dy / h));
      // Rebase only past the rail.
      if (this.fighting && !tap && (at === 1 && y < 0 || at === 0 && y > h)) {
        from = at;
        down.y = touch.clientY;
      }
      return true;
    };
    element.addEventListener("touchmove", event => {
      event.preventDefault();
      sample(event);
    }, { passive: false });
    const letGo = event => {
      if (!sample(event)) return;
      if (this.fighting && event.type === "touchend") {
        this.#lastLever = tap && event.timeStamp - down.time < TAP_MS
          ? tapStop(from, down.y - top, track.clientHeight) : this.#lever;
      }
      down = this.#lever = null;
    };
    onLift(element, letGo);
  }

  get lever() {
    return this.#lever;
  }

  press(element, bit) {
    element.addEventListener("touchstart", event => {
      event.preventDefault();
      this.#taps |= 1 << bit;
      element.classList.add("down");
      this.#holdControl();
    }, { passive: false });
    const letGo = () => element.classList.remove("down");
    this.#releaseTouches.push(letGo);
    onLift(element, letGo);
  }

  /** Last lift and any unread tap. */
  get lifted() {
    return { at: this.#last, tap: !!(this.#taps & 1 << A) };
  }

  get touched() {
    return this.#device === TOUCH;
  }

  #share([x, y]) {
    return [2 * x / this.#glass.clientWidth - 1, 1 - 2 * y / this.#glass.clientHeight];
  }

  #readGlass(axes) {
    const stick = f => [(f.at[0] - f.from[0]) / REACH, (f.from[1] - f.at[1]) / REACH];
    const fingers = [...this.#fingers.values()];
    const [first, second] = [fingers.find(f => f.flies), fingers.find(f => !f.flies)];
    if (first?.sliding) axes.set(stick(first), 0);
    if (second?.sliding) axes.set(stick(second), 2);
    if (first) this.#last = this.#share(first.at);
    axes.set([...this.#speedTaps.map((tap, i) => tap || this.#held[i]), ...this.#last, first?.sliding ? 1 : 0], 4);
    this.#speedTaps.fill(0);
    const brake = this.fighting && this.#held[2] ? 1 << LB : 0;
    return brake | (first && !first.sliding ? 1 << A : 0);
  }

  release() {
    this.#rest = true;
    this.#codes.clear();
    this.#keys = this.#keysPressed = this.#taps = 0;
    for (const reset of this.#releaseTouches) reset();
    this.#speedTaps.fill(0);
    this.#lever = this.#lastLever = null;
    this.#fingers.clear();
  }

  /** One frame consumes each press once. */
  read(active = true) {
    const connected = [...navigator.getGamepads?.() ?? []].filter(p => p?.connected && p.mapping === "standard");
    const present = index => connected.some(p => p.index === index);
    for (const index of this.#others.keys()) if (!present(index)) this.#others.delete(index);
    // Keep an empty pilot seat until a new pad arrives. The game decides who flies.
    const pilot = connected.find(p => p.index === this.#primary?.index)
      ?? connected.find(p => !this.#others.has(p.index));
    const pads = connected.map(p => {
      const { index } = p, axes = padAxes(p), held = padButtons(p);
      const last = p === pilot ? this.#primary : this.#others.get(index);
      // A replacement may arrive between samples, even at the same browser index.
      if (last && (last.index !== index || last.model !== p.id || this.#lost.has(index))) {
        this.#blocked.add(index);
        this.#others.delete(index);
      }
      // Tabs may skip every frame between blur and focus.
      if (!active || this.#rest) this.#blocked.add(index);
      if (this.#blocked.has(index)) {
        if (active && !held && axes.every((a, i) => Math.abs(a) <= (i < 4 ? .2 : .05))) this.#blocked.delete(index);
        return { index, model: p.id, held: 0, axes: axes.fill(0) };
      }
      return { index, model: p.id, held, axes };
    });
    this.#rest = false;
    this.#lost.clear();
    this.#primary = pilot && { index: pilot.index, model: pilot.id };
    const pad = pads.find(p => p.index === pilot?.index);
    let buttons = 0;
    const axes = this.#axes.fill(0);
    if (pad) {
      buttons = pad.held;
      axes.set(pad.axes);
      if (buttons || axes.some(a => Math.abs(a) > 0.3)) this.#device = PAD;
    } else if (this.#device === PAD) {
      // Report a disconnect for one frame to pause.
      this.#device = 0;
    }
    // Keep each guest's identity and press history across gaps in the browser list.
    const more = pads.filter(p => p !== pad).slice(0, 3).flatMap(({ index, model, held, axes }) => {
      let other = this.#others.get(index);
      if (!other) {
        // The browser gives a replacement the old number. The game must see somebody new.
        let id = index;
        while (this.#used.has(id)) id += 16;
        this.#used.add(id);
        other = { id, index, model, buttons: 0 };
      }
      const down = held & ~other.buttons;
      other.buttons = held;
      this.#others.set(index, other);
      return [other.id, held, down, ...axes];
    });
    let pressed = buttons & ~this.#buttons;
    this.#buttons = buttons;
    if (this.#device === TOUCH) {
      pressed |= this.#taps;
      // A gun tap between frames is one press.
      if (this.fighting && this.#speedTaps[1] && !this.#held[1]) {
        pressed |= 1 << RB;
        this.#speedTaps[1] = 0;
      }
      buttons |= this.#readGlass(axes);
    }
    this.#taps = 0;
    const keysPressed = this.#keysPressed;
    this.#keysPressed = 0;
    const lever = this.#device === TOUCH ? this.#lever ?? this.#lastLever : null;
    this.#lastLever = null;
    return { device: this.#device, lever, buttons, pressed, keys: this.#keys, keysPressed, axes, pads: pads.length, more: new Float32Array(more) };
  }
}
