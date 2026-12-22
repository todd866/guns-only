// Works out the clouds, the land and the textures away from the thread that draws. The same program as the game, in
// a memory of its own that goes when the worker does.
import start, { prepare_clouds, prepare_land, prepare_pair, prepare_skin } from "./guns.js";

let ready;
onmessage = async ({ data }) => {
  if (data.module) {
    ready = start({ module_or_path: data.module });
    return;
  }
  const { id, work, given } = data;
  try {
    await ready;
    if (work === "land") {
      // All of it leaves in pieces.
      prepare_land(...given, (which, bytes) => postMessage({ piece: [which, bytes] }, [bytes.buffer]));
      return postMessage({ id, parts: [] });
    }
    const parts = { clouds: prepare_clouds, skin: prepare_skin, pair: prepare_pair }[work](...given);
    postMessage({ id, parts }, parts.map(p => p.buffer));
  } catch (error) {
    postMessage({ id, error: String(error?.message ?? error) });
  }
};
