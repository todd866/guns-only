import start, { Game } from "./guns.js";
import { Controls } from "./controls.js";
import { fetchFile } from "./files.js";
import { FILES } from "./manifest.js";
import { Sound } from "./sound.js";

const FLYING = 1, LOST = 2, CLASSIC = 4, QUIET = 8, GROUND = 16;
const SETTINGS = "guns-only-flight";
/** The countries there are, by the names they have in the address, with their numbers in guns_world::maps. */
const MAPS = { canyon: 1, alaska: 2 };

const canvas = document.getElementById("game");
const words = document.getElementById("words");
const say = document.getElementById("say");
const bar = document.querySelector("#bar i");
const base = new URL("../", import.meta.url);
const here = new URLSearchParams(location.search);
const map = MAPS[here.get("map")] ?? MAPS.canyon;
const began = performance.now();
const since = () => `${((performance.now() - began) / 1000).toFixed(1)} s`;

function stop(message) {
  words.classList.remove("gone");
  bar.parentElement.hidden = true;
  say.innerHTML = message;
}

const remembered = {
  // Storage can be switched off; the game does not need it.
  read() { try { return localStorage.getItem(SETTINGS) ?? ""; } catch { return ""; } },
  write(text) { try { localStorage.setItem(SETTINGS, text); } catch { /* nothing to be done */ } },
};

function fit() {
  const ratio = Math.min(devicePixelRatio || 1, 2);
  const [width, height] = [innerWidth, innerHeight].map(n => Math.max(1, Math.round(n * ratio)));
  return { width, height };
}

/** Puts a photograph with the player's other downloads. */
function keep(png) {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(new Blob([png], { type: "image/png" }));
  link.download = `guns-only-${new Date().toISOString().slice(0, 19).replaceAll(":", "-")}.png`;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}

/** Load some files by name, with the bar if there is one to show. */
async function load(names, came) {
  const files = await Promise.all(names.map(name => fetchFile(base, FILES[name], came)));
  return Object.fromEntries(names.map((name, i) => [name, files[i]]));
}

/** A thread for slow work: ask("land", bytes) answers with arrays. */
function helper(module) {
  const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  const asked = new Map();
  let last = 0;
  worker.onmessage = ({ data: { id, parts, error } }) => {
    const { resolve, reject } = asked.get(id);
    asked.delete(id);
    if (error) reject(new Error(error)); else resolve(parts);
  };
  worker.onerror = event => asked.forEach(({ reject }) => reject(new Error(event.message)));
  worker.postMessage({ module });
  return {
    ask: (work, ...given) => new Promise((resolve, reject) => {
      asked.set(++last, { resolve, reject });
      worker.postMessage({ id: last, work, given }, given.filter(ArrayBuffer.isView).map(g => g.buffer));
    }),
    end: () => worker.terminate(),
  };
}

const nextPicture = () => new Promise(requestAnimationFrame);

/** Everything the first flight did without, brought in behind it. */
async function bringTheRest(game, { ask, end }) {
  const jet = async () => {
    const f = await load(["jet", "jet-color", "jet-planes", "jet-far", "jet-light"]);
    const [color, detail] = await ask("skin", f["jet-color"], f["jet-planes"]);
    await nextPicture();
    game.jet(f.jet, f["jet-light"], f["jet-far"], color, detail);
  };
  const cockpit = async () => {
    const f = await load(["cockpit", "cockpit-color", "cockpit-planes"]);
    const [color, detail] = await ask("skin", f["cockpit-color"], f["cockpit-planes"]);
    await nextPicture();
    game.cockpit(f.cockpit, color, detail);
    console.log(`[guns] page: the cockpit is ready after ${since()}`);
  };
  const none = () => new Uint8Array(0);
  const scenery = load(["scenery"]);
  // First a draft: all of it blurred, but true near the start, so that one can fly low within seconds.
  const draft = async () => {
    const f = await load([`draft-${map}`]);
    const parts = await ask("land", map, f[`draft-${map}`], none(), none());
    await nextPicture();
    game.land(parts, true, (await scenery).scenery, none(), none());
    console.log(`[guns] page: a draft of the land is ready after ${since()}`);
  };
  const land = async () => {
    const built = [`roads-${map}`, `towns-${map}`];
    const has = built.every(name => FILES[name]);
    const f = await load([`world-${map}`, ...has ? built : []]);
    console.log(`[guns] page: the land is here after ${since()}`);
    const [roads, towns] = built.map(name => f[name] ?? none());
    // Handing them to the other thread takes them from this one.
    const parts = await ask("land", map, f[`world-${map}`], roads.slice(), towns.slice());
    await nextPicture();
    game.land(parts, false, (await scenery).scenery, roads, towns);
    console.log(`[guns] page: the land is prepared after ${since()}`);
  };
  await draft();
  await Promise.all([land(), jet(), cockpit()]);
  end();
}

