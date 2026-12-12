// Drive the main game's shell menus with a pad (owner, 6 Nov 2026: 8BitDo
// everywhere). The ready screen (picker / pause / debrief / intro) and the
// settings dialog become navigable with the same d-pad/stick + A/B grammar as
// rc/gamepad-menu.mjs, and Start works like Escape: pause in flight, resume
// from pause, close settings. A second pad's Start on the picker opens the
// split-screen 2P toy fight and seats player two (rc/join.mjs owns who counts
// as the second pad). While the toy-fight overlay is open it reads its own
// pads, so this module stands down entirely.
import {createMenuPad} from "../pad/gamepad_menu.js";
import {padAtRest} from "../pad/flight_menu.js";
import {joinPadIndex} from "../pad/join.js";
import {applyMenu} from "../split/toy_session.mjs";
import {FLIGHT_PAD} from "../pad/flight_layout.js";

/** Which shell surface the pad should drive. Toy fight open means none. */
export function shellMenuSurface({toyFightOpen, settingsOpen, readyOpen}) {
  if (toyFightOpen) return null;
  if (settingsOpen) return "settings";
  if (readyOpen) return "ready";
  return null;
}

/**
 * What a Start press means on a given surface. On the mission picker a second
 * pad's Start joins 2P; the first pad's Start is left alone there (A is the
 * launch button). Everywhere else Start is the Escape key: pause, resume,
 * close settings.
 */
export function startIntent({surface, readyMode, secondPad}) {
  if (surface === "ready" && readyMode === "program") {
    return secondPad ? "join2p" : null;
  }
  return "escape";
}

function startHeld(pad) {
  return (pad?.buttons?.[FLIGHT_PAD.START]?.value ?? 0) > 0.5
    || pad?.buttons?.[FLIGHT_PAD.START]?.pressed === true;
}

export function installShellMenuPad({
  readyScreen,
  settingsScreen,
  toyFight = null,
  pressEscape = () => {},
  pads = () => navigator.getGamepads?.() ?? [],
  raf = (fn) => requestAnimationFrame(fn),
  doc = globalThis.document,
} = {}) {
  const settingsOpen = () => settingsScreen?.classList.contains("visible") === true;
  const readyOpen = () => readyScreen?.classList.contains("visible") === true
    && readyScreen.inert !== true
    && readyScreen.getAttribute("aria-hidden") !== "true";
  const toyFightOpen = () => toyFight?.root != null && toyFight.root.hidden === false;
  const surface = () => shellMenuSurface({
    toyFightOpen: toyFightOpen(),
    settingsOpen: settingsOpen(),
    readyOpen: readyOpen(),
  });
  const modal = () => doc?.querySelector?.("dialog[open]");
  const back = () => {
    const dialog = modal();
    if (dialog) {
      if (dialog.requestClose) dialog.requestClose();
      else dialog.close();
    } else pressEscape();
  };
  const menuPad = createMenuPad({
    doc,
    requirePad: true,
    root: () => {
      if (modal()) return modal();
      const here = surface();
      if (here === "settings") return settingsScreen;
      if (here === "ready") return readyScreen;
      return null;
    },
    back,
    initial: () => {
      const here = surface();
      const usable = (el) => el && el.offsetParent !== null && !el.disabled && !el.hidden;
      if (here === "settings") {
        const close = settingsScreen?.querySelector("#settings-close");
        if (usable(close)) return close;
      } else if (here === "ready") {
        const f22Again = readyScreen?.dataset?.f22Result
          ? readyScreen.querySelector("#f22-again")
          : null;
        if (usable(f22Again)) return f22Again;
        const start = readyScreen?.querySelector("#ready-start");
        if (usable(start)) return start;
      }
      return null;
    },
  });
  const started = new Map();
  const armed = new Map();
  let lastSurface;
  function reset() {
    armed.clear();
    started.clear();
  }
  // A browser may suspend animation frames while backgrounded.
  doc?.defaultView?.addEventListener?.("blur", reset);
  doc?.defaultView?.addEventListener?.("gamepaddisconnected", ({gamepad}) => {
    armed.delete(gamepad.index);
    started.delete(gamepad.index);
  });
  const frame = (now) => {
    const live = doc?.hidden || doc?.hasFocus?.() === false ? []
      : Array.from(pads() ?? []).filter((pad) => pad?.connected && pad.mapping === "standard");
    const here = surface();
    const current = modal() ?? (here === "ready" ? "ready:" + readyScreen.dataset.mode : here);
    if (lastSurface !== current) reset();
    lastSurface = current;
    for (const [index, id] of armed) {
      if (!live.some(p => p.index === index && p.id === id)) {
        armed.delete(index);
        started.delete(index);
      }
    }
    if (!toyFightOpen()) {
      // Seat assignment uses every connected pad, even while one is waiting
      // for release. A held button from a previous screen isn't a new press.
      const eligible = live.filter(pad => {
        if (padAtRest(pad)) armed.set(pad.index, pad.id);
        return armed.has(pad.index);
      });
      const p1Pad = live[0]?.index ?? null;
      const other = joinPadIndex(live, p1Pad);
      let handledStart = false;
      for (const pad of eligible) {
        const held = startHeld(pad);
        const was = started.get(pad.index) === true;
        started.set(pad.index, held);
        if (!held || was || handledStart) continue;
        handledStart = true;
        if (modal()) { back(); continue; }
        const intent = startIntent({
          surface: surface(),
          readyMode: readyScreen?.dataset?.mode ?? "",
          secondPad: other != null && pad.index === other,
        });
        if (intent === "join2p" && toyFight?.open) {
          toyFight.open();
          applyMenu(toyFight.session, "players");
        } else if (intent === "escape") {
          pressEscape();
        }
      }
      if (handledStart) reset();
      menuPad(handledStart ? [] : eligible, now);
    } else {
      // The toy fight reads its own pads; give the menu driver an empty frame
      // so it clears its highlight instead of leaving a stale pad-focus mark.
      menuPad([], now);
      reset();
    }
    raf(frame);
  };
  raf(frame);
  return {surface};
}
