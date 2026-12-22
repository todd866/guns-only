// Works out the land and the textures away from the thread that draws. The same program as the game, in
// a memory of its own that goes when the worker does.
import start, { prepare_land, prepare_skin } from "./guns.js";

let ready;
onmessage = async ({ data }) => {
  if (data.module) {
    ready = start({ module_or_path: data.module });
    return;
  }
  const { id, work, bytes } = data;
  try {
    await ready;
    const parts = { land: prepare_land, skin: prepare_skin }[work](...bytes);
    postMessage({ id, parts }, parts.map(p => p.buffer));
  } catch (error) {
    postMessage({ id, error: String(error?.message ?? error) });
  }
};
