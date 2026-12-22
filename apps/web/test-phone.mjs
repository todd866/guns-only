// One thumb on a phone, both ways up. Part of test.mjs.
//
// This is Chromium pretending to be a phone. It shows that the page does the right thing with touches. What Safari
// does with a swipe from the edge, a call, heat and its limit on memory only a real phone can show.
import assert from "node:assert/strict";
import { join } from "node:path";

const LANDSCAPE = { width: 844, height: 390 }, PORTRAIT = { width: 390, height: 844 };
const EDGES = new Map([[LANDSCAPE, { left: 47, right: 47, top: 0, bottom: 21 }], [PORTRAIT, { left: 0, right: 0, top: 47, bottom: 34 }]]);
const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1";
/** Pixels to a point. A real phone has 3; drawn in software, more than 1 takes seconds a picture. */
const SHARP = Number(process.env.SHARP ?? 1);
const AIR = 1, MENU = 2;

/** Adds up what the page asks of the graphics card, and keeps the program's memory where it can be measured. */
function countMemory() {
  const held = window.held = { graphics: 0, most: 0 };
  const texels = ({ size, format, sampleCount = 1, mipLevelCount = 1, dimension = "2d" }) => {
    const [w, h = 1, d = 1] = Symbol.iterator in size ? [...size] : [size.width, size.height, size.depthOrArrayLayers];
    const block = /^(astc-4x4|bc[1-7]|etc2)/.test(format) ? 1 : /^(r8|stencil8)/.test(format) ? 1 : /^(rg8|r16|depth16)/.test(format) ? 2
      : /^(rgba16|rg32)/.test(format) ? 8 : /^rgba32/.test(format) ? 16 : 4;
    let all = 0;
    for (let i = 0; i < mipLevelCount; i++) all += Math.max(1, w >> i) * Math.max(1, h >> i) * (dimension === "3d" ? Math.max(1, d >> i) : d);
    return all * block * sampleCount;
  };
  const count = (name, size) => {
    const make = GPUDevice.prototype[name];
    GPUDevice.prototype[name] = function (what) {
      const made = make.call(this, what), bytes = size(what), end = made.destroy;
      held.most = Math.max(held.most, held.graphics += bytes);
      let there = true;
      made.destroy = () => { if (there) held.graphics -= bytes; there = false; end.call(made); };
      return made;
    };
  };
  if (window.GPUDevice) {
    count("createTexture", texels);
    count("createBuffer", what => what.size);
  }
  const run = WebAssembly.instantiate;
  WebAssembly.instantiate = async (...given) => {
    const made = await run(...given);
    held.program = (made.instance ?? made).exports.memory;
    return made;
  };
}

