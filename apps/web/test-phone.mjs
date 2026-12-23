// One thumb on a phone, both ways up. Part of test.mjs.
//
// This is Chromium pretending to be a phone. It shows that the page does the right thing with touches. What Safari
// does with a swipe from the edge, a call, heat and its limit on memory only a real phone can show.
import assert from "node:assert/strict";
import { join } from "node:path";

const LANDSCAPE = { width: 844, height: 390 }, PORTRAIT = { width: 390, height: 844 };
const EDGES = new Map([[LANDSCAPE, { left: 47, right: 47, top: 0, bottom: 21 }], [PORTRAIT, { left: 0, right: 0, top: 47, bottom: 34 }]]);
export const IPHONE = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1";
/** Pixels to a point. A real phone has 3; drawn in software, more than 1 takes seconds a picture. */
const SHARP = Number(process.env.SHARP ?? 1);
const AIR = 1, MENU = 2;
const LINE_UP = 1, ROTATE = 3, AWAY = 4, HOME = 5, INITIAL = 6, BREAK = 7, FINAL = 10, ROLL_OUT = 11;

/** Runs in the page. Listens in where the sound leaves for the speakers. */
export function listenIn() {
  const connect = AudioNode.prototype.connect;
  AudioNode.prototype.connect = function (to, ...rest) {
    if (this instanceof AudioWorkletNode) {
      window.ear = new AnalyserNode(this.context, { fftSize: 32768 });
      connect.call(this, window.ear);
    }
    return connect.call(this, to, ...rest);
  };
}

/** Whether the page's sound runs, and how loud the last of it was. */
export const loudness = page => page.evaluate(() => {
  const samples = new Float32Array(window.ear.fftSize);
  window.ear.getFloatTimeDomainData(samples);
  return [window.ear.context.state, Math.sqrt(samples.reduce((sum, x) => sum + x * x, 0) / samples.length)];
});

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

/** Fingers, through the browser's own door for testers. */
export function touching(glass) {
  /** Every finger on the glass from now on. */
  const touch = (type, at, more) => glass.send("Input.dispatchTouchEvent", { type, touchPoints: at.map(([x, y], id) => ({ x, y, id })), ...more });
  const tap = async (x, y) => {
    // A busy machine may take a second over what a finger does in a tenth, so say when it was.
    const timestamp = Date.now() / 1000;
    await touch("touchStart", [[x, y]], { timestamp });
    await touch("touchEnd", [], { timestamp: timestamp + 0.08 });
  };
  return { touch, tap };
}

/** Everything there is to fly, over the valley, in the order of `Go::VALLEY` in menu.rs. */
export const GO = ["photographs", "light", "about", "take off", "land", "straight in", "follow", "ramp", "first", "school", "helicopter", "to alaska"];
/** The same where two people can sit in front of it, in the order of `Go::VALLEY_FOR_TWO`: anything but a phone. */
export const GO_FOR_TWO = GO.toSpliced(GO.indexOf("ramp"), 0, "for two");
/** Flight school's own page, in the order of `Go::SCHOOL`. */
export const SCHOOL = ["about", "take off", "overhead", "straight in", "closed", "follow", "loop", "no radio", "to valley"];
/** And over Alaska, in the order of `Go::ALASKA`. */
export const GO_ALASKA = ["push", "low", "flypast", "lead", "trail", "back", "tow", "drive", "errand", "drone", "gravel", "knik arm", "ramp", "take off 24", "take off 06", "break 06", "break 24", "palmer", "when", "helicopter", "to valley"];

/** The middle of a line of a list, laid out as glass.rs does. */
export function lines(i, count, { width: across, height: tall }, e) {
  const columns = across > tall ? 2 : 1;
  const down = Math.ceil(count / columns), middle = (tall + e.top - e.bottom) / 2;
  const step = Math.min(56, (tall - e.top - e.bottom - 24) / down);
  return [columns === 1 ? across / 2 : across / 2 + (i < down ? -160 : 160), middle + (i % down - down / 2 + 0.5) * step];
}

/** The middle of an answer to how to steer, laid out as glass.rs does. */
export function steering(which, { width, height }, e) {
  return [(width + e.left - e.right) / 2, (height + e.top - e.bottom) / 2 - 72 + 20 + 36 + which * 82];
}

