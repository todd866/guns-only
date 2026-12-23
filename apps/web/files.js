// Fetches files a piece at a time, so that a slow or broken connection costs one piece and not the whole.
import { unsqueeze } from "./unsqueeze.js";

const PIECE = 512 * 1024;
const AT_ONCE = 6;

let running = 0;
const waiting = [];

async function turn(work) {
  if (running >= AT_ONCE) await new Promise(go => waiting.push(go));
  running++;
  try {
    return await work();
  } finally {
    running--;
    waiting.shift()?.();
  }
}

async function piece(url, from, to) {
  for (let tries = 0; ; tries++) {
    try {
      const answer = await fetch(url, { headers: { Range: `bytes=${from}-${to - 1}` } });
      if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
      const bytes = new Uint8Array(await answer.arrayBuffer());
      // A server that ignores the range sends all of it.
      const wanted = answer.status === 206 ? bytes : bytes.subarray(from, to);
      if (wanted.length !== to - from) throw new Error(`${url}: cut short`);
      return wanted;
    } catch (error) {
      if (tries === 4) throw error;
      await new Promise(later => setTimeout(later, 500 * 2 ** tries));
    }
  }
}

/** One file whole, as bytes. `came` is told of every piece as it arrives. One that is wanted `soon` does not wait its
 *  turn, which on a slow connection may be minutes behind the land. */
export async function fetchFile(base, { path, bytes, squeezed }, came = () => {}, soon = false) {
  const url = new URL(path, base).href;
  const all = new Uint8Array(bytes);
  const starts = Array.from({ length: Math.ceil(bytes / PIECE) }, (_, i) => i * PIECE);
  await Promise.all(starts.map(from => (soon ? work => work() : turn)(async () => {
    const part = await piece(url, from, Math.min(from + PIECE, bytes));
    all.set(part, from);
    came(part.length);
  })));
  if (!squeezed) return all;
  if (squeezed === "lzma") return unsqueeze(all);
  const plain = new Blob([all]).stream().pipeThrough(new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(plain).arrayBuffer());
}
