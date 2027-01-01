// Silent Playwright check of the built site.
//   node test.mjs SITE OUT_FOLDER [demo|phone|tilt|first|pilot|terrain|mail|travel|low|flypast|loop|closed|gravel|drive|duel|foot|day|quad|trail|rejoin|desk|upright|lying] [MAP...|desk|upright]
// SITE comes from build.sh. Default to all demo maps in main.js.
// Uses software Chromium. Timings do not measure GPU performance.
import { SLOW } from "./test-menus.mjs";
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { join, resolve, extname } from "node:path";
import { chromium } from "playwright";
import { driveAbout, flyTheDrone, flyTheDuel, flyTheFlypast, flyTheLaps, flyToTheBar, flyTheLoop, flyTheLowRoute, flyTheRejoin, flyTheTrail, goOnFoot, goThroughADay, goToAlaska, openInAFight, readTheMail, visitByAPilot, visitForTheFirstTime, waitForTerrain } from "./test-journey.mjs";
import { flyByTilting } from "./test-tilt.mjs";
import { flyWithAThumb, listenIn, loudness } from "./test-phone.mjs";

const [site, out] = process.argv.slice(2, 4).map(p => resolve(p));
const only = process.argv[4];
const maps = process.argv.length > 5 ? process.argv.slice(5) : ["canyon", "alaska"];
// `mail` and `travel` go twice, at a desk and with a thumb on an upright telephone. Named after them, the one alone.
const kinds = ["desk", "upright"].filter(kind => !process.argv[5] || process.argv[5] === kind);
await mkdir(out, { recursive: true });
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript" };

let sent = 0;
const server = createServer(async (request, response) => {
  const path = new URL(request.url, "http://x").pathname;
  let body = path.includes("..") ? null : await readFile(join(site, path.endsWith("/") ? path + "index.html" : path)).catch(() => null);
  if (path === "/favicon.png" || path === "/manifest.webmanifest") return response.writeHead(204).end();
  if (!body) {
    console.log(`404 ${path}`);
    return response.writeHead(404).end();
  }
  const type = TYPES[path.endsWith("/") ? ".html" : extname(path)] ?? "application/octet-stream";
  const headers = { "content-type": type, "accept-ranges": "bytes", "cache-control": "max-age=600" };
  const range = /^bytes=(\d+)-(\d+)$/.exec(request.headers.range ?? "");
  if (range) {
    const [from, to] = [Number(range[1]), Math.min(Number(range[2]), body.length - 1)];
    headers["content-range"] = `bytes ${from}-${to}/${body.length}`;
    body = body.subarray(from, to + 1);
  }
  sent += body.length;
  response.writeHead(range ? 206 : 200, { ...headers, "content-length": body.length }).end(body);
});
await new Promise(go => server.listen(0, "127.0.0.1", go));
const address = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({
  channel: "chromium",
  headless: true,
  // Software rendering loses the device without these flags.
  args: ["--mute-audio", "--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader", "--use-vulkan=swiftshader", "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader", "--enable-features=Vulkan", "--ignore-gpu-blocklist"],
});
try {
  // Check the fallback for unsupported browsers.
  const without = await browser.newPage();
  await without.addInitScript(() => Object.defineProperty(Navigator.prototype, "gpu", { value: undefined }));
  await without.goto(`${address}/`);
  await without.getByText("which this browser does not have").waitFor();
  assert.equal(await without.getByRole("link", { name: "The classic game" }).getAttribute("href"), "/classic.html");

  // Audio thread, two seconds of cruise then pause.
  const sound = await without.evaluate(async () => {
    const code = document.querySelector("script[type=module][src]").src;
    const [{ fetchFile }, { FILES }] = await Promise.all(["files.js", "manifest.js"].map(f => import(new URL(f, code))));
    const program = await fetchFile(new URL("../", code), FILES.sound);
    const seconds = 20;
    const context = new OfflineAudioContext(2, seconds * 48000, 48000);
    await context.audioWorklet.addModule(new URL("worklet.js", code));
    const node = new AudioWorkletNode(context, "jet", { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { program } });
    let broke = false;
    node.onprocessorerror = () => { broke = true; };
    node.connect(context.destination);
    // Decode recordings on a separate thread.
    const pack = await fetchFile(new URL("../", code), FILES["sound-flight"]);
    const clips = await new Promise((resolve, reject) => {
      const opener = new Worker(new URL("opener.js", code), { type: "module" }), clips = [];
      opener.onerror = reject;
      opener.onmessage = ({ data }) => data ? clips.push(data) : resolve(clips);
      opener.postMessage({ program, pack });
    });
    for (const clip of clips) node.port.postMessage(clip);
    // In the order of `Heard` in guns-audio.
    const { exports: run } = await WebAssembly.instantiate(await WebAssembly.compile(program));
    const cruise = new Float32Array(run.guns_sound_size());
    Object.assign(cruise, { 1: 1, 2: 1, 5: 0.6, 7: 26000, 8: 0.62, 9: 2, 17: 1 });
    const say = heard => { node.port.postMessage(heard); return new Promise(later => setTimeout(later, 200)); };
    context.suspend(0).then(() => say(cruise)).then(() => context.resume());
    context.suspend(2).then(() => say(Object.assign(cruise.slice(), { 1: 0 }))).then(() => context.resume());
    const began = performance.now();
    const made = await context.startRendering();
    const cost = (performance.now() - began - 400) / seconds;
    const loud = (from, to) => Math.max(...[0, 1].map(side => {
      const part = made.getChannelData(side).subarray(from * 48000, to * 48000);
      return Math.sqrt(part.reduce((sum, x) => sum + x * x, 0) / part.length);
    }));
    return { broke, cruise: loud(1, 2), paused: loud(3, seconds), cost, clips: clips.length, bytes: FILES.sound.bytes, flight: FILES["sound-flight"].bytes, ground: FILES["sound-ground"].bytes };
  });
  console.log(`page: sound ${JSON.stringify(sound)}`);
  assert(!sound.broke && sound.cruise > 0.01 && sound.cruise < 0.3 && sound.paused === 0 && sound.clips === 16, "the synthesiser in the browser");
  await without.close();

  const wanted = part => !only || only === part;
  if (wanted("first")) await openInAFight(browser, address, watch);
  if (wanted("terrain")) await waitForTerrain(browser, address, watch);
  if (wanted("pilot")) await visitByAPilot(browser, address, out, watch);
  for (const kind of ["desk", "upright", "lying"]) if (wanted(kind)) await visitForTheFirstTime(browser, address, out, watch, kind);
  if (wanted("phone")) await flyWithAThumb(browser, address, out, watch);
  if (wanted("tilt")) await flyByTilting(browser, address, out, watch);
  if (wanted("mail")) for (const kind of kinds) await readTheMail(browser, address, out, watch, kind);
  if (wanted("travel")) for (const kind of kinds) await goToAlaska(browser, address, out, watch, kind);
  if (wanted("low")) await flyTheLowRoute(browser, address, out, watch);
  if (wanted("flypast")) await flyTheFlypast(browser, address, out, watch);
  if (wanted("loop")) await flyTheLoop(browser, address, out, watch);
  if (wanted("rejoin")) await flyTheRejoin(browser, address, out, watch);
  if (wanted("closed")) await flyTheLaps(browser, address, out, watch);
  if (wanted("drive")) await driveAbout(browser, address, out, watch);
  if (wanted("duel")) await flyTheDuel(browser, address, out, watch);
  if (wanted("day")) await goThroughADay(browser, address, out, watch);
  if (wanted("foot")) await goOnFoot(browser, address, out, watch);
  if (wanted("quad")) await flyTheDrone(browser, address, out, watch);
  if (wanted("gravel")) await flyToTheBar(browser, address, out, watch);
  if (wanted("trail")) await flyTheTrail(browser, address, out, watch);
  if (wanted("demo")) for (const map of maps) await flyTheDemo(map);
} finally {
  await browser.close();
  server.close();
}

