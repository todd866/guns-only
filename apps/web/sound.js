// Plays what the synthesiser makes. A browser lets a page make sound only once somebody has pressed
// something, so nothing is started before that.

/** Pictures of silence after which the speakers are let go: about a minute. */
const LONG = 3600;

export class Sound {
  #program;
  #context;
  #node;
  #silent = 0;
  #resting;
  #load;
  #packs = new Set();

  /** `load` fetches a file by name. */
  constructor(load) {
    this.#load = load;
    const program = this.#program = load("sound");
    program.catch(error => console.error("[guns] page: no sound:", error));
    // The first may come before a browser counts it as a press, so each one tries until it plays.
    const press = () => this.wake();
    for (const kind of ["keydown", "pointerdown", "pointerup", "touchend", "click"]) {
      addEventListener(kind, press, { capture: true, passive: true });
    }
  }

  /** Somebody pressed something. Costs nothing once it plays. */
  wake() {
    if (document.hidden || this.#context?.state === "running") return;
    if (this.#context) {
      this.#context.resume().catch(() => {});
      return;
    }
    // Older browsers, and pages that are not served securely, have no worklets.
    if (!globalThis.AudioWorkletNode) return;
    const context = this.#context = new AudioContext({ latencyHint: "interactive" });
    context.resume().catch(() => {});
    this.#start(context).catch(error => console.error("[guns] page: no sound:", error));
  }

  async #start(context) {
    const [program] = await Promise.all([
      this.#program,
      context.audioWorklet.addModule(new URL("./worklet.js", import.meta.url)),
    ]);
    const node = new AudioWorkletNode(context, "jet", {
      numberOfInputs: 0, outputChannelCount: [2], processorOptions: { program },
    });
    node.onprocessorerror = () => console.error("[guns] page: the sound broke down");
    node.connect(context.destination);
    this.#node = node;
    this.bring("sound-flight");
    console.log(`[guns] page: sound at ${context.sampleRate} samples a second`);
  }

  /** Recordings, once somebody can hear them. What there is without them goes on meanwhile. */
  bring(name) {
    if (!this.#node || this.#packs.has(name)) return;
    this.#packs.add(name);
    Promise.all([this.#program, this.#load(name)]).then(([program, pack]) => {
      const opener = new Worker(new URL("./opener.js", import.meta.url), { type: "module" });
      opener.onerror = event => console.error("[guns] page: no recordings:", event.message);
      opener.onmessage = ({ data }) => {
        if (data) return this.#node.port.postMessage(data, [data.samples.buffer]);
        opener.terminate();
        console.log(`[guns] page: ${name} is open`);
      };
      opener.postMessage({ program, pack }, [pack.buffer]);
    }).catch(error => {
      // Try again the next time it is wanted.
      this.#packs.delete(name);
      console.warn("[guns] page: no recordings yet:", error);
    });
  }

  /** After every picture: what there is to hear, and whether that is only the menu. */
  tell(heard, quiet) {
    if (!this.#node) return;
    clearTimeout(this.#resting);
    this.#node.port.postMessage(heard);
    this.#silent = quiet ? this.#silent + 1 : 0;
    if (this.#silent > LONG) {
      if (this.#context.state === "running") this.#context.suspend();
    } else if (this.#context.state !== "running" && !document.hidden) {
      // A phone call, or the page was hidden. It has been allowed to play before.
      if (this.#silent % 60 === 0) this.#context.resume().catch(() => {});
    }
  }

  /** The page is going out of sight, and pictures may stop. `heard` is silence. */
  rest(heard) {
    if (!this.#node) return;
    this.tell(heard, true);
    this.#resting = setTimeout(() => this.#context.suspend(), 400);
  }
}
