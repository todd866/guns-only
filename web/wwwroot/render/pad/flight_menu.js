// One poll per animation frame, even while authority time is stopped. A held
// confirmation, direction or trigger must not carry into the next cockpit.
import { createMenuPad } from "./gamepad_menu.js";

export const buttonDown = (pad, i) => {
  const b = pad?.buttons?.[i];
  return b?.pressed === true || (b?.value ?? b ?? 0) > 0.5;
};

export function padAtRest(pad) {
  return !pad || (Array.from(pad.buttons ?? []).every(b =>
    !b?.pressed && (b?.value ?? b ?? 0) <= 0.12)
    && Array.from(pad.axes ?? []).slice(0, 4).every(value => Math.abs(value) <= 0.15));
}

export function createFlightMenu({ root, initial, back, pause, action, lost, doc = globalThis.document }) {
  const menu = createMenuPad({ root, initial, back, doc, requirePad: true });
  let previous = new Set();
  let index = null;
  let wait = true;
  let flew = false;
  let lastDialog;
  return function poll(pads, now, focused = true) {
    const pad = Array.from(pads ?? []).find(p => p?.connected && p.mapping === "standard");
    let dialog = root();
    if (!focused || !pad || pad.index !== index) {
      if (!dialog && flew) lost?.();
      dialog = root();
      flew = false;
      wait = true;
      previous.clear();
      index = pad?.index ?? null;
      menu([], now);
      if (!focused || !pad) return null;
    }
    // Menus can change between polls via keyboard, touch or the simulation.
    if (dialog !== lastDialog) {
      wait = true;
      lastDialog = dialog;
    }
    const held = new Set(Array.from(pad.buttons, (_, i) => i).filter(i => buttonDown(pad, i)));
    const edge = i => held.has(i) && !previous.has(i);
    if (wait && padAtRest(pad)) wait = false;
    const start = edge(9);
    if (wait) {
      previous = held;
      return null;
    }
    if (dialog) {
      if (start) pause();
      else menu([pad], now);
      if (root() !== dialog) {
        wait = true;
        // A pilot who resumes at neutral still needs a pause on disconnect.
        flew = !root();
      }
    } else {
      menu([pad], now);
      if (start) pause();
      else for (const i of held) {
        if (edge(i)) action?.(i, pad);
        if (root()) break;
      }
      if (root()) wait = true;
      else if (!padAtRest(pad)) flew = true;
    }
    previous = held;
    return dialog || wait ? null : pad;
  };
}
