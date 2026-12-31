// Run against the packed site, without asking for a camera or starting game audio.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile, readdir } from "node:fs/promises";
import { join } from "node:path";
import { chromium } from "playwright";

const [root, frames] = process.argv.slice(2);
const code = (await readdir(join(root, "play"))).find(name => name.startsWith("code-"));
const server = createServer(async (req, res) => {
  try {
    if (req.url === "/?audioQa=silent") {
      res.setHeader("Content-Type", "text/html");
      const html = await readFile(join(root,"index.html"),"utf8");
      return res.end(html.replace(/<script type="module".*?<\/script>/, ""));
    }
    if (frames && /^\/(ahead|left|right|up|down)\.png$/.test(req.url)) {
      res.setHeader("Content-Type", "image/png");
      return res.end(await readFile(join(frames, req.url.slice(1))));
    }
    if (req.url === "/favicon.ico" || req.url === "/favicon.png") return res.writeHead(204).end();
    if (!req.url.startsWith("/play/") || req.url.includes("..")) throw Error();
    res.setHeader("Content-Type", req.url.endsWith(".wasm") ? "application/wasm" : "text/javascript");
    res.end(await readFile(join(root, req.url)));
  } catch { res.writeHead(404).end(); }
});
let browser;
try {
  await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
  browser = await chromium.launch({ headless: true, executablePath: process.env.HEADLESS_CHROME });
  const page = await browser.newPage();
  page.on("pageerror", e => console.error(e));
  page.on("console", msg => { if (msg.type()==="error") console.error(msg.text()); });
  await page.goto("http://127.0.0.1:" + server.address().port + "/?audioQa=silent");
  await page.evaluate(async path => {
    const { tracking } = await import(path);
    window.samples = [];
    window.cameras = [];
    const canvas = document.createElement("canvas");
    canvas.width = 640; canvas.height = 480;
    const ctx = canvas.getContext("2d");
    setInterval(() => {
      if (window.face) ctx.drawImage(window.face, 0, 0);
      else ctx.fillRect(0, 0, canvas.width, canvas.height);
    }, 50);
    Object.defineProperty(navigator.mediaDevices, "getUserMedia", { value: async options => {
      if (options.audio !== false) throw Error("unexpected audio");
      const stream = canvas.captureStream(20);
      cameras.push(stream.getTracks()[0]);
      if (window.delay) await new Promise(resolve => { window.proceed = resolve; });
      return stream;
    } });
    document.getElementById("tracking").hidden = false;
    document.getElementById("full").classList.add("wanted");
    tracking({ writes: () => false, head_pose: (...s) => samples.push(s) }, document.querySelector("#track"), document.querySelector("#recenter"));
  }, "/play/" + code + "/tracking.js");
  assert.equal(await page.evaluate(() => cameras.length), 0);
  await page.click("#track");
  await page.waitForFunction(() => document.querySelector("#track").textContent.includes("Finding face"));
  if (frames) {
    // Send pixels through the real capture, worker and pose adapter. Allow
    // the video tracker to settle before measuring relative to the neutral.
    const sample = async name => {
      await page.evaluate(async name => {
        const image = await createImageBitmap(await (await fetch("/" + name + ".png")).blob());
        window.face?.close();
        window.face = image;
        window.samples.length = 0;
      }, name);
      await page.waitForFunction(() => samples.length >= 14);
      return page.evaluate(() => samples.at(-1));
    };
    const [centre, level] = await sample("ahead");
    for (const [name, x, y] of [["left",-1,0], ["right",1,0], ["up",0,1], ["down",0,-1]]) {
      const [yaw, pitch] = await sample(name);
      const right = yaw - centre, up = pitch - level;
      const along = x * right + y * up;
      console.log(name, "right", right * 180/Math.PI, "up", up * 180/Math.PI);
      assert.ok(along > 0.14 && along < 0.65 && Math.abs(y*right - x*up) < along/2, name);
    }
    await page.evaluate(() => { window.face.close(); window.face = null; });
    await page.waitForFunction(() => document.querySelector("#track").textContent.includes("Finding face"));
  }
  await page.keyboard.press("Alt+j");
  assert.deepEqual(await page.evaluate(() => samples.at(-1)), [0,0,true]);
  await page.keyboard.press("Alt+k");
  assert.equal(await page.evaluate(() => cameras[0].readyState), "ended");
  await page.evaluate(() => { window.delay = true; });
  await page.click("#track");
  await page.waitForFunction(() => !!window.proceed);
  await page.click("#track");
  await page.evaluate(() => proceed());
  await page.waitForFunction(() => cameras[1].readyState === "ended");
  await page.evaluate(() => { window.delay = false; });
  await page.click("#track");
  await page.waitForFunction(() => cameras.length === 3);
  await page.evaluate(() => window.dispatchEvent(new Event("pagehide")));
  assert.equal(await page.evaluate(() => cameras[2].readyState), "ended");
  console.log("Camera inference, neutral reset, stop, pending permission cancellation and page exit passed");
} finally {
  await browser?.close();
  server.close();
}
