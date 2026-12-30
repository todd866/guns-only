// Reports what the player's hands are doing. What any of it means is decided in the game.
// The bits are those of guns_core::input.
const PAD = 1, KEYBOARD = 3, TOUCH = 4;
const A = 0;

const KEYS = {
  ArrowUp: 0, ArrowDown: 1, ArrowLeft: 2, ArrowRight: 3, KeyA: 4, KeyD: 5, KeyW: 6, KeyS: 7, Space: 8,
  KeyG: 9, KeyH: 10, KeyR: 11, KeyT: 12, KeyC: 13, KeyP: 14, KeyI: 15, KeyJ: 16, KeyK: 17, KeyL: 18,
  KeyQ: 4, KeyE: 5, KeyX: 21, Tab: 22,
  Enter: 19, NumpadEnter: 19, Escape: 20,
};
// The browser's standard controller, button by button. The triggers, 6 and 7, are axes to the game.
const BUTTONS = [0, 1, 2, 3, 4, 5, null, null, 13, 12, 6, 7, 8, 9, 10, 11];

// A thumb on the glass, in CSS pixels, which are points: about a sixth of a millimetre on every phone.
/** A finger that has gone this far is flying. Before that it may be a tap. */
const SLIDE = 4;
/** And this far is all the way over: about 12 mm, where a thumb still bends without the hand moving. */
const REACH = 72;
/** A tap may wander this far, because fingers do, and take this long. */
const TAP = 12, TAP_MS = 450;

export class Controls {
  #codes = new Set();
  #keys = 0;
  #keysPressed = 0;
  #buttons = 0;
  /** Buttons held on every controller after the first, by its place in the browser's list. */
  #others = new Map();
  #device = 0;
  #axes = new Float32Array(9);
  #glass;
  /** Fingers on the picture in the order they came down. */
  #fingers = new Map();
  #taps = 0;
  /** Slower and faster: held now, and touched since the last picture, however shortly. */
  #speed = [0, 0];
  #speedTaps = [0, 0];
  /** Where a finger was last, -1..1 to the right and up. */
  #last = [0, 0];
  /** The lever at the edge of the glass, 0..1, while a finger has it, and where it was when that came down. */
  #lever = null;
  #leverWas = 0;
  /** A pause can take the page away before the browser reports the lift. */
  #onRelease = [];