export async function flyWithAThumb(browser, address, out, watch) {
  const context = await browser.newContext({ viewport: LANDSCAPE, deviceScaleFactor: SHARP, isMobile: true, hasTouch: true, userAgent: IPHONE });
  const page = await context.newPage();
  const { heard, lines: log, well } = watch(page);
  // Somebody who has had the first flight. What a stranger meets is in test-journey.mjs.
  await page.addInitScript(() => { if (!localStorage.getItem("guns-only-flight")) localStorage.setItem("guns-only-flight", "begun yes\nlandings 5\nview chase"); });
  await page.addInitScript(countMemory);
  await page.addInitScript(listenIn);
  const glass = await context.newCDPSession(page);
  const turn = async way => {
    await page.setViewportSize(way);
    await glass.send("Emulation.setSafeAreaInsetsOverride", { insets: EDGES.get(way) });
  };
  const { touch, tap } = touching(glass);
  const fingers = (type, ...at) => touch(type, at);
  const lift = () => fingers("touchEnd");
  const state = async () => {
    const [heading, bank, climb, knots, where, leg, grade, wheels, flare] = await page.evaluate(() => [...window.game.state()]);
    return { heading, bank, climb, knots, where, leg, grade, wheels, flare };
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
  /** Tenths of a second flown unseen between two pictures. Drawn in software, a circuit would take an hour. */
  const hurry = tenths => page.evaluate(n => window.game.hurry(n), tenths);
  const nextPictures = async n => { for (let i = 0; i < n; i++) await page.evaluate(() => new Promise(requestAnimationFrame)); };
  const picture = name => page.screenshot({ path: join(out, `${name}.png`), timeout: 180_000 });

  // The land waits until the thumb has been tried: drawn in software, it leaves less than a picture a second.
  let bringLand;
  const wanted = new Promise(go => { bringLand = go; });
  await page.route("**/data/world-*", async route => { await wanted; await route.continue(); });

  /** Off the runway, round the overhead break and down, and once more round again: all with a thumb. */
  const flyTheCircuit = async () => {
    const round = name => page.getByRole("button", { name });
    const press = async name => { const b = await round(name).boundingBox(); await tap(b.x + b.width / 2, b.y + b.height / 2); };
    /** From the menu, by way of the page of everything there is to fly. */
    const begin = async (flight, way) => { await choose(ELSE, way); await tap(...line(flight, FLIGHTS, way)); };
    const slideUp = async () => { await fingers("touchStart", [200, 300]); await fingers("touchMove", [200, 220]); };

    await choose(ELSE, LANDSCAPE);
    await page.waitForTimeout(1500);
    await picture("circuit-1-places");
    await tap(...line(TAKE_OFF, FLIGHTS, LANDSCAPE));
    await until("it stands on the runway", s => s.where === AIR && s.leg === LINE_UP);
    await round("Take off").waitFor();
    await page.waitForTimeout(1500);
    await picture("circuit-2-line-up");
    await press("Take off");
    await hurry(5);
    await until("fast enough to lift", s => s.leg === ROTATE);
    await slideUp();
    await until("off the ground", s => s.leg === AWAY);
    await lift();
    await until("the wheels come up by themselves", s => s.wheels === 0);
    await hurry(0);

    await tap(400, 200);
    await until("the menu from the air", s => s.where === MENU);
    await begin(OVERHEAD, LANDSCAPE);
    await until("on initial", s => s.where === AIR && s.leg === INITIAL);
    await page.waitForTimeout(1500);
    await picture("circuit-3-initial");
    await hurry(20);
    await until("into the break", s => s.leg === BREAK, 400);
    await picture("circuit-4-break");
    await until("on final, wheels down", s => s.leg === FINAL && s.wheels === 1, 600);
    await hurry(5);
    await until("a mile out", s => s.flare === 1 || s.leg !== FINAL, 400);
    await hurry(0);
    await picture("circuit-5-flare");
    await slideUp();
    await hurry(2);
    await until("down", s => s.leg === ROLL_OUT, 400);
    await lift();
    await hurry(5);
    const { grade } = await until("a grade", s => s.grade >= 0, 400);
    console.log(`phone: landed, ${grade} out of 100`);
    assert(grade >= 75, `${grade}`);
    await hurry(0);
    await page.waitForTimeout(1500);
    await picture("circuit-6-grade");
    await turn(PORTRAIT);
    await page.waitForTimeout(2500);
    await picture("circuit-7-grade-upright");
    // Its first button.
    await tap(140, 282);
    await until("another landing", s => s.where === AIR && s.leg === INITIAL && s.grade < 0);

    await tap(200, 300);
    await until("the menu upright", s => s.where === MENU);
    await begin(STRAIGHT_IN, PORTRAIT);
    await until("straight in", s => s.leg === FINAL);
    await round("Go around").waitFor();
    assert(await page.locator("#slower").isHidden(), "there is nothing to go slower for");
    await page.waitForTimeout(1500);
    await picture("circuit-8-final-upright");
    await press("Go around");
    await until("climbing away", s => s.leg === AWAY);
    await hurry(20);
    await until("and home for another", s => s.leg === HOME && s.wheels === 0, 400);
    await hurry(0);
  };

  await turn(LANDSCAPE);
  await page.goto(`${address}/`);
  await heard("page: flying", 400);
  await page.waitForTimeout(1500);
  await picture("phone-1-first");

  // The first touch of all brings the sound. Before it there is none.
  assert(!log.some(l => l.includes("page: sound at")), "nothing plays before anybody has touched anything");
  await tap(400, 200);
  await until("a tap is the menu", s => s.where === MENU);
  await heard("page: sound at", 60);
  await tap(20, 370);
  await until("and a tap beside it is not", s => s.where === AIR);
  await heard("sound-flight is open", 60);
  await page.waitForTimeout(1500);
  const [running, level] = await loudness(page);
  assert(running === "running" && level > 0.002, `the flight is heard: ${running} ${level}`);

  // The thumb is the stick. A few pixels roll it slowly and more roll it faster, and lifting lets go.
  await until("level to begin with", s => s.where === AIR && Math.abs(s.bank) < 1);
  await fingers("touchStart", [200, 250]);
  await fingers("touchMove", [212, 250]);
  await until("twelve pixels roll the jet", s => s.bank > 3);
  await fingers("touchMove", [250, 250]);
  await until("fifty roll it further", s => s.bank > 35);
  await lift();
  await nextPictures(8);
  await picture("phone-2-lean");
  const banked = await state();
  await nextPictures(15);
  const stays = await state();
  assert(banked.bank > 30 && Math.abs(stays.bank - banked.bank) < 6, `lifted, it keeps its bank: ${banked.bank} ${stays.bank}`);
  await fingers("touchStart", [300, 250]);
  await fingers("touchMove", [255, 250]);
  await until("and back the other way", s => s.bank < 4);
  await lift();

  await fingers("touchStart", [600, 250]);
  await fingers("touchMove", [600, 290]);
  await until("down the glass is back, and it climbs", s => s.climb > 5);
  await fingers("touchMove", [600, 205]);
  await until("up the glass is forward", s => s.climb < 0);
  // A second thumb looks round, and neither of them opens the menu.
  await fingers("touchStart", [600, 205], [300, 200]);
  await fingers("touchMove", [600, 250], [360, 200]);
  await page.waitForTimeout(700);
  await picture("phone-3-look");
  await lift();
  await until("flying still", s => s.where === AIR);

  // The lever, in steps, and it stays.
  const faster = page.getByRole("button", { name: "More power" });
  await faster.waitFor({ timeout: 60_000 });
  for (const name of ["More power", "Less power"]) {
    const box = await page.getByRole("button", { name }).boundingBox();
    assert(box.width >= 44 && box.height >= 44, `${name} is ${box.width} by ${box.height}`);
    assert(box.x + box.width <= LANDSCAPE.width - 47, `${name} is under the notch`);
  }
  const lever = () => page.evaluate(() => window.game.lever());
  const was = await lever();
  const { x, y } = await faster.boundingBox();
  await tap(x + 24, y + 24);
  await nextPictures(3);
  await tap(x + 24, y + 24);
  await nextPictures(3);
  const put = await lever();
  await nextPictures(10);
  assert(put > was + 0.08 && await lever() === put, `two taps move the lever, and it stays: ${was} ${put} ${await lever()}`);

  await tap(400, 200);
  await until("a tap is the menu", s => s.where === MENU);
  assert(await faster.isHidden(), "the buttons go away with the flight");
  await picture("phone-4-menu");
  const line = (i, count, way) => lines(i, count, way, EDGES.get(way));
  const CHOICES = 11, RESUME = 0, ELSE = 2, VIEW = 4, SOUND = 5, HELP = 7;
  const FLIGHTS = GO.length, [TAKE_OFF, OVERHEAD, STRAIGHT_IN, HELICOPTER] = ["take off", "land", "straight in", "helicopter"].map(go => GO.indexOf(go));
  const HELPS = 9, CONTROLS = 1, EASY = 3;
  const choose = (i, way) => tap(...line(i, CHOICES, way));
  // Quieter with the - at the end of its line, off and on with the rest of it.
  const kept = () => page.evaluate(() => localStorage.getItem("guns-only-flight"));
  const says = async (what, words) => {
    for (let i = 0; i < 100; i++) {
      if ((await kept())?.includes(words)) return;
      await page.waitForTimeout(100);
    }
    assert.fail(`${what}: ${await kept()}`);
  };
  const [soundX, soundY] = line(SOUND, CHOICES, LANDSCAPE);
  await tap(soundX + 160 - 78, soundY);
  await says("quieter", "volume 9");
  await tap(soundX + 160 - 26, soundY);
  await says("louder", "volume 10");
  await tap(soundX - 80, soundY);
  await says("off", "sound off");
  await tap(soundX - 80, soundY);
  await says("on", "sound on");
  await choose(HELP, LANDSCAPE);
  await page.waitForTimeout(500);
  await tap(...line(CONTROLS, HELPS, LANDSCAPE));
  await page.waitForTimeout(1000);
  await picture("phone-5-controls");
  await tap(400, 200);
  await page.waitForTimeout(500);
  assert.equal((await state()).where, MENU, "a tap puts the card away and not the menu");
  await choose(RESUME, LANDSCAPE);
  await until("resume", s => s.where === AIR);

  // Going back pauses. It does not leave.
  await page.goBack();
  await until("back is the menu", s => s.where === MENU);
  await choose(RESUME, LANDSCAPE);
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
  await choose(RESUME, PORTRAIT);
  await until("resume upright", s => s.where === AIR);
  await nextPictures(10);
  const upright = (await state()).bank;
  await fingers("touchStart", [200, 600]);
  await fingers("touchMove", [160, 600]);
  await until("a slide left rolls left", s => (s.bank - upright + 540) % 360 - 180 < -15);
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
  await choose(VIEW, LANDSCAPE);
  await choose(RESUME, LANDSCAPE);
  await until("resume in the cockpit", s => s.where === AIR);
  await page.waitForTimeout(3000);
  await picture("phone-10-cockpit");
  await tap(400, 200);
  await choose(VIEW, LANDSCAPE);
  // For the circuit, somebody who would rather say where to go.
  await choose(HELP, LANDSCAPE);
  await nextPictures(2);
  await tap(...line(EASY, HELPS, LANDSCAPE));
  await says("easy flying", "flying easy");
  await tap(...line(0, HELPS, LANDSCAPE));
  await nextPictures(2);
  await flyTheCircuit();

  // The helicopter, whose files come only now, and not before the wait has been seen. Its buttons go up and down.
  let bringHelicopter, asked = 0;
  const seen = new Promise(go => { bringHelicopter = go; });
  await page.route(/\/data\/(heron|ship)_/, async route => { asked++; await seen; await route.continue(); });
  await turn(LANDSCAPE);
  await page.evaluate(() => window.game.hurry(0));
  await page.waitForTimeout(1500);
  if ((await state()).where !== MENU) await tap(400, 200);
  await until("the menu once more", s => s.where === MENU);
  await choose(ELSE, LANDSCAPE);
  await page.waitForTimeout(500);
  await tap(...line(HELICOPTER, FLIGHTS, LANDSCAPE));
  await page.waitForTimeout(500);
  await picture("phone-11-helicopter-menu");
  await tap(...line(0, 10, LANDSCAPE));
  await page.waitForTimeout(500);
  await picture("phone-12-helicopter-wait");
  assert.equal((await state()).where, AIR, "the jet flies on until the files come");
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
  // It takes its time to stop, and there may be five seconds between two pictures.
  await hurry(3);
  await until("letting go stops it", s => s.knots < 8, 400);
  await hurry(0);
  await picture("phone-14-helicopter-stopped");
  well();

  // The trainer, whose files come only when flight school is opened and something on its page is chosen.
  let trainers = 0;
  await page.route(/\/data\/swift_/, async route => { trainers++; await route.continue(); });
  await tap(400, 200);
  await until("the menu in the helicopter", s => s.where === MENU);
  await choose(ELSE, LANDSCAPE);
  await page.waitForTimeout(500);
  await tap(...line(9, 10, LANDSCAPE));
  await page.waitForTimeout(500);
  await tap(...line(GO.indexOf("school"), FLIGHTS, LANDSCAPE));
  await page.waitForTimeout(500);
  assert.equal(trainers, 0, "nobody has chosen it yet");
  await picture("phone-15-school-menu");
  await tap(...line(SCHOOL.indexOf("straight in"), SCHOOL.length, LANDSCAPE));
  await heard("the trainer is here", 300);
  await until("on final in the trainer", s => s.where === AIR && s.leg === FINAL && s.knots > 140, 300);
  await picture("phone-16-trainer");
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
