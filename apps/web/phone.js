// What a phone needs of the page that a computer does not.

const SHORT = "guns-only-short";
const WEEK = 7 * 24 * 3600 * 1000;

const store = {
  read() { try { return JSON.parse(localStorage.getItem(SHORT)) ?? {}; } catch { return {}; } },
  write(what) { try { localStorage.setItem(SHORT, JSON.stringify(what)); } catch { /* then it is not remembered */ } },
};

/**
 * A phone that runs out of memory gives no error: it throws the page away and loads it again. So the page
 * leaves a mark while it is taking memory, and a mark that is still there at the next start means that the last
 * visit died of it. Then this visit asks for less.
 */
export class Room {
  #busy = false;
  #died;
  /** How many visits in a row have died: 0 bring everything, 1 only the land, 2 nothing. Forgotten
   *  a week after the last. */
  deaths;

  constructor() {
    const { deaths = 0, marked = false, at = 0 } = store.read();
    this.#died = marked ? Date.now() : at;
    this.deaths = Date.now() - this.#died > WEEK ? 0 : Math.min(2, deaths + (marked ? 1 : 0));
    if (deaths || marked) this.#mark(false);
    // Leaving, or being put away by the phone, is not dying.
    addEventListener("pagehide", () => this.#busy && this.#mark(false));
    document.addEventListener("visibilitychange", () => this.#busy && this.#mark(!document.hidden));
  }

  #mark(marked) {
    store.write({ deaths: this.deaths, marked, at: this.#died });
  }

  /** Around the taking of memory. */
  begin() {
    this.#busy = true;
    this.#mark(true);
  }
  end() {
    this.#busy = false;
    this.#mark(false);
  }
}

/** What the notch, the round corners and the home bar need: left, top, right, bottom, in points. */
export function edges() {
  const s = getComputedStyle(document.getElementById("edges"));
  return [s.paddingLeft, s.paddingTop, s.paddingRight, s.paddingBottom].map(parseFloat);
}

/** Keeps the screen lit while somebody flies with nothing on the glass. */
export class Lamp {
  #lit = false;
  #lock = null;

  keep(lit) {
    if (lit === this.#lit) return;
    this.#lit = lit;
    if (!lit) {
      this.#lock?.release().catch(() => {});
      this.#lock = null;
      return;
    }
    navigator.wakeLock?.request("screen").then(lock => {
      if (this.#lit) this.#lock = lock; else lock.release();
    }).catch(() => { /* low power, or not allowed */ });
  }
}

/**
 * Going back, by a swipe from the edge or a button, pauses the flight first. Only the next one leaves.
 * A browser takes notice of this only after the page has been touched.
 */
export function backPauses(pause) {
  const GUARD = "flying";
  let guarded = history.state === GUARD;
  addEventListener("popstate", () => {
    guarded = history.state === GUARD;
    pause();
  });
  return () => {
    if (guarded) return;
    guarded = true;
    history.pushState(GUARD, "");
  };
}
