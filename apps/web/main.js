import start, { Game, helicopter_files } from "./guns.js";
import { Controls } from "./controls.js";
import { fetchFile } from "./files.js";
import { FILES } from "./manifest.js";
import { Lamp, Room, backPauses, edges } from "./phone.js";
import { Sound } from "./sound.js";

const FLYING = 1, LOST = 2, CLASSIC = 4, QUIET = 8, GROUND = 16, HELICOPTER = 256;
/** What the round buttons are for, by the number the game gives, and what each is then called. */
const BUTTONS = [null, ["Speed", "Faster", "Slower"], ["Power", "Take off", "Stop"], ["Go around", "Go around", null], ["Height", "Up", "Down"]];
const SETTINGS = "guns-only-flight";

const canvas = document.getElementById("game");
const words = document.getElementById("words");
const say = document.getElementById("say");
const bar = document.querySelector("#bar i");
const speed = document.getElementById("speed");
const base = new URL("../", import.meta.url);
const here = new URLSearchParams(location.search);
const began = performance.now();
const since = () => `${((performance.now() - began) / 1000).toFixed(1)} s`;

function stop(message) {
  words.classList.remove("gone");
  bar.parentElement.hidden = speed.hidden = true;
  say.innerHTML = message;
}

const remembered = {
  // Storage can be switched off; the game does not need it.
  read() { try { return localStorage.getItem(SETTINGS) ?? ""; } catch { return ""; } },
  write(text) { try { localStorage.setItem(SETTINGS, text); } catch { /* nothing to be done */ } },
};

function fit() {
  const ratio = Math.min(devicePixelRatio || 1, 2);
  // As it is laid out, not as the window is: a phone's browser moves its bars over the page and back.
  const [width, height] = [canvas.clientWidth, canvas.clientHeight].map(n => Math.max(1, Math.round(n * ratio)));
  return { width, height };
}

/** Load some files by name, with the bar if there is one to show. */
async function load(names, came, soon) {
  const files = await Promise.all(names.map(name => fetchFile(base, FILES[name], came, soon)));
  return Object.fromEntries(names.map((name, i) => [name, files[i]]));
}

/** A thread for slow work: ask("skin", bytes) answers with arrays. Work that comes in pieces gives them to `took`. */
function helper(module) {
  const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  const asked = new Map();
  let last = 0;
  let took;
  worker.onmessage = ({ data: { id, parts, error, piece } }) => {
    if (piece) return took(...piece);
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
    onPiece(take) { took = take; },
    end: () => worker.terminate(),
  };
}

const nextPicture = () => new Promise(requestAnimationFrame);

/**
 * Everything the first flight did without, brought in behind it. All at once is soonest. With a `room` to keep
 * within it comes one thing after another, the land first, so that their working copies are never there together.
 */
async function bringTheRest(game, module, first, room) {
  let { ask, end, onPiece } = first;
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
  const land = async () => {
    const f = await load(["world", "scenery"]);
    console.log(`[guns] page: the land is here after ${since()}`);
    game.land(f.scenery);
    // They go to the graphics card as they come, so that the whole of it is never here at once.
    onPiece((which, bytes) => game.landPart(which, bytes));
    await ask("land", f.world);
    console.log(`[guns] page: the land is prepared after ${since()}`);
  };
  if (!room) {
    await Promise.all([jet(), cockpit(), land()]);
    return end();
  }
  if (room.deaths) console.log(`[guns] page: the last visit ran out of memory, so this one does without ${room.deaths > 1 ? "the land" : "the detail"}`);
  room.begin();
  // A worker's memory never shrinks, so on a phone none of them does two large things.
  const afresh = () => {
    end();
    ({ ask, end, onPiece } = helper(module));
  };
  if (room.deaths < 2) {
    afresh();
    await land();
    end();
    while (game.arriving()) await nextPicture();
    if (room.deaths < 1) {
      afresh();
      await jet();
      await cockpit();
    }
  }
  end();
  // What dies of it does so within a few seconds.
  setTimeout(() => room.end(), 10_000);
}