async function main() {
  if (!navigator.gpu) {
    return stop(`This page draws with WebGPU, which this browser does not have.<br>
      Current versions of Chrome, Edge and Safari have it. <a href="/classic.html">The classic game</a> runs here.`);
  }
  if (!await navigator.gpu.requestAdapter().catch(() => null)) {
    return stop(`This browser has WebGPU, but could not find a graphics card to use.<br>
      <a href="/classic.html">The classic game</a> may still run here.`);
  }

  say.textContent = "Getting the jet ready…";
  const first = Object.keys(FILES).filter(name => FILES[name].first && (!name.startsWith("floor-") || name === `floor-${map}`));
  const all = first.reduce((sum, name) => sum + FILES[name].bytes, 0);
  let here_now = 0;
  const f = await load(first, bytes => { bar.style.width = `${100 * (here_now += bytes) / all}%`; });
  const module = await WebAssembly.compile(f.code);
  const large = !/Android|iPhone|iPad|Mobile/.test(navigator.userAgent);
  const help = helper(module);
  // They grow while the graphics card is made ready. The sky does without them if they do not come.
  const clouds = help.ask("clouds", large, map).catch(error => console.error("[guns] page: no clouds:", error));
  await start({ module_or_path: module });

  Object.assign(canvas, fit());
  const game = await Game.open(canvas, large, map, here.has("demo"), remembered.read(), f[`floor-${map}`], f["jet-light"], f["jet-far"], f["jet-light-color"], f["jet-light-planes"]);
  console.log(`[guns] page: the graphics card is ready after ${since()}`);
  const grown = await clouds;
  if (grown) game.clouds(...grown);
  console.log(`[guns] page: the clouds are ready after ${since()}`);
  game.rehearse();

  const controls = new Controls(window);
  const sound = new Sound(name => load([name]).then(f => f[name]));
  canvas.focus();
  const rest = () => { controls.release(); game.pause(); sound.rest(game.heard()); };
  // The demo is flown by nobody, so nobody has to be watching.
  if (!here.has("demo")) {
    addEventListener("blur", rest);
    document.addEventListener("visibilitychange", () => { if (document.hidden) rest(); });
  }

  const full = document.getElementById("full");
  full.hidden = !document.fullscreenEnabled;
  full.onclick = () => document.documentElement.requestFullscreen().catch(() => {});
  document.addEventListener("fullscreenchange", () => { full.hidden = !!document.fullscreenElement; canvas.focus(); });

  // Shown while the mouse moves, and out of the way of the instruments the rest of the time.
  let still;
  addEventListener("mousemove", () => {
    full.classList.add("wanted");
    document.body.style.cursor = "";
    clearTimeout(still);
    still = setTimeout(() => full.classList.remove("wanted"), 2500);
  });

  let shown = false;
  const picture = now => {
    const { width, height } = fit();
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    const c = controls.read();
    if (c.pressed) sound.wake();
    let state;
    try {
      state = game.frame(now / 1000, width, height, c.device, c.buttons, c.pressed, c.keys, c.keysPressed, c.axes, c.pads);
    } catch (error) {
      console.error(error);
      return stop("Something went wrong while drawing. Reload the page to try again.");
    }
    if (state & LOST) return stop("The graphics card went away. Reload the page to fly again.");
    if (state & CLASSIC) return location.assign("/classic.html");
    document.body.style.cursor = state & FLYING && !full.classList.contains("wanted") ? "none" : "";
    sound.tell(game.heard(), !!(state & QUIET));
    if (state & GROUND) sound.bring("sound-ground");
    const settings = game.unsaved();
    if (settings) remembered.write(settings);
    const photograph = game.picture();
    if (photograph) keep(photograph);
    const elsewhere = Object.keys(MAPS).find(name => MAPS[name] === game.elsewhere());
    if (elsewhere) {
      here.set("map", elsewhere);
      location.search = here;
      return;
    }
    if (!shown) {
      shown = true;
      words.classList.add("gone");
      console.log(`[guns] page: flying after ${since()}, ${all} bytes`);
      bringTheRest(game, help).then(
        () => console.log(`[guns] page: everything is here after ${since()}`),
        error => console.error("[guns] page: flying on without the rest:", error));
    }
    requestAnimationFrame(picture);
  };
  requestAnimationFrame(picture);
}

main().catch(error => {
  console.error(error);
  stop("The game could not start. Check the connection and reload the page.");
});
