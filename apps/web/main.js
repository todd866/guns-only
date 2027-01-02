import start, { Game, craft_files } from "./guns.js";
import { Controls } from "./controls.js";
import { fetchFile } from "./files.js";
import { FILES } from "./manifest.js";
import { Lamp, Room, backPauses, edges } from "./phone.js";
import { compileRest, compileTogether, compiled, counts } from "./pipelines.js";
import { Sound } from "./sound.js";
import { tracking } from "./tracking.js";
import { Tilt } from "./tilt.js";

const FLYING = 1, LOST = 2, CLASSIC = 4, QUIET = 8, GROUND = 16, HELICOPTER = 256, ANTHEM = 512, TRAINER = 1024, AEROPLANE = 2048, KARTS = 8192, GUNSHIP = 16384, PICKUP = 32768;
/** Caption and accessible names by Buttons value. */
const BUTTONS = [null, ["Speed", "Faster", "Slower"], ["Power", "Take off", "Stop"], ["Go around", "Go around", null], ["Height", "Up", "Down"],
  ["Power", "More power", "Less power"], null, null, ["", "Fire gun", "Toggle padlock"]];
/** Tilt steering uses a lever and small buttons. */
const TILTED = 6, TILTED_HELICOPTER = 7;
// Controller bits.
const VIEW_BIT = 15, GEAR_BIT = 9;
const SETTINGS = "guns-only-flight";
/** The countries there are, by the names they have in the address, with their numbers in guns_world::maps. */
const MAPS = { canyon: 1, alaska: 2 };

const byId = id => document.getElementById(id);
const canvas = byId("game");
const words = byId("words");
const say = byId("say");
const bar = document.querySelector("#bar i");
const speed = byId("speed");
const tilting = byId("tilting");
const base = new URL("../", import.meta.url);
const here = new URLSearchParams(location.search);
const began = performance.now();
const since = () => `${((performance.now() - began) / 1000).toFixed(1)} s`;

function stop(message) {
  words.classList.remove("gone");
  bar.parentElement.hidden = speed.hidden = tilting.hidden = true;
  say.innerHTML = message;
}

const remembered = {
  // Storage can be switched off; the game does not need it.
  read() { try { return localStorage.getItem(SETTINGS) ?? ""; } catch { return ""; } },
  write(text) { try { localStorage.setItem(SETTINGS, text); } catch { /* nothing to be done */ } },
};

/** Between one country and the next the page begins again, so that the memory of the first is given back. */
const journey = {
  begin() {
    try { sessionStorage.setItem(SETTINGS, "on the way"); } catch { /* the settings alone will do on a computer */ }
    here.delete("map");
    location.assign(`${location.pathname}?${here}`);
  },
  /** Whether this visit is the end of one. */
  ends() {
    try {
      const was = sessionStorage.getItem(SETTINGS);
      sessionStorage.removeItem(SETTINGS);
      return !!was;
    } catch { return false; }
  },
};

/** Which country to open over, and what was kept from the last visit. The address decides, and then where the player
 *  was going, and then Alaska. A phone that has run out of memory opens over the smaller one. */
function whereTo(room) {
  let saved = remembered.read();
  const travelled = journey.ends();
  if (room && (room.deaths || !travelled)) saved = saved.replace(/^over .*\n?/m, "");
  const name = here.get("map") ?? (travelled || here.has("demo") ? saved.match(/^over ([a-z]+)-/m)?.[1] : undefined);
  return { map: MAPS[name] ?? (room?.deaths || here.has("demo") ? MAPS.canyon : MAPS.alaska), saved };
}

function fit() {
  const ratio = Math.min(devicePixelRatio || 1, 2);
  // As it is laid out, not as the window is: a phone's browser moves its bars over the page and back.
  const [width, height] = [canvas.clientWidth, canvas.clientHeight].map(n => Math.max(1, Math.round(n * ratio)));
  return { width, height };
}

/** Puts a photograph with the player's other downloads. A phone is asked first where it should go, because
 *  there people look for photographs among their photographs. */
