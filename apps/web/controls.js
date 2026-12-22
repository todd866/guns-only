// Reports what the player's hands are doing. What any of it means is decided in the game.
// The bits are those of guns_core::input.
const PAD = 1, KEYBOARD = 3;

const KEYS = {
  ArrowUp: 0, ArrowDown: 1, ArrowLeft: 2, ArrowRight: 3, KeyA: 4, KeyD: 5, KeyW: 6, KeyS: 7, Space: 8,
  KeyG: 9, KeyH: 10, KeyR: 11, KeyT: 12, KeyC: 13, KeyP: 14, KeyI: 15, KeyJ: 16, KeyK: 17, KeyL: 18,
  Enter: 19, NumpadEnter: 19, Escape: 20,
};
// The browser's standard controller, button by button. The triggers, 6 and 7, are axes to the game.
const BUTTONS = [0, 1, 2, 3, 4, 5, null, null, 13, 12, 6, 7, 8, 9, 10, 11];

export class Controls {
  #keys = 0;
  #keysPressed = 0;
  #buttons = 0;
  #device = 0;
  #axes = new Float32Array(6);

  constructor(target) {
    target.addEventListener("keydown", event => {
      const bit = KEYS[event.code];
      if (bit === undefined || event.metaKey || event.ctrlKey || event.altKey) return;
      event.preventDefault();
      if (!event.repeat) this.#keysPressed |= 1 << bit;
      this.#keys |= 1 << bit;
      this.#device = KEYBOARD;
    });
    target.addEventListener("keyup", event => {
      const bit = KEYS[event.code];
      if (bit !== undefined) this.#keys &= ~(1 << bit);
    });
  }

  release() {
    this.#keys = this.#keysPressed = 0;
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
    const pressed = buttons & ~this.#buttons;
    const keysPressed = this.#keysPressed;
    this.#buttons = buttons;
    this.#keysPressed = 0;
    return { device: this.#device, buttons, pressed, keys: this.#keys, keysPressed, axes, pads: pads.length };
  }
}
