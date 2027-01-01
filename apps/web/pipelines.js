// Compile the shaders side by side.
//
// A stand-in lets the browser compile many shaders at once. Wait for the opening set before drawing.
// Roads, towns and vehicles normally arrive with the full map. If any are used sooner, even for
// a picture drawn just once, setPipeline calls now() and gets the real pipeline immediately.
const FULL_MAP = new Set(["roads", "runways", "snow beside the roads", "buildings", "snow on roofs", "life"]);
const deferred = [];

// Later on, what the scene draws for every picture is left out until its shader is there. Anything else may be drawn once and kept,
// so it is compiled when it is needed.
const SCENE = 4; // Samples.

class StandIn {
  constructor(device, wanted, now, every) {
    this.label = wanted.label ?? "";
    this.real = null;
    this.every = every;
    this.now = () => this.real ??= (alone++, now.call(device, wanted));
  }
  getBindGroupLayout(i) { return this.now().getBindGroupLayout(i); }
}

const waiting = new Set();
let begun = false, together = 0, alone = 0, left = 0;

/** From here on. Call it before the game asks for its device. */
export function compileTogether(large) {
  const device = GPUDevice.prototype;
  for (const kind of ["Render", "Compute"]) {
    const now = device[`create${kind}Pipeline`], later = device[`create${kind}PipelineAsync`];
    if (!later) continue;
    device[`create${kind}Pipeline`] = function (wanted) {
      const every = kind === "Render" && wanted.multisample?.count === SCENE;
      if (begun && !every) return now.call(this, wanted);
      const postpone = large && !begun && every && FULL_MAP.has(wanted.label);
      const it = new StandIn(this, wanted, now, every && !postpone);
      const compile = () => {
        if (it.real) return;
        const done = later.call(this, wanted).then(
          real => { it.real ??= real; },
          error => console.error(`[guns] page: no pipeline "${it.label}":`, error.message),
        ).finally(() => waiting.delete(done));
        waiting.add(done);
        together++;
      };
      if (postpone) deferred.push(compile);
      else compile();
      return it;
    };
    const pass = globalThis[`GPU${kind}PassEncoder`].prototype, { setPipeline } = pass;
    pass.setPipeline = function (pipeline) {
      const real = !(pipeline instanceof StandIn) ? pipeline : pipeline.every ? pipeline.real : pipeline.now();
      this.without = !real;
      if (real) setPipeline.call(this, real);
    };
  }
  const pass = GPURenderPassEncoder.prototype;
  for (const name of ["draw", "drawIndexed", "drawIndirect", "drawIndexedIndirect"]) {
    const draw = pass[name];
    pass[name] = function (...what) {
      if (this.without) left++; else draw.apply(this, what);
    };
  }
}

/** Once all that has been asked for is there. `part` hears how much of it is. */
export async function compiled(part) {
  const all = waiting.size;
  for (const one of waiting) one.then(() => part(1 - waiting.size / all));
  while (waiting.size) await Promise.all(waiting);
  begun = true;
}

/** Start the rest as soon as the first picture has been submitted. */
export function compileRest() {
  for (const compile of deferred.splice(0)) compile();
}

/** How many were asked for together, how many had to be there sooner, and how often something was left out. */
export const counts = () => ({ together, alone, left });