  /** `glass` is what fingers fly on, and the two buttons change the speed. */
  constructor(target, glass, slower, faster) {
    this.#glass = glass;
    this.#feel(glass);
    this.#hold(slower, 0);
    this.#hold(faster, 1);
    // A phone says what it is before it is touched, so that the first words are about a thumb.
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
    // Not passive: refusing the touch is what stops the page from scrolling, zooming, selecting and going back.
    const on = (name, act) => glass.addEventListener(name, event => {
      if (event.cancelable) event.preventDefault();
      for (const touch of event.changedTouches) act(touch, event);
    }, { passive: false });
    on("touchstart", ({ identifier, clientX: x, clientY: y }, event) => {
      this.#device = TOUCH;
      const alone = event.touches.length === 1;
      // The first flies. One that comes down beside it looks round, and does not take over when the first lifts.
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
      // Drag the middle along behind, so that turning back acts at once.
      if (far > REACH) f.from = [x - dx * REACH / far, y - dy * REACH / far];
    });
    on("touchend", ({ identifier, clientX: x, clientY: y }, event) => {
      const f = this.#fingers.get(identifier);
      if (!this.#fingers.delete(identifier)) return;
      this.#last = this.#share([x, y]);
      if (f.tap && event.timeStamp - f.began < TAP_MS) this.#taps |= 1 << A;
    });
    // Safari's own name for a pinch.
    glass.addEventListener("gesturestart", event => event.preventDefault());
    on("touchcancel", ({ identifier }) => this.#fingers.delete(identifier));
  }

  #hold(button, way) {
    const letGo = () => { this.#speed[way] = 0; button.classList.remove("down"); };
    button.addEventListener("touchstart", event => {
      event.preventDefault();
      this.#device = TOUCH;
      this.#speed[way] = this.#speedTaps[way] = 1;
      button.classList.add("down");
      this.#fingers.forEach(f => { f.tap = false; });
    }, { passive: false });
    this.#onRelease.push(letGo);
    button.addEventListener("touchend", letGo);
    button.addEventListener("touchcancel", letGo);
  }

  /** A lever that a finger moves up and down, from wherever it is. `where` says where that is, 0..1. */
  slider(element, where) {
    const track = element.querySelector("i");
    let from = 0, finger = null;
    element.addEventListener("touchstart", event => {
      event.preventDefault();
      if (finger !== null) return;
      this.#device = TOUCH;
      const [touch] = event.changedTouches;
      [finger, from] = [touch.identifier, touch.clientY];
      this.#lever = this.#leverWas = where();
      this.#fingers.forEach(f => { f.tap = false; });
    }, { passive: false });
    element.addEventListener("touchmove", event => {
      event.preventDefault();
      const touch = [...event.changedTouches].find(t => t.identifier === finger);
      if (touch) this.#lever = Math.min(1, Math.max(0, this.#leverWas + (from - touch.clientY) / track.clientHeight));
    }, { passive: false });
    const release = () => {
      finger = null;
      this.#lever = null;
    };
    this.#onRelease.push(release);
    const letGo = event => {
      if ([...event.changedTouches].some(t => t.identifier === finger)) release();
    };
    element.addEventListener("touchend", letGo);
    element.addEventListener("touchcancel", letGo);
  }

  /** Where a finger has that lever, or nothing. */
  get lever() {
    return this.#lever;
  }

  /** A button of the page that is one of a controller's, by its bit. */
  press(element, bit) {
    element.addEventListener("touchstart", event => {
      event.preventDefault();
      this.#device = TOUCH;
      this.#taps |= 1 << bit;
      element.classList.add("down");
      this.#fingers.forEach(f => { f.tap = false; });
    }, { passive: false });
    const letGo = () => element.classList.remove("down");
    this.#onRelease.push(letGo);
    for (const end of ["touchend", "touchcancel"]) element.addEventListener(end, letGo);
  }

  /** Where a finger was last, and whether that was a tap which nobody has read yet. */
  get lifted() {
    return { at: this.#last, tap: !!(this.#taps & 1 << A) };
  }

  /** Whether the game is played with fingers now. */
  get touched() {
    return this.#device === TOUCH;
  }

  #share([x, y]) {
    return [2 * x / this.#glass.clientWidth - 1, 1 - 2 * y / this.#glass.clientHeight];
  }

  /** The fingers as the game's two sticks, two triggers and a place. Returns the buttons they hold. */
  #readGlass(axes) {
    const stick = f => [(f.at[0] - f.from[0]) / REACH, (f.from[1] - f.at[1]) / REACH];
    const fingers = [...this.#fingers.values()];
    const [first, second] = [fingers.find(f => f.flies), fingers.find(f => !f.flies)];
    if (first?.sliding) axes.set(stick(first), 0);
    if (second?.sliding) axes.set(stick(second), 2);
    if (first) this.#last = this.#share(first.at);
    axes.set([...this.#speed.map((held, i) => held || this.#speedTaps[i]), ...this.#last, first?.sliding ? 1 : 0], 4);
    this.#speedTaps = [0, 0];
    return first && !first.sliding ? 1 << A : 0;
  }

  release() {
    this.#codes.clear();
    this.#keys = this.#keysPressed = this.#taps = 0;
    for (const letGo of this.#onRelease) letGo();
    this.#speedTaps = [0, 0];
    this.#fingers.clear();
  }

  /** The controls for one picture. A press is reported once. */
  read() {
    const pads = [...navigator.getGamepads?.() ?? []].filter(p => p?.connected && p.mapping === "standard");
    const pad = pads[0];
    let buttons = 0;
    const axes = this.#axes.fill(0);
    if (pad) {
      BUTTONS.forEach((bit, i) => { if (bit !== null && pad.buttons[i]?.pressed) buttons |= 1 << bit; });
      // Down is positive to a browser.
      axes.set([pad.axes[0], -pad.axes[1], pad.axes[2], -pad.axes[3], pad.buttons[6].value, pad.buttons[7].value]);
      if (buttons || axes.some(a => Math.abs(a) > 0.3)) this.#device = PAD;
    } else if (this.#device === PAD) {
      // It has gone. One picture with no device tells the game so, and it pauses.
      this.#device = 0;
    } else if (this.#device === 0 && this.#buttons) {
      this.#device = KEYBOARD;
    }
    // Anybody else's: which one, buttons held and gone down, sticks and triggers.
    const more = pads.slice(1, 4).flatMap(p => {
      let held = 0;
      BUTTONS.forEach((bit, i) => { if (bit !== null && p.buttons[i]?.pressed) held |= 1 << bit; });
      const down = held & ~(this.#others.get(p.index) ?? 0);
      this.#others.set(p.index, held);
      return [p.index, held, down, p.axes[0], -p.axes[1], p.axes[2], -p.axes[3], p.buttons[6].value, p.buttons[7].value];
    });
    let pressed = buttons & ~this.#buttons;
    if (this.#device === TOUCH) {
      pressed |= this.#taps;
      buttons |= this.#readGlass(axes);
    }
    this.#taps = 0;
    const keysPressed = this.#keysPressed;
    this.#buttons = buttons;
    this.#keysPressed = 0;
    return { device: this.#device, buttons, pressed, keys: this.#keys, keysPressed, axes, pads: pads.length, more: new Float32Array(more) };
  }
}
