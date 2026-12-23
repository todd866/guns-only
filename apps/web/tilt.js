// How the phone is held, for a player who steers by tilting it. What it means is decided in the game: see
// guns_app::tilt. This asks for the sensors and passes on what they say, as it comes.

/** Silence for this long, and a thumb flies until they speak again. */
const SILENT_MS = 600;
/** The first word may take this long. */
const FIRST_MS = 3000;

export class Tilt {
  #game;
  #asked = false;
  #heard = 0;
  #silent = true;
  /** The browser's question is up, in front of the game. */
  asking = false;
  /** Called when it has gone. */
  answered = () => {};

  constructor(game) {
    this.#game = game;
    // Only a page that is served securely is told, and only a phone or a tablet has anything to say.
    if (window.isSecureContext && "DeviceOrientationEvent" in window && matchMedia("(pointer: coarse)").matches) game.can_tilt();
  }

  /**
   * To be called from the lifting of a finger and from nowhere else: Safari lets a page ask only then. Others do not
   * have to be asked.
   */
  ask() {
    if (this.#asked) return;
    this.#asked = this.asking = true;
    const answer = DeviceOrientationEvent.requestPermission?.() ?? Promise.resolve("granted");
    answer.then(said => {
      if (said !== "granted") return this.#refused(said);
      addEventListener("deviceorientation", event => this.#feel(event));
      setTimeout(() => { if (!this.#heard) this.#refused("silent"); }, FIRST_MS);
    }, error => {
      // It did not count that as the lifting of a finger. The next may.
      this.#asked = false;
      console.warn("[guns] page: could not ask for the sensors:", error);
    }).finally(() => {
      this.asking = false;
      this.answered();
    });
  }

  #refused(why) {
    console.log(`[guns] page: no steering by tilt: ${why}`);
    this.#asked = false;
    this.#game.no_sensors();
  }

  #feel({ alpha, beta, gamma, timeStamp }) {
    // One without angles says that there are no sensors.
    if (beta === null || gamma === null) return;
    if (!this.#heard) console.log("[guns] page: steering by tilt");
    this.#heard = performance.now();
    this.#silent = false;
    const turned = screen.orientation?.angle ?? window.orientation ?? 0;
    this.#game.feel(timeStamp / 1000, alpha ?? 0, beta, gamma, turned);
  }

  /** Before every picture. */
  watch() {
    if (this.#silent || performance.now() - this.#heard < SILENT_MS) return;
    this.#silent = true;
    this.#game.stop_feeling();
  }
}
