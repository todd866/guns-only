// Compile the shaders side by side.
//
// wgpu asks for a pipeline with `createRenderPipeline`, and a browser compiles those one after another. Nothing is drawn until the last
// of them is done: 25 s on somebody's first visit, on an M2. `createRenderPipelineAsync` compiles on all the cores. So a pipeline is a
// stand-in here until its shaders are there, and the page waits for all of them before its first picture.
//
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
export function compileTogether() {
  const device = GPUDevice.prototype;
  for (const kind of ["Render", "Compute"]) {
    const now = device[`create${kind}Pipeline`], later = device[`create${kind}PipelineAsync`];
    if (!later) continue;
    device[`create${kind}Pipeline`] = function (wanted) {
      const every = kind === "Render" && wanted.multisample?.count === SCENE;
      if (begun && !every) return now.call(this, wanted);
      const it = new StandIn(this, wanted, now, every);
      const done = later.call(this, wanted).then(
        real => { it.real ??= real; },
        error => console.error(`[guns] page: no pipeline "${it.label}":`, error.message),
      ).finally(() => waiting.delete(done));
      waiting.add(done);
      together++;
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

/** How many were asked for together, how many had to be there sooner, and how often something was left out. */
export const counts = () => ({ together, alone, left });