async function keep(png, touched) {
  const name = `guns-only-${new Date().toISOString().slice(0, 19).replaceAll(":", "-")}.png`;
  const file = new File([png], name, { type: "image/png" });
  if (touched && navigator.canShare?.({ files: [file] })) {
    try {
      return await navigator.share({ files: [file] });
    } catch (error) {
      // They thought better of it. Anything else, such as a tap too long ago, leaves the downloads.
      if (error.name === "AbortError") return;
    }
  }
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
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

async function prepareCockpit(ask) {
  const f = await load(["cockpit", "cockpit-color", "cockpit-planes"]);
  const [color, detail] = await ask("skin", f["cockpit-color"], f["cockpit-planes"]);
  return [f.cockpit, color, detail];
}

const none = () => new Uint8Array(0);

// A separate worker keeps the draft out of the queue behind clouds and cockpit skins.
// A stalled download must still let the pilot fly. In that case frame() takes over the uploads.
function prepareValley(game, module, map) {
  const scenery = load(["scenery"]);
  const files = Promise.all([scenery, load([`draft-${map}`])]);
  let opening = true;
  const ready = files.then(async ([trees, f]) => {
    const worker = helper(module);
    try {
      worker.onPiece((which, bytes) => {
        game.landPart(which, bytes);
        if (opening) game.prepareDraft();
      });
      const sun = game.land(true, trees.scenery, none(), none());
      await worker.ask("land", f[`draft-${map}`], none(), none(), sun);
    } finally {
      worker.end();
    }
    while (game.arriving()) {
      if (opening) game.prepareDraft();
      if (game.arriving()) await nextPicture();
    }
    console.log(`[guns] page: a draft of the land is ready after ${since()}`);
  });
  ready.catch(() => {}); // Report failures with the other downloads.
  return {
    scenery, ready,
    async beforeFlight() {
      // Bound the wait for the network alone. Once the files are here, finish the upload.
      const downloaded = await Promise.race([
        files.then(() => true, () => false),
        new Promise(resolve => setTimeout(() => resolve(false), 2000)),
      ]);
      if (downloaded) await ready.catch(() => {});
      opening = false;
    },
  };
}

/**
 * Everything the first flight did without, brought in behind it. All at once is soonest. With a `room` to keep
 * within it, decode one asset group at a time to keep the working copies separate.
 */
async function bringTheRest(game, module, first, room, map, light, early, valley) {
  let { ask, end, onPiece } = first;
  if (room?.deaths) light = null;
  const jet = async () => {
    const f = await load(["jet", "jet-color", "jet-blue", "jet-detail", "jet-far"]);
    // One paint after the other, so that their working copies are never there together. The other pilot's is never as near.
    const [blue] = await ask("pair", f["jet-blue"], f["jet-detail"].slice(), true);
    const [color, detail] = await ask("pair", f["jet-color"], f["jet-detail"], false);
    await nextPicture();
    game.jet(f.jet, light, f["jet-far"], color, blue, detail);
    light = null;
  };
  const cockpit = async () => {
    const files = await (early ?? prepareCockpit(ask));
    early = null;
    await nextPicture();
    game.cockpit(...files);
    console.log(`[guns] page: the cockpit is ready after ${since()}`);
  };
  const heavies = async () => {
    const names = ["airlifter", "airlifter_open", "tanker", "radar", "heavies_color", "heavies_detail"];
    const f = await load(names);
    await nextPicture();
    game.heavies(...names.map(name => f[name]));
  };
  const landPart = (which, bytes) => game.landPart(which, bytes);
  onPiece(landPart);
  const scenery = valley?.scenery ?? load(["scenery"]);
  scenery.catch(() => {});
  const settled = async () => { while (game.arriving()) await nextPicture(); };
  const land = async () => {
    const built = [`roads-${map}`, `towns-${map}`].filter(name => FILES[name]);
    const f = await load([`world-${map}`, ...built]);
    console.log(`[guns] page: the land is here after ${since()}`);
    await settled();
    const [roads, towns] = built.length ? built.map(name => f[name]) : [none(), none()];
    const sun = game.land(false, (await scenery).scenery, roads, towns);
    await ask("land", f[`world-${map}`], roads.slice(), towns.slice(), sun);
    console.log(`[guns] page: the land is prepared after ${since()}`);
  };
  if (!room) {
    // The draft has to reach the card before the full map. An aircraft can
    // finish independently, even if the map fails. Keep the worker until all finish.
    const seat = early && cockpit();
    const later = valley.ready.catch(() => {});
    const results = await Promise.allSettled([
      seat ?? later.then(cockpit), valley.ready.then(land), later.then(jet), later.then(heavies),
    ]);
    end();
    const failed = results.find(result => result.status === "rejected");
    if (failed) throw failed.reason;
    return;
  }
  if (room.deaths) console.log(`[guns] page: the last visit ran out of memory, so this one does without ${room.deaths > 1 ? "the land" : "the detail"}`);
  room.begin();
  // A worker's memory never shrinks, so on a phone none of them does two large things.
  const afresh = () => {
    end();
    ({ ask, end, onPiece } = helper(module));
    onPiece(landPart);
  };
  if (room.deaths < 2) {
    if (room.deaths < 1) {
      afresh();
      await cockpit();
    }
    // No draft: for a moment there would be two lands.
    afresh();
    await land();
    end();
    await settled();
    if (room.deaths < 1) {
      afresh();
      await jet();
      await heavies();
    }
  }
  end();
  // What dies of it does so within a few seconds.
  setTimeout(() => room.end(), 10_000);
}

/** The helicopter, 0, the trainer, 1, or the small aeroplane, 2, for somebody who has chosen to fly it. The game says that it is on its way. */
async function bringAnother(which, game, module, little) {
  const { ask, end } = helper(module);
  try {
    const [names, skins] = craft_files(which);
    const got = await load(names);
    const files = names.map(name => got[name]);
    // One skin after another, so that their working copies are never there together. Two may share a detail picture.
    const given = [...files];
    for (let i = 0; i < skins.length; i += 2) {
      const [color, detail] = [skins[i], skins[i + 1]];
      [files[color], files[detail]] = await ask("pair", given[color].slice(), given[detail].slice(), little);
    }
    game.craft(which, files);
    console.log(`[guns] page: ${["the helicopter", "the trainer", "the small aeroplane", "the tandem helicopter", "the pickup cab"][which]} is here after ${since()}, ${names.reduce((sum, name) => sum + FILES[name].bytes, 0)} bytes`);
  } catch (error) {
    console.warn("[guns] page: it did not come:", error);
    game.craft(which, []);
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
  // An iPad says that it is a Mac. No Mac has a screen to touch.
  const large = !/Android|iPhone|iPad|Mobile/.test(navigator.userAgent) && !(/Macintosh/.test(navigator.userAgent) && navigator.maxTouchPoints > 1);
  const room = large ? null : new Room();
  const { map, saved } = whereTo(room);
  const first = Object.keys(FILES).filter(name => FILES[name].first && (!name.startsWith("floor-") || name === `floor-${map}`));
  const all = first.reduce((sum, name) => sum + FILES[name].bytes, 0);
  let here_now = 0;
  // The files, and then the shaders.
  const f = await load(first, bytes => { bar.style.width = `${50 * (here_now += bytes) / all}%`; });
  // The detailed jet uses the opening mesh at a distance. Keep just that mesh.
  let light = f["jet-light"];
  const inside = !here.has("demo") && !/^view chase$/m.test(saved);
  const module = await WebAssembly.compile(f.code);
  const help = helper(module);
  // They grow while the graphics card is made ready. The sky does without them if they do not come.
  const clouds = help.ask("clouds", large, map).catch(error => console.error("[guns] page: no clouds:", error));
  await start({ module_or_path: module });

  Object.assign(canvas, fit());
  compileTogether(large);
  const game = await Game.open(canvas, large, map, here.has("demo"), saved, f[`floor-${map}`], light, f["jet-light-color"], f["jet-light-planes"]);
  // The words. Without them the page still flies, in the line lettering.
  if (FILES.lettering) game.lettering(f.lettering);
  // Queue the cockpit first so a stalled draft cannot occupy every download slot ahead of it.
  let early = large && inside ? prepareCockpit(help.ask) : null;
  let valley = large ? prepareValley(game, module, map) : null;
  early?.catch(() => {}); // Report a failure with the rest after the first picture.
  console.log(`[guns] page: the graphics card is ready after ${since()}`);
  const [grown] = await Promise.all([clouds, compiled(part => { bar.style.width = `${50 + 50 * part}%`; })]);
  if (grown) game.clouds(...grown);
  console.log(`[guns] page: the clouds and the shaders are ready after ${since()}`);
  if (valley) await valley.beforeFlight();
  game.rehearse();

  if (room?.deaths) game.outside();
  game.mail(f.mail);
  game.front();
  if (here.has("storm") && !here.has("demo")) {
    game.storm_wings();
    here.delete("storm");
  }
  // Before the controls see it: while somebody looks for something, letters are letters.
  addEventListener("keydown", event => {
    const letter = event.key === "Backspace" ? "\b" : event.key;
    if (letter.length !== 1 || event.metaKey || event.ctrlKey || event.altKey || !game.writes()) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    game.write(letter);
  }, true);
  canvas.addEventListener("pointerdown", event => {
    if (event.pointerType !== "mouse" || event.button || here.has("demo")) return;
    const rect = canvas.getBoundingClientRect();
    const x = 2 * (event.clientX - rect.left) / rect.width - 1;
    const y = 1 - 2 * (event.clientY - rect.top) / rect.height;
    if (game.map_click(x, y)) event.stopImmediatePropagation();
  });
  let look;
  if (!here.has("demo") && matchMedia("(pointer: fine)").matches) {
    byId("tracking").hidden = false;
    look = tracking(game, byId("track"), byId("recenter"), canvas, () => flying);
  }
  const minus = byId("slower"), plus = byId("faster"), small = byId("small");
  const controls = new Controls(window, canvas, minus, plus, byId("brake"));
  const tilt = new Tilt(game);
  const lever = byId("lever"), gear = byId("gear");
  const handle = lever.querySelector("b");
  let lastPosition;
  controls.slider(lever, () => game.lever(), (from, down, height) => game.lever_tap(from, down, height));
  controls.press(byId("view"), VIEW_BIT);
  controls.press(gear, GEAR_BIT);
  byId("centre").addEventListener("touchstart", event => { event.preventDefault(); game.centre(); }, { passive: false });
  // Ask for sensor access only after a tap.
  addEventListener("touchend", () => {
    const { at, tap } = controls.lifted;
    if (game.needs_the_sensors(...at, tap)) tilt.ask();
  });
  const sound = new Sound(name => load([name], undefined, true).then(f => f[name]));
  canvas.focus();
  // Pause flight during the sensor prompt.
  let interrupted = false;
  tilt.answered = () => { if (interrupted) game.resume(); interrupted = false; };
  const rest = () => { controls.release(); game.pause(); sound.rest(game.heard()); };
  const lamp = new Lamp();
  let flying = false, away = false;
  // The demo is flown by nobody, so nobody has to be watching.
  if (!here.has("demo")) {
    addEventListener("blur", () => { if (!tilt.asking) rest(); });
    document.addEventListener("visibilitychange", () => { if (document.hidden) { away = true; rest(); } });
    const guard = backPauses(rest);
    canvas.addEventListener("touchend", () => { if (flying) guard(); });
  }

  const full = byId("full");
  full.hidden = !document.fullscreenEnabled;
  full.onclick = () => document.documentElement.requestFullscreen().catch(() => {});
  document.addEventListener("fullscreenchange", () => { full.hidden = !!document.fullscreenElement; canvas.focus(); });

  // Hide the full screen control when the pointer stops.
  let still;
  addEventListener("mousemove", e => {
    if (flying && (e.buttons & 1)) {
      full.classList.remove("wanted");
      document.body.style.cursor = "none";
      return;
    }
    full.classList.add("wanted");
    document.body.style.cursor = "";
    clearTimeout(still);
    still = setTimeout(() => full.classList.remove("wanted"), 2500);
  });

  // Browser tests.
  window.game = game;
  let shown = false, laid = "", pictures = 0, used = null;
  const picture = now => {
    const { width, height } = fit();
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    const c = controls.read(document.hasFocus());
    // Safe area insets can lag a rotation.
    if (`${controls.touched} ${width} ${height}` !== laid || pictures++ % 30 === 0) {
      laid = `${controls.touched} ${width} ${height}`;
      game.glass(controls.touched ? canvas.clientHeight : 0, ...edges());
    }
    if (c.pressed || c.keysPressed) sound.wake();
    look?.(now);
    tilt.watch();
    game.slide(c.lever ?? -1);
    let state;
    try {
      state = game.frame(now / 1000, width, height, c.device, c.buttons, c.pressed, c.keys, c.keysPressed, c.axes, c.pads, c.more);
    } catch (error) {
      console.error(error);
      return stop("Something went wrong while drawing. Reload the page to try again.");
    }
    if (state & LOST) {
      // A phone can drop the GPU while in the background.
      if (away && controls.touched) return location.reload();
      return stop('The graphics card went away. <a href="">Fly again</a>');
    }
    if (state & CLASSIC) return location.assign("/classic.html");
    if (state & KARTS) return location.assign("./karts/");
    flying = !!(state & FLYING);
    if (flying) away = false;
    if (flying && tilt.asking) {
      interrupted = true;
      game.pause();
    }
    if (controls.touched) lamp.keep(flying);
    const kind = (state >> 5 & 7) | (state >> 9 & 8), use = BUTTONS[kind];
    const fight = kind === 8;
    controls.fighting = fight;
    controls.tilted = fight && game.is_tilted();
    small.hidden = fight;
    tilting.hidden = kind < TILTED;
    if (!tilting.hidden) {
      gear.hidden = kind === TILTED_HELICOPTER;
      const position = game.lever();
      if (position !== lastPosition || use !== used) {
        lastPosition = position;
        const mark = fight ? game.lever_mark() : "";
        lever.style.setProperty("--at", position.toFixed(3));
        lever.classList.toggle("fight", fight);
        handle.textContent = mark;
        handle.classList.toggle("hot", mark === "AB" || mark === "BRAKE");
        const travel = Math.round(position * 100);
        lever.ariaValueNow = travel;
        lever.ariaValueText = (mark ? mark + ", " : "") + travel + "% travel";
      }
    }
    if (use !== used) {
      used = use;
      speed.hidden = !use;
      speed.classList.toggle("fight", fight);
      plus.textContent = fight ? "GUN" : "+";
      minus.textContent = fight ? "LOCK" : "−";
      if (use) {
        const [title, faster, slower] = use;
        speed.querySelector("span").textContent = title;
        plus.ariaLabel = faster;
        minus.ariaLabel = slower;
        minus.hidden = !slower;
      }
    }
    if (state & HELICOPTER) bringAnother(0, game, module, !large);
    if (state & TRAINER) bringAnother(1, game, module, !large);
    if (state & AEROPLANE) bringAnother(2, game, module, !large);
    if (state & GUNSHIP) bringAnother(3, game, module, !large);
    if (state & PICKUP) bringAnother(4, game, module, !large);
    document.body.style.cursor = state & FLYING && !full.classList.contains("wanted") ? "none" : "";
    sound.tell(game.heard(), !!(state & QUIET));
    if (state & GROUND) sound.bring("sound-ground");
    if (state & (HELICOPTER | GUNSHIP)) sound.bring("sound-helo");
    if (state & ANTHEM) sound.bring("sound-anthem");
    const settings = game.unsaved();
    if (settings) remembered.write(settings);
    if (game.journey()) return journey.begin();
    const photograph = game.picture();
    if (photograph) keep(photograph, controls.touched);
    if (!shown) {
      shown = true;
      words.classList.add("gone");
      const { together, alone, left } = counts();
      console.log(`[guns] page: ${together} shaders were compiled together and ${alone} alone, ${left} left out`);
      console.log(`[guns] page: flying after ${since()}, ${all} bytes`);
      compileRest();
      bringTheRest(game, module, help, room, map, light, early, valley).then(
        () => console.log(`[guns] page: everything is here after ${since()}`),
        error => console.error("[guns] page: flying on without the rest:", error));
      valley = early = light = null;
    }
    requestAnimationFrame(picture);
  };
  requestAnimationFrame(picture);
}

// Lead with the aircraft. Walking and driving remain available without completing a lesson.
main().catch(error => {
  console.error(error);
  stop("The game could not start. Check the connection and reload the page.");
});