/** Listens to a page. Anything that goes wrong in it ends the test. */
function watch(page) {
  const lines = [], bad = [];
  // To leave a page, it must first finish its picture, and without a graphics card that and what is queued behind it take a while.
  page.setDefaultNavigationTimeout(SLOW * 120_000);
  page.on("console", m => { lines.push(m.text()); console.log(m.text()); if (m.type() === "error") bad.push(m.text()); });
  page.on("pageerror", e => bad.push(String(e)));
  const heard = async (text, seconds) => {
    for (const end = Date.now() + SLOW * seconds * 1000; Date.now() < end;) {
      const line = lines.find(l => l.includes(text));
      if (line) return line;
      assert(!bad.length, bad.join("\n"));
      await new Promise(later => setTimeout(later, 100));
    }
    assert.fail(`never heard "${text}"`);
  };
  return { heard, lines, well: () => assert(!bad.length, bad.join("\n")) };
}

async function flyTheDemo(map) {
  const page = await browser.newPage({ viewport: { width: 480, height: 270 } });
  const { heard, lines, well } = watch(page);
  await page.addInitScript(listenIn);
  sent = 0;
  await page.goto(`${address}/?demo&map=${map}`);
  await heard("page: flying", 240);
  await page.waitForTimeout(3000);
  await page.screenshot({ path: join(out, `${map}-1-first.png`), timeout: 180_000 });
  // Measure before the silent pause menu.
  assert(!lines.some(l => l.includes("page: sound at")), "nothing plays before anybody has pressed anything");
  await page.keyboard.press("KeyI");
  await heard("page: sound at", 60);
  await heard("sound-flight is open", 60);
  // It swells from picture to picture, and without a graphics card those are seconds apart.
  let level;
  for (const end = Date.now() + SLOW * 60_000; ; ) {
    await page.waitForTimeout(3000);
    level = await loudness(page);
    if (level[1] > 0.002 || Date.now() > end) break;
  }
  console.log(`page: sound is ${level}`);
  assert(level[0] === "running" && level[1] > 0.002, "the flight is heard");
  // Draft terrain precedes full detail.
  await heard("the land has arrived", 600);
  await page.screenshot({ path: join(out, `${map}-2-draft.png`), timeout: 180_000 });
  await heard("everything is here", 600);
  const all = sent;
  await page.screenshot({ path: join(out, `${map}-3-later.png`), timeout: 180_000 });
  well();
  console.log(`${(all / 1e6).toFixed(1)} MB sent in all for ${map}`);
  await page.close();
}