export async function flyWithAThumb(browser, address, out, watch) {
  const context = await browser.newContext({ viewport: LANDSCAPE, deviceScaleFactor: SHARP, isMobile: true, hasTouch: true, userAgent: IPHONE });
  const page = await context.newPage();
  const { heard, well } = watch(page);
  await page.addInitScript(countMemory);
  const glass = await context.newCDPSession(page);
  const turn = async way => {
    await page.setViewportSize(way);
    await glass.send("Emulation.setSafeAreaInsetsOverride", { insets: EDGES.get(way) });
  };
  /** Every finger on the glass from now on. */
  const touch = (type, at, more) => glass.send("Input.dispatchTouchEvent", { type, touchPoints: at.map(([x, y], id) => ({ x, y, id })), ...more });
  const fingers = (type, ...at) => touch(type, at);
  const lift = () => fingers("touchEnd");
  const tap = async (x, y) => {
    // A busy machine may take a second over what a finger does in a tenth, so say when it was.
    const timestamp = Date.now() / 1000;
    await touch("touchStart", [[x, y]], { timestamp });
    await touch("touchEnd", [], { timestamp: timestamp + 0.08 });
  };
  const state = async () => {
    const [heading, bank, climb, knots, where] = await page.evaluate(() => [...window.game.state()]);
    return { heading, bank, climb, knots, where };
  };
  const until = async (what, is, seconds = 180) => {
    let s;
    for (const end = Date.now() + seconds * 1000; Date.now() < end;) {
      s = await state();
      if (is(s)) return s;
      well();
      await page.waitForTimeout(100);
    }
    assert.fail(`${what}: ${JSON.stringify(s)}`);
  };
  const picture = name => page.screenshot({ path: join(out, `${name}.png`), timeout: 180_000 });

  // The land waits until the thumb has been tried: drawn in software, it leaves less than a picture a second.
  let bringLand;
  const wanted = new Promise(go => { bringLand = go; });
  await page.route("**/data/world-*", async route => { await wanted; await route.continue(); });

  await turn(LANDSCAPE);
  await page.goto(`${address}/`);
  await heard("page: flying", 400);
  await page.waitForTimeout(1500);
  await picture("phone-1-first");

  // The first few pixels lean it, more leans it more, and it turns that way.
  const before = await until("level to begin with", s => s.where === AIR && Math.abs(s.bank) < 1);
  await fingers("touchStart", [200, 250]);
  await fingers("touchMove", [210, 250]);
  await until("ten pixels lean the jet", s => s.bank > 3);
  await fingers("touchMove", [250, 250]);
  await until("fifty pixels lean it further", s => s.bank > 25);
  await until("a slide right turns right", s => (s.heading - before.heading + 540) % 360 - 180 > 5);
  await picture("phone-2-lean");
  await fingers("touchMove", [150, 250]);
  await until("and back the other way", s => s.bank < -25);
  await lift();
  await until("lifting levels it", s => Math.abs(s.bank) < 2);

  await fingers("touchStart", [600, 300]);
  await fingers("touchMove", [600, 250]);
  await until("a slide up climbs", s => s.climb > 4);
  await fingers("touchMove", [600, 345]);
  await until("a slide down dives", s => s.climb < -2);
  // A second thumb looks round, and neither of them opens the menu.
  await fingers("touchStart", [600, 345], [300, 200]);
  await fingers("touchMove", [600, 330], [360, 200]);
  await page.waitForTimeout(700);
  await picture("phone-3-look");
  await lift();
  await until("letting go levels it", s => s.where === AIR && Math.abs(s.climb) < 1.5);

  // By now it has offered to change the speed.
  const faster = page.getByRole("button", { name: "Faster" });
  await faster.waitFor({ timeout: 60_000 });
  for (const name of ["Faster", "Slower"]) {
    const box = await page.getByRole("button", { name }).boundingBox();
    assert(box.width >= 44 && box.height >= 44, `${name} is ${box.width} by ${box.height}`);
    assert(box.x + box.width <= LANDSCAPE.width - 47, `${name} is under the notch`);
  }
  const slow = (await state()).knots;
  const { x, y } = await faster.boundingBox();
  await tap(x + 24, y + 24);
  await tap(x + 24, y + 24);
  await until("two taps make it faster", s => s.where === AIR && s.knots > slow + 25);

  await tap(400, 200);
  await until("a tap is the menu", s => s.where === MENU);
  assert(await faster.isHidden(), "the buttons go away with the flight");
  await picture("phone-4-menu");
  // The menu has twelve lines: resume first, the helicopter fourth, the view sixth and the controls ninth.
  const line = (i, count, [across, tall], e, columns) => {
    const down = Math.ceil(count / columns), middle = (tall + e.top - e.bottom) / 2;
    const step = Math.min(56, (tall - e.top - e.bottom - 28) / down);
    return [columns === 1 ? across / 2 : across / 2 + (i < down ? -160 : 160), middle + (i % down - down / 2 + 0.5) * step];
  };
  await tap(...line(8, 12, [844, 390], EDGES.get(LANDSCAPE), 2));
  await page.waitForTimeout(1000);
  await picture("phone-5-controls");
  await tap(400, 200);
  await page.waitForTimeout(500);
  assert.equal((await state()).where, MENU, "a tap puts the card away and not the menu");
  await tap(...line(0, 12, [844, 390], EDGES.get(LANDSCAPE), 2));
  await until("resume", s => s.where === AIR);

  // Going back pauses. It does not leave.
  await page.goBack();
  await until("back is the menu", s => s.where === MENU);
  await tap(...line(0, 12, [844, 390], EDGES.get(LANDSCAPE), 2));
  await until("resume again", s => s.where === AIR);

  // A call, a lock or another tab.
  await fingers("touchStart", [200, 250]);
  await fingers("touchMove", [260, 250]);
  await page.evaluate(() => {
    Object.defineProperty(document, "hidden", { configurable: true, get: () => true });
    document.dispatchEvent(new Event("visibilitychange"));
    delete document.hidden;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await until("put away, it waits", s => s.where === MENU);
  await glass.send("Input.dispatchTouchEvent", { type: "touchCancel", touchPoints: [] });

  // Upright, in the middle of all that.
  await turn(PORTRAIT);
  await page.waitForTimeout(1500);
  await picture("phone-6-upright-menu");
  await tap(...line(0, 12, [390, 844], EDGES.get(PORTRAIT), 1));
  await until("resume upright", s => s.where === AIR);
  await until("and nobody is leaning on it", s => Math.abs(s.bank) < 2);
  await fingers("touchStart", [200, 600]);
  await fingers("touchMove", [160, 590]);
  await until("a slide left leans left", s => s.bank < -15);
  await picture("phone-7-upright");
  await lift();

  const still = await page.evaluate(() => [scrollX, scrollY, visualViewport.scale, String(getSelection())]);
  assert.deepEqual(still, [0, 0, 1, ""], "the page itself never moves");

  bringLand();
  await heard("the land has arrived", 900);
  await heard("everything is here", 900);
  await page.waitForTimeout(4000);
  await picture("phone-8-upright-land");
  await turn(LANDSCAPE);
  await fingers("touchStart", [200, 200]);
  await fingers("touchMove", [225, 215]);
  await page.waitForTimeout(6000);
  await picture("phone-9-land");
  await lift();
  await tap(400, 200);
  await until("the menu again", s => s.where === MENU);
  await tap(...line(5, 12, [844, 390], EDGES.get(LANDSCAPE), 2));
  await tap(...line(0, 12, [844, 390], EDGES.get(LANDSCAPE), 2));
  await until("resume in the cockpit", s => s.where === AIR);
  await page.waitForTimeout(3000);
  await picture("phone-10-cockpit");

  // The helicopter, whose files come only now, and not before the wait has been seen. Its buttons go up and down.
  let bringHelicopter, asked = 0;
  const seen = new Promise(go => { bringHelicopter = go; });
  await page.route(/\/data\/(heron|ship)_/, async route => { asked++; await seen; await route.continue(); });
  await tap(400, 200);
  await until("the menu once more", s => s.where === MENU);
  await tap(...line(3, 12, [844, 390], EDGES.get(LANDSCAPE), 2));
  await page.waitForTimeout(500);
  await picture("phone-11-helicopter-menu");
  await tap(...line(0, 12, [844, 390], EDGES.get(LANDSCAPE), 2));
  await page.waitForTimeout(500);
  await picture("phone-12-helicopter-wait");
  assert.equal((await state()).where, MENU, "it waits for the files");
  assert(asked > 0, "and has asked for them");
  bringHelicopter();
  await heard("the helicopter is here", 300);
  await until("in the helicopter", s => s.where === AIR && s.knots < 120, 300);
  const up = page.getByRole("button", { name: "Up", exact: true });
  await up.waitFor({ timeout: 60_000 });
  await picture("phone-13-helicopter");
  const at = await up.boundingBox();
  await fingers("touchStart", [at.x + 24, at.y + 24]);
  await until("held, it climbs", s => s.climb > 5);
  await lift();
  await fingers("touchStart", [200, 250]);
  await fingers("touchMove", [200, 190]);
  await until("a slide up goes ahead", s => s.knots > 30);
  await lift();
  await until("letting go stops it", s => s.knots < 8, 400);
  await picture("phone-14-helicopter-stopped");
  well();

  const { graphics, most, program } = await page.evaluate(() => ({ ...window.held, program: window.held.program?.buffer.byteLength ?? 0 }));
  const mb = n => `${(n / 1e6).toFixed(0)} MB`;
  console.log(`phone: ${mb(graphics)} for the graphics card, ${mb(most)} at most, and ${mb(program)} for the program`);
  await page.close();

  // A visit that died while it took memory leaves its mark, and the next one asks for less.
  const again = await context.newPage();
  const next = watch(again);
  await again.addInitScript(() => localStorage.setItem("guns-only-short", JSON.stringify({ deaths: 1, marked: true, at: Date.now() })));
  await again.goto(`${address}/`);
  await next.heard("this one does without the land", 400);
  await next.heard("everything is here", 60);
  assert.equal(await again.evaluate(() => JSON.parse(localStorage.getItem("guns-only-short")).deaths), 2);
  await context.close();
}
