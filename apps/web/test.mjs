// Opens the built page in a real browser and watches it fly.
//
//   node test.mjs SITE OUT_FOLDER [desk|phone]
//
// SITE is what build.sh made. Needs playwright and its Chromium. Drawing is done in software, so times say nothing about a
// real graphics card.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, mkdir } from "node:fs/promises";
import { join, resolve, extname } from "node:path";
import { chromium } from "playwright";
import { flyWithAThumb } from "./test-phone.mjs";

const [site, out] = process.argv.slice(2, 4).map(p => resolve(p));
const only = process.argv[4];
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
  args: ["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader", "--use-vulkan=swiftshader", "--use-angle=swiftshader",
    "--enable-unsafe-swiftshader", "--enable-features=Vulkan", "--ignore-gpu-blocklist"],
});
try {
  // A browser that cannot draw it is told so, and shown the way to the game that it can play.
  const without = await browser.newPage();
  await without.addInitScript(() => Object.defineProperty(Navigator.prototype, "gpu", { value: undefined }));
  await without.goto(`${address}/`);
  await without.getByText("which this browser does not have").waitFor();
  assert.equal(await without.getByRole("link", { name: "The classic game" }).getAttribute("href"), "/classic.html");
  await without.close();

  if (only !== "desk") await flyWithAThumb(browser, address, out, watch);
  if (only !== "phone") await flyTheDemo();
} finally {
  await browser.close();
  server.close();
}

/** Listens to a page. Anything that goes wrong in it ends the test. */
function watch(page) {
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
  return { heard, well: () => assert(!bad.length, bad.join("\n")) };
}

async function flyTheDemo() {
  const page = await browser.newPage({ viewport: { width: 480, height: 270 } });
  const { heard, well } = watch(page);
  sent = 0;
  await page.goto(`${address}/?demo`);
  await heard("page: flying", 240);
  await page.waitForTimeout(3000);
  await page.screenshot({ path: join(out, "1-first.png") });
  await heard("the land has arrived", 600);
  await heard("everything is here", 600);
  const all = sent;
  await page.waitForTimeout(6000);
  await page.screenshot({ path: join(out, "2-later.png") });
  well();
  console.log(`${(all / 1e6).toFixed(1)} MB sent in all`);
}
