// Opens the built page in a real browser and watches it fly.
//
//   node test.mjs NEXT_FOLDER OUT_FOLDER [OLD_SERVICE_WORKER]
//
// NEXT_FOLDER is what build.sh made. OLD_SERVICE_WORKER is the current game's service-worker.js; with it,
// the page is visited the way a returning player does, with that worker already installed over the whole
// site. Needs playwright and its Chromium. Drawing is done in software, so times say nothing about a
// real graphics card.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { join, resolve, extname } from "node:path";
import { chromium } from "playwright";

const [next, out, old] = process.argv.slice(2).map(p => resolve(p));
await mkdir(out, { recursive: true });
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".json": "application/json" };
const BUILD = "12345";
const ROOT = `<!doctype html><title>root</title><script type="module">
  if (${!!old}) { await navigator.serviceWorker.register("/service-worker.js?v=${BUILD}"); await navigator.serviceWorker.ready; }
  document.title = "ready";</script>`;

let sent = 0;
const server = createServer(async (request, response) => {
  const path = new URL(request.url, "http://x").pathname;
  let body;
  if (path === "/") body = Buffer.from(ROOT);
  else if (path === "/index.html") body = Buffer.from(ROOT);
  else if (path === "/service-worker.js" && old) body = Buffer.from((await readFile(old, "utf8")).replaceAll("__RELEASE_BUILD__", BUILD));
  else if (path === "/offline-manifest.json") {
    const { createHash } = await import("node:crypto");
    const sha256 = createHash("sha256").update(ROOT).digest("hex");
    body = Buffer.from(JSON.stringify({ build: BUILD, assets: [{ url: "/index.html", sha256, size: ROOT.length, core: true }] }));
  } else if (path.startsWith("/next/") && !path.includes("..")) {
    body = await readFile(join(next, path === "/next/" ? "index.html" : path.slice(6))).catch(() => null);
  }
  if (path === "/favicon.ico") return response.writeHead(204).end();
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
const site = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({
  channel: "chromium",
  headless: true,
  // With fewer of these a machine without a graphics card loses the device as soon as a canvas is shown,
  // even for the smallest of pages.
  args: ["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader", "--use-vulkan=swiftshader", "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader", "--enable-features=Vulkan", "--ignore-gpu-blocklist"],
});
try {
  // A browser that cannot draw it is told so, and shown the way to the game that it can play.
  const without = await browser.newPage();
  await without.addInitScript(() => Object.defineProperty(Navigator.prototype, "gpu", { value: undefined }));
  await without.goto(`${site}/next/`);
  await without.getByText("which this browser does not have").waitFor();
  assert.equal(await without.getByRole("link", { name: "The original game" }).getAttribute("href"), "/");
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

  await page.goto(site);
  await page.waitForFunction(() => document.title === "ready");
  sent = 0;
  await page.goto(`${site}/next/?demo`);
  await heard("page: flying", 240);
  await page.waitForTimeout(3000);
  await page.screenshot({ path: join(out, "1-first.png") });
  await heard("the land has arrived", 600);
  await heard("everything is here", 600);
  const all = sent;
  await page.waitForTimeout(6000);
  await page.screenshot({ path: join(out, "2-later.png") });
  assert(!bad.length, bad.join("\n"));
  console.log(`${(all / 1e6).toFixed(1)} MB sent in all`);

  // The current game must not find anything of ours in its way.
  const left = await page.evaluate(async () => ({
    workers: (await navigator.serviceWorker.getRegistrations()).map(r => r.active?.scriptURL),
    kept: (await Promise.all((await caches.keys()).map(async name => (await (await caches.open(name)).keys()).map(k => k.url)))).flat(),
    controlled: !!navigator.serviceWorker.controller,
  }));
  assert.deepEqual(left.workers.map(w => new URL(w).pathname), old ? ["/service-worker.js"] : []);
  assert.equal(left.controlled, !!old);
  assert.deepEqual(left.kept.filter(u => u.includes("/next/data/")), [], "our files are in the current game's store");
  console.log("the current game's worker and store are as they were");
} finally {
  await browser.close();
  server.close();
}
