// Opens the built page in a real browser and watches it fly.
//
//   node test.mjs SITE OUT_FOLDER [MAP...]
//
// SITE is what build.sh made, and each MAP a name from main.js; all of them if none is given. Needs playwright and its Chromium. Drawing is done in software, so times say nothing about a
// real graphics card. Sound is measured and never played.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { join, resolve, extname } from "node:path";
import { chromium } from "playwright";

const [site, out] = process.argv.slice(2).map(p => resolve(p));
const maps = process.argv.length > 4 ? process.argv.slice(4) : ["canyon", "alaska"];
await mkdir(out, { recursive: true });
const TYPES = { ".html": "text/html", ".js": "text/javascript" };

let sent = 0;
const server = createServer(async (request, response) => {
  const path = new URL(request.url, "http://x").pathname;
  let body = path.includes("..") ? null : await readFile(join(site, path === "/" ? "index.html" : path)).catch(() => null);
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
  // With fewer of these a machine without a graphics card loses the device as soon as a canvas is shown,
  // even for the smallest of pages.
  args: ["--mute-audio", "--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader", "--use-vulkan=swiftshader", "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader", "--enable-features=Vulkan", "--ignore-gpu-blocklist"],
});
try {
  // A browser that cannot draw it is told so, and shown the way to the game that it can play.
  const without = await browser.newPage();
  await without.addInitScript(() => Object.defineProperty(Navigator.prototype, "gpu", { value: undefined }));
  await without.goto(`${address}/`);
  await without.getByText("which this browser does not have").waitFor();
  assert.equal(await without.getByRole("link", { name: "The classic game" }).getAttribute("href"), "/classic.html");

  // The synthesiser on a real audio thread, faster than life: two seconds of cruise, then a pause.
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
    // The recordings, opened on a thread of their own as the page does.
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
  assert(!sound.broke && sound.cruise > 0.01 && sound.cruise < 0.3 && sound.paused === 0 && sound.clips === 12, "the synthesiser in the browser");
  await without.close();

  const page = await browser.newPage({ viewport: { width: 480, height: 270 } });
  const lines = [], bad = [];
  page.on("console", m => { lines.push(m.text()); console.log(m.text()); if (m.type() === "error") bad.push(m.text()); });
  page.on("pageerror", e => bad.push(String(e)));
  const heard = async (text, seconds) => {
    for (const end = Date.now() + seconds * 1000; Date.now() < end;) {
      const line = lines.find(l => l.includes(text));
      if (line) return line;
      assert(!bad.length, bad.join("\n"));
      await new Promise(later => setTimeout(later, 100));
    }
    assert.fail(`never heard "${text}"`);
  };

  // Listens in where the sound leaves for the speakers.
  await page.addInitScript(() => {
    const connect = AudioNode.prototype.connect;
    AudioNode.prototype.connect = function (to, ...rest) {
      if (this instanceof AudioWorkletNode) {
        window.ear = new AnalyserNode(this.context, { fftSize: 32768 });
        connect.call(this, window.ear);
      }
      return connect.call(this, to, ...rest);
    };
  });
  sent = 0;
  await page.goto(`${address}/?demo`);
  await heard("page: flying", 240);
  await page.waitForTimeout(3000);
  await page.screenshot({ path: join(out, "1-first.png") });
  await heard("the land has arrived", 600);
  await heard("everything is here", 600);
  const all = sent;
  assert(!lines.some(l => l.includes("page: sound at")), "nothing plays before anybody has pressed anything");
  await page.keyboard.press("KeyI");
  await heard("page: sound at", 60);
  await heard("sound-flight is open", 60);
  await page.waitForTimeout(6000);
  const level = await page.evaluate(() => {
    const samples = new Float32Array(window.ear.fftSize);
    window.ear.getFloatTimeDomainData(samples);
    return [window.ear.context.state, Math.sqrt(samples.reduce((sum, x) => sum + x * x, 0) / samples.length)];
  });
  console.log(`page: sound is ${level}`);
  assert(level[0] === "running" && level[1] > 0.002, "the flight is heard");
  await page.screenshot({ path: join(out, "2-later.png") });
  assert(!bad.length, bad.join("\n"));
  console.log(`${(all / 1e6).toFixed(1)} MB sent in all`);

  // A visitor who has never been here: flying at once, and in the first mission as soon as its valley comes.
  lines.length = 0;
  await page.goto(`${address}/`);
  await heard("page: flying", 240);
  await page.keyboard.press("ArrowRight");
  await page.waitForTimeout(3000);
  await page.screenshot({ path: join(out, "3-visitor.png") });
  await heard("the land has arrived", 900);
  await page.waitForTimeout(8000);
  await page.keyboard.down("Space");
  await page.waitForTimeout(4000);
  await page.screenshot({ path: join(out, "4-mission.png") });
  await page.keyboard.up("Space");
  assert(!bad.length, bad.join("\n"));

  for (const map of maps) {
    const page = await browser.newPage({ viewport: { width: 480, height: 270 } });
    const lines = [], bad = [];
    page.on("console", m => { lines.push(m.text()); console.log(m.text()); if (m.type() === "error") bad.push(m.text()); });
    page.on("pageerror", e => bad.push(String(e)));
    const heard = async (text, seconds) => {
      for (const end = Date.now() + seconds * 1000; Date.now() < end;) {
        const line = lines.find(l => l.includes(text));
        if (line) return line;
        assert(!bad.length, bad.join("\n"));
        await new Promise(later => setTimeout(later, 100));
      }
      assert.fail(`never heard "${text}"`);
    };

    sent = 0;
    await page.goto(`${address}/?demo&map=${map}`);
    await heard("page: flying", 240);
    await page.waitForTimeout(3000);
    await page.screenshot({ path: join(out, `${map}-1-first.png`) });
    // First a draft of the land, soon, and later all of it.
    await heard("the land has arrived", 600);
    await page.screenshot({ path: join(out, `${map}-2-draft.png`) });
    await heard("everything is here", 600);
    const all = sent;
    await page.waitForTimeout(6000);
    await page.screenshot({ path: join(out, `${map}-3-later.png`) });
    assert(!bad.length, bad.join("\n"));
    console.log(`${(all / 1e6).toFixed(1)} MB sent in all for ${map}`);
    await page.close();
  }
} finally {
  await browser.close();
  server.close();
}