/** The helicopter, for somebody who has chosen to fly it. The game says that it is on its way. */
async function bringTheHelicopter(game, module, little) {
  const { ask, end } = helper(module);
  try {
    const [names, skins] = helicopter_files();
    const got = await load(names);
    const files = names.map(name => got[name]);
    // One skin after another, so that their working copies are never there together. Two may share a detail picture.
    const given = [...files];
    for (let i = 0; i < skins.length; i += 2) {
      const [color, detail] = [skins[i], skins[i + 1]];
      [files[color], files[detail]] = await ask("pair", given[color].slice(), given[detail].slice(), little);
    }
    game.helicopter(files);
    console.log(`[guns] page: the helicopter is here after ${since()}, ${names.reduce((sum, name) => sum + FILES[name].bytes, 0)} bytes`);
  } catch (error) {
    console.warn("[guns] page: no helicopter:", error);
    game.helicopter([]);
  } finally {
    end();
  }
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
  const first = Object.keys(FILES).filter(name => FILES[name].first);
  const all = first.reduce((sum, name) => sum + FILES[name].bytes, 0);
  let here_now = 0;
  const f = await load(first, bytes => { bar.style.width = `${100 * (here_now += bytes) / all}%`; });
  const module = await WebAssembly.compile(f.code);
  // An iPad says that it is a Mac. No Mac has a screen to touch.
  const large = !/Android|iPhone|iPad|Mobile/.test(navigator.userAgent) && !(/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  const room = large ? null : new Room();
  const help = helper(module);
  // They grow while the graphics card is made ready. The sky does without them if they do not come.
  const clouds = help.ask("clouds", large).catch(error => console.error("[guns] page: no clouds:", error));
  await start({ module_or_path: module });

  Object.assign(canvas, fit());
  const game = await Game.open(canvas, large, here.has("demo"), remembered.read(), f.floor, f["jet-light"], f["jet-far"], f["jet-light-color"], f["jet-light-planes"]);
  console.log(`[guns] page: the graphics card is ready after ${since()}`);
  const grown = await clouds;
  if (grown) game.clouds(...grown);
  console.log(`[guns] page: the clouds are ready after ${since()}`);
  game.rehearse();

  if (room?.deaths) game.outside();
  const controls = new Controls(window, canvas, document.getElementById("slower"), document.getElementById("faster"));
  const sound = new Sound(name => load([name], undefined, true).then(f => f[name]));
  canvas.focus();
  const rest = () => { controls.release(); game.pause(); sound.rest(game.heard()); };
  const lamp = new Lamp();
  let flying = false, away = false;
  // The demo is flown by nobody, so nobody has to be watching.
  if (!here.has("demo")) {
    addEventListener("blur", rest);
    document.addEventListener("visibilitychange", () => { if (document.hidden) { away = true; rest(); } });
    const guard = backPauses(rest);
    canvas.addEventListener("touchend", () => { if (flying) guard(); });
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

  // For the tests, and for anybody curious.
  window.game = game;
  let shown = false, laid = "", pictures = 0, used = null;
  const picture = now => {
    const { width, height } = fit();
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    const c = controls.read();
    // The browser may say what the notch needs a moment after the phone has turned.
    if (`${controls.touched} ${width} ${height}` !== laid || pictures++ % 30 === 0) {
      laid = `${controls.touched} ${width} ${height}`;
      game.glass(controls.touched ? canvas.clientHeight : 0, ...edges());
    }
    if (c.pressed) sound.wake();
    let state;
    try {
      state = game.frame(now / 1000, width, height, c.device, c.buttons, c.pressed, c.keys, c.keysPressed, c.axes, c.pads);
    } catch (error) {
      console.error(error);
      return stop("Something went wrong while drawing. Reload the page to try again.");
    }
    if (state & LOST) {
      // A phone may take it while it is showing something else. Nobody should come back to an apology.
      if (away && controls.touched) return location.reload();
      return stop('The graphics card went away. <a href="">Fly again</a>');
    }
    if (state & CLASSIC) return location.assign("/classic.html");
    flying = !!(state & FLYING);
    if (flying) away = false;
    if (controls.touched) lamp.keep(flying);
    const use = BUTTONS[state >> 5 & 7];
    if (use !== used) {
      used = use;
      speed.hidden = !use;
      if (use) {
        const [title, faster, slower] = use;
        speed.querySelector("span").textContent = title;
        document.getElementById("faster").ariaLabel = faster;
        document.getElementById("slower").ariaLabel = slower;
        document.getElementById("slower").hidden = !slower;
      }
    }
    if (state & HELICOPTER) bringTheHelicopter(game, module, !large);
    document.body.style.cursor = state & FLYING && !full.classList.contains("wanted") ? "none" : "";
    sound.tell(game.heard(), !!(state & QUIET));
    if (state & GROUND) sound.bring("sound-ground");
    if (state & HELICOPTER) sound.bring("sound-helo");
    const settings = game.unsaved();
    if (settings) remembered.write(settings);
    if (!shown) {
      shown = true;
      words.classList.add("gone");
      console.log(`[guns] page: flying after ${since()}, ${all} bytes`);
      bringTheRest(game, module, help, room).then(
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
