// Follow Game.wish with real input. This checks wiring, not comprehension.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { SLOW, menusByFinger, menusByKeys } from "./test-menus.mjs";
import { IPHONE, touching, steering } from "./test-phone.mjs";

const AIR = 1, MENU = 2, PICTURE = 3, FRONT = 5;
const FLYING = 0, PRINT = 2, RESULTS = 3;
const INITIAL = 6, LINE_UP = 1;
// Menu and flight list.
// Extra phone choice for tilt.
const SAVED = "guns-only-flight";

/** The visits: a computer, and a phone held both ways. */
const VISITS = {
  // Wide keyboard view at phone detail for software rendering.
  desk: { size: { width: 480, height: 270 }, photograph: [480, 270], light: true },
  upright: { size: { width: 390, height: 844 }, insets: { left: 0, right: 0, top: 47, bottom: 34 }, photograph: [390, 260] },
  lying: { size: { width: 844, height: 390 }, insets: { left: 47, right: 47, top: 0, bottom: 21 }, photograph: [844, 390] },
};

export async function visitForTheFirstTime(browser, address, out, watch, kind) {
  const { size, insets, photograph, light } = VISITS[kind], phone = !!insets;
  const context = await browser.newContext({ viewport: size, acceptDownloads: true, ...light && { userAgent: IPHONE }, ...phone && { isMobile: true, hasTouch: true, userAgent: IPHONE } });
  // On some systems the browser asks a phone where its photograph should go, and with no window nobody ever answers.
  await context.addInitScript(() => { navigator.canShare = undefined; });
  const page = await context.newPage();
  const { heard, lines: said, well } = watch(page);
  const hands = phone ? await fingers(context, page, size, insets) : keys(page);
  const picture = name => page.screenshot({ path: join(out, `journey-${kind}-${name}.png`), timeout: 900_000 });
  const hurry = tenths => page.evaluate(n => window.game.hurry(n), tenths);
  const nextPicture = () => page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
  const look = () => page.evaluate(() => {
    const [right, up, power, round, wheels, part, stage, pass, album] = window.game.wish();
    const [, , , , where, leg] = window.game.state();
    return { right, up, power, round, wheels, part, stage, pass, album, where, leg, said: window.game.said() };
  });
  /** Do as the game says until something is so. `each` new line said is given to `hear`. */
  const follow = async (what, is, seconds, hear = async () => {}) => {
    let last = "", s;
    for (const end = Date.now() + SLOW * seconds * 1000; Date.now() < end;) {
      s = await look();
      if (is(s)) {
        await hands.rest();
        return s;
      }
      well();
      if (s.said && s.said !== last) await hear(last = s.said);
      await hands.does(s.where === AIR ? s : { right: 0, up: 0, power: 0, round: 0 });
      await nextPicture();
    }
    assert.fail(`${what}: ${JSON.stringify(s)}`);
  };
  const until = async (what, is, seconds = 300) => {
    let s;
    for (const end = Date.now() + SLOW * seconds * 1000; Date.now() < end; await nextPicture()) {
      s = await look();
      if (is(s)) return s;
      well();
    }
    assert.fail(`${what}: ${JSON.stringify(s)}`);
  };

  await page.goto(`${address}/`);
  await heard("page: flying", 400);
  const first = await until("the dogfight opens in the air", s => s.part !== 1 && s.where === AIR);
  assert.equal(first.album, 0);
  assert.deepEqual(await hands.menus.read(), []);
  await picture("0-opening");
  await hands.menu();
  await until("the pause menu", s => s.where === MENU);
  await picture("1-menu");
  await hands.menus.line("end");
  await until("the main menu", s => s.where === FRONT);
  assert.equal((await hands.menus.read())[0].name, "dogfight");
  await picture("2-main-menu");
  await hands.menus.line("dogfight");
  await until("back in the jet", s => s.where === AIR);

  // Find the photographer in the menu.
  await hands.menu();
  await until("the menu", s => s.where === MENU);
  // The valley is another country: the page begins again there, under the last press.
  said.length = 0;
  await hands.menus.fly("canyon-photographs").catch(gone);
  await heard("page: flying", 400);
  // The mission waits for the land, which comes a few megabytes with each picture.
  await heard("the land has arrived", 900);
  await until("on to the photographs", s => s.part === 2 && s.where === AIR);
  await nextPicture();
  await picture("3-mission");
  await hurry(1);
  await follow("the first pass", s => s.stage > FLYING, 2400);
  await picture("4-film");
  await hurry(3);
  await until("a photograph", s => s.stage === PRINT && s.where === PICTURE);
  await hurry(0);
  // For half a second of its time the game takes no press here. A picture is a tenth of one at the most, and far less where the
  // graphics card is quick.
  await page.waitForTimeout(600);
  for (let i = 0; i < 8; i++) await nextPicture();
  const [download] = await Promise.all([page.waitForEvent("download", { timeout: 900_000 }), hands.button(2)]);
  const name = download.suggestedFilename(), kept = join(out, `journey-${kind}-photograph.png`);
  assert.match(name, /^guns-only-[\d-]+T[\d-]+\.png$/);
  await download.saveAs(kept);
  await picture("5-photograph");
  await isAPhotograph(page, await readFile(kept), photograph, kind);
  well();

  const go = async (which, name) => {
    await (which === "canyon-about" ? hands.leave() : hands.menu());
    await until("the menu", s => s.where === MENU);
    await hands.menus.line("else");
    if (which === "canyon-about") await picture("6-everything");
    await hands.menus.pick(which);
    return until(name, s => s.where === AIR && s.part === 0);
  };
  const about = await go("canyon-about", "flying about");
  assert.equal(about.leg, 0);
  await nextPicture();
  await picture("7-about");
  const landing = await go("canyon-overhead", "learning to land");
  assert.equal(landing.leg, INITIAL);
  await nextPicture();
  await picture("8-landing");
  well();

  // Returning player skips training and keeps the photo.
  const remembered = await page.evaluate(key => localStorage.getItem(key), SAVED);
  assert.match(remembered, /^begun yes/m);
  assert.match(remembered, /^pilot no$/m, "the first mission was flown to its end, and not passed over");
  await page.close();
  const again = await context.newPage();
  const next = watch(again);
  await again.goto(`${address}/`);
  await next.heard("page: flying", 400);
  const [part, , , album] = await again.evaluate(() => [...window.game.wish()].slice(5));
  assert(part !== 1 && album === 1, `the second visit: ${part} ${album}`);
  next.well();
  await context.close();
}

/** Somebody who flies already is one press away from flying. */
export async function visitByAPilot(browser, address, out, watch) {
  const page = await browser.newPage({ viewport: { width: 640, height: 360 } });
  const { heard, well } = watch(page);
  await page.goto(`${address}/?flight&audioQa=silent`);
  await heard("page: flying", 400);
  await page.screenshot({ path: join(out, "journey-pilot-1.png"), timeout: 180_000 });
  await page.keyboard.press("KeyP");
  await page.waitForFunction(() => window.game.wish()[5] !== 1, null, { timeout: 60_000 });
  well();
  await page.close();
}

/** Somebody who has never been here sees a fight, not a list. */
export async function openInAFight(browser, address, watch) {
  const page = await browser.newPage({ viewport: { width: 480, height: 270 } });
  const { heard, lines, well } = watch(page);
  await page.goto(`${address}/`);
  await heard("page: flying", 400);
  // The worker can finish well before the renderer installs its terrain.
  const arrived = lines.findIndex(line => line.includes("the land has arrived"));
  const draft = lines.findIndex(line => line.includes("page: a draft of the land is ready"));
  const shown = lines.findIndex(line => line.includes("first picture shown"));
  assert(arrived >= 0 && arrived <= draft && draft < shown, "the first desktop picture must show the draft terrain");
  assert.equal(await page.evaluate(() => window.game.state()[4]), AIR);
  // One after another they stop every picture for 25 s on somebody's first visit.
  const [, together, alone, left] = lines.join("\n").match(/(\d+) shaders were compiled together and (\d+) alone, (\d+) left out/).map(Number);
  assert(together > 50 && alone < 8 && left === 0, `${together} shaders together, ${alone} alone, ${left} left out of the first picture`);
  well();
  await page.close();
}

/** A slow terrain server must not leave the pilot looking through an empty cockpit. */
export async function waitForTerrain(browser, address, watch) {
  const page = await browser.newPage({ viewport: { width: 640, height: 360 } });
  const { heard, well } = watch(page);
  const { promise, resolve } = Promise.withResolvers();
  let draft = 0, light = 0;
  try {
    await page.addInitScript(key => localStorage.setItem(key, "begun yes\npilot yes\nview cockpit"), SAVED);
    page.on("request", request => {
      if (/\/jet-light-[0-9a-f]{12}\.bin$/.test(request.url())) light++;
    });
    await page.route(/\/data\/draft-/, async route => {
      draft++;
      await promise;
      await route.continue();
    });
    await page.goto(`${address}/?map=canyon&audioQa=silent`);
    await heard("page: flying", 400);
    await heard("the cockpit is ready", 120);
    assert(draft > 0, "the terrain download should already be in flight");
    resolve();
    await heard("everything is here", 600);
    assert.equal(light, 1, "download the opening jet only once");
    well();
  } finally {
    resolve();
    await page.close();
  }
}

/** A page that goes to another country goes away under the press that sent it there. */
const gone = error => assert.match(String(error), /navigation|destroyed|closed/);

/** Everybody opens over Alaska. From the valley to Alaska by the menu the page begins again, on the runway that was
 *  chosen, and the next visit opens over Alaska too. */
export async function goToAlaska(browser, address, out, watch, kind) {
  const { size, insets } = VISITS[kind], phone = !!insets;
  const context = await browser.newContext({ viewport: size, ...phone && { isMobile: true, hasTouch: true, userAgent: IPHONE } });
  const page = await context.newPage();
  const { heard, lines: said, well } = watch(page);
  const fetched = [];
  page.on("request", r => fetched.push(r.url()));
  const over = map => fetched.some(url => url.includes(`/floor-${map}-`));
  const afresh = async go => {
    said.length = fetched.length = 0;
    await go();
    await heard("page: flying", 400);
  };
  await page.addInitScript(name => localStorage.getItem(name) ?? localStorage.setItem(name, "begun yes"), SAVED);
  await afresh(() => page.goto(`${address}/`));
  assert(over(2) && !over(1), "it opens over Alaska");
  await afresh(() => page.goto(`${address}/?map=canyon`));
  assert(over(1) && !over(2), "over the valley when the address says so");
  const hands = phone ? await fingers(context, page, size, insets) : keys(page);
  await hands.menu();
  // For half a second of its time the game takes no press, which may have been meant for the jet.
  for (let i = 0; i < 6; i++) await page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
  await hands.menus.line("else");
  await hands.menus.show("fly");
  await page.screenshot({ path: join(out, `alaska-${kind}-1-menu.png`), timeout: 900_000 });
  // Take off, runway 24.
  await afresh(() => hands.menus.pick("alaska-off-24").catch(gone));
  assert(over(2) && !over(1), "it goes to Alaska");
  assert.match(await page.evaluate(name => localStorage.getItem(name), SAVED), /^over alaska-off-24$/m);
  const leg = () => page.evaluate(() => window.game.state()[5]);
  // Half a second passes between two pictures: without a graphics card a picture takes many seconds.
  await page.evaluate(() => window.game.hurry(5));
  for (const end = Date.now() + SLOW * 900_000; await leg() !== LINE_UP; await page.waitForTimeout(500)) {
    well();
    assert(Date.now() < end, "it waits for the runway");
  }
  await page.evaluate(() => window.game.hurry(0));
  await page.waitForTimeout(8000);
  await page.screenshot({ path: join(out, `alaska-${kind}-2-runway.png`), timeout: 900_000 });
  await afresh(() => page.reload());
  assert(over(2) && !over(1), "the next visit");
  well();
  await context.close();
}

/** A page over Alaska with everything there, and the menu of what there is to fly open on it. */
const overAlaska = (browser, address, out, watch, name) => overMap("alaska", browser, address, out, watch, name);

async function overMap(map, browser, address, out, watch, name) {
  const context = await browser.newContext({ viewport: { width: 480, height: 270 }, acceptDownloads: true, userAgent: IPHONE });
  const page = await context.newPage();
  const { heard, well } = watch(page);
  await page.addInitScript(key => localStorage.getItem(key) ?? localStorage.setItem(key, "begun yes\nview chase"), SAVED);
  await page.goto(`${address}/?map=${map}`);
  await heard("page: flying", 400);
  await heard("the land has arrived", 900);
  await heard("everything is here", 900);
  const hands = keys(page);
  const picture = which => page.screenshot({ path: join(out, `${name}-${which}.png`), timeout: 900_000 });
  const nextPicture = () => page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
  const look = () => page.evaluate(() => {
    const [right, up, power, round, , part, stage, , album] = window.game.wish();
    const state = window.game.state();
    return { right, up, power, round: Math.abs(round) > 0.5, part, stage, album, where: state[4], heading: state[0] };
  });
  await page.keyboard.press("ArrowRight");
  await nextPicture();
  await hands.menu();
  await hands.menus.line("else");
  await picture("0-menu");
  return { context, page, well, heard, hands, picture, nextPicture, look };
}

/** The main menu, the day under FLY AND MORE, and its flight in settings, behind IN THIS GAME. Then its mail, looked for a word in, and FLY there.
 * Then another visit, which opens in a fight. The day goes on from there where he left it. */
export async function readTheMail(browser, address, out, watch, kind) {
  const { size, insets } = VISITS[kind], phone = !!insets;
  const context = await browser.newContext({ viewport: size, ...phone && { isMobile: true, hasTouch: true, userAgent: IPHONE } });
  const page = await context.newPage();
  const { heard, lines: said, well } = watch(page);
  await page.addInitScript(name => localStorage.getItem(name) ?? localStorage.setItem(name, "begun yes"), SAVED);
  await page.goto(`${address}/`);
  await heard("page: flying", 400);
  const hands = phone ? await fingers(context, page, size, insets) : keys(page);
  const names = async () => (await hands.menus.read()).map(l => l.name);
  const nextPicture = () => page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
  const where = () => page.evaluate(() => window.game.state()[4]);
  // For half a second of its time the game takes no press on what has just come up, and a picture is a tenth of one at the most.
  const settle = async () => { await page.waitForTimeout(600); for (let i = 0; i < 8; i++) await nextPicture(); };
  const picture = name => page.screenshot({ path: join(out, `mail-${kind}-${name}.png`), timeout: 900_000 });
  await nextPicture();
  assert.equal(await where(), AIR);
  await hands.menu();
  await settle();
  await hands.menus.line("end");
  await settle();
  assert.equal((await names())[0], "dogfight");
  await picture("0-front");
  await hands.menus.fly("alaska-day");
  await settle();
  assert.match(await page.evaluate(() => window.game.goal()), /./, "the day begins on the ground");
  await (hands.corner ?? hands.menu)();
  await settle();
  await hands.menus.line("flight");
  // At the wheel until the country is there, which a phone has no draft of. The goal of a drive is a row of numbers.
  for (const end = Date.now() + SLOW * 300_000; (await page.evaluate(() => window.game.goal())).includes("|"); await nextPicture()) {
    assert(Date.now() < end, "the flight begins once there is land for it");
  }
  await settle();
  assert.equal(await where(), AIR, "one press, and nothing is asked again on the way");
  assert.match(await page.evaluate(name => localStorage.getItem(name), SAVED), /^over alaska-low$/m);

  await hands.menu();
  await settle();
  await hands.menus.line("mail");
  assert.deepEqual((await names()).slice(0, 6), ["fly", "search", "leave", "fridge", "van", "fly"]);
  if (phone) {
    for (const line of ["van", "van log"]) await hands.menus.line(line);
    await picture("1-attachment");
    for (const line of ["back", "back", "search", "h", "o", "o", "d"]) await hands.menus.line(line);
  } else {
    // Typing must suppress flight controls.
    for (const key of ["ArrowRight", "Enter", "h", "o", "x", "Backspace", "o", "d"]) await hands.menus.press(key);
    assert.equal(await page.evaluate(() => window.game.writes()), true);
  }
  assert.deepEqual((await names()).slice(3, 5), ["van", "a"], "the word is in what is attached");
  await picture("2-search");
  well();
  if (phone) {
    for (const line of ["leave", "fly"]) await hands.menus.line(line);
  } else {
    for (const key of ["Escape", "Escape", "Escape", "ArrowLeft", "Enter"]) await hands.menus.press(key);
  }
  for (let i = 0; i < 3; i++) await nextPicture();
  assert.equal(await where(), AIR);
  assert.match(await page.evaluate(name => localStorage.getItem(name), SAVED), /^sample 1 away step 3$/m);

  said.length = 0;
  await page.reload();
  await heard("page: flying", 400);
  await nextPicture();
  assert.deepEqual([await where(), ...await names()], [AIR], "it opens in a fight");
  // In a fight the day waits under FLY AND MORE, in the main menu. It goes on with the flight he was in.
  await hands.menu();
  await settle();
  await hands.menus.fly("alaska-day");
  await settle();
  assert.equal(await where(), AIR);
  await hands.menu();
  await settle();
  await hands.menus.reach("endday"); // the day goes on where he was
  await picture("3-again");
  well();
  await context.close();
}

/** The low route, chosen from the menu over Alaska and flown to its photograph with keys. */
export async function flyTheLowRoute(browser, address, out, watch) {
  const visit = await overAlaska(browser, address, out, watch, "low");
  const { context, page, well, hands, picture, nextPicture, look } = visit;
  await hands.menus.pick("alaska-low");
  await nextPicture();
  assert.equal(await page.evaluate(() => window.game.goal()), "THE RIVER");
  await picture("1-glacier");
  // Script the middle to save an hour of software rendering.
  await page.evaluate(() => window.game.hurry(1));
  const taken = new Set();
  let s;
  for (let i = 0; i < 150; i++) {
    s = await look();
    well();
    if (s.stage > FLYING) break;
    assert.equal(s.part, 2, JSON.stringify(s));
    if (i < 12) {
      await hands.does({ ...s, power: 0 });
      await nextPicture();
    } else {
      await hands.rest();
      await page.evaluate(() => window.game.hurry(0));
      await flyUnseen(visit, 3);
    }
    const place = await page.evaluate(() => window.game.goal());
    if (!taken.has(place)) {
      taken.add(place);
      console.log(`low: ${place}`);
      await picture(`2-${place.toLowerCase().replaceAll(" ", "-")}`);
    }
  }
  assert(s.stage > FLYING, `it does not end: ${JSON.stringify(s)}`);
  await hands.rest();
  assert(["THE NARROWS", "ROUND BEHIND THE HILL", "THE HILL", "THE FLATS"].every(p => taken.has(p)), [...taken].join());
  await page.evaluate(() => window.game.hurry(3));
  while ((s = await look()).stage !== PRINT) { well(); await nextPicture(); }
  await page.evaluate(() => window.game.hurry(0));
  await page.waitForTimeout(600);
  for (let i = 0; i < 8; i++) await nextPicture();
  const [download] = await Promise.all([page.waitForEvent("download", { timeout: 900_000 }), hands.button(2)]);
  const kept = join(out, "low-photograph.png");
  await download.saveAs(kept);
  await picture("3-photograph");
  await isAPhotograph(page, await readFile(kept), [480, 270], "low");
  well();
  await context.close();
}

/** The flypast, chosen from the same menu, flown over the right tent with keys, and seen from the crowd. */
export async function flyTheFlypast(browser, address, out, watch) {
  const visit = await overAlaska(browser, address, out, watch, "flypast");
  const { context, page, well, hands, picture, nextPicture } = visit;
  await hands.menus.pick("alaska-flypast");
  await nextPicture();
  const over = () => page.evaluate(() => window.game.goal());
  assert.equal(await over(), "the fair");
  await picture("1-river");
  await flyUntil(visit, "flypast", 1, pictures(12));
  // Last note arrives two minutes later.
  await flyUnseen(visit, 98);
  assert.equal(await over(), "the fair", "it is not over it yet");
  await picture("2-near");
  await flyUntil(visit, "flypast", 1, async () => await over() !== "the fair");
  assert.equal(await over(), "right-tent");
  await picture("3-crowd");
  await flyUnseen(visit, 3);
  await picture("4-flag");
  await flyUntil(visit, "flypast", 3, never);
  await picture("5-results");
  well();
  await context.close();
}

// Fly each mission’s ends on keys and script the middle offscreen.

/** Fly with keys as the game says, `hurried` tenths of a second at a time, until `done` or the results. */
async function flyUntil({ page, well, hands, nextPicture, look }, name, hurried, done, each = async () => {}) {
  await page.evaluate(n => window.game.hurry(n), hurried);
  let last = "", pictures = 0, s;
  const began = Date.now();
  for (s = await look(); s.stage === FLYING && !await done(s, pictures); s = await look()) {
    well();
    assert(Date.now() < began + SLOW * 900_000, `${name} does not end: ${JSON.stringify(s)}`);
    await each(s);
    await hands.does(s);
    const said = await page.evaluate(() => window.game.said());
    if (said && said !== last) console.log(`${name}: "${last = said}"`);
    await nextPicture();
    pictures++;
  }
  await hands.rest();
  await page.evaluate(() => window.game.hurry(0));
  console.log(`${name}: ${pictures} pictures in ${((Date.now() - began) / 1000).toFixed(0)} s`);
  return s;
}
const never = async () => false;
const pictures = many => async (_, n) => n >= many;

/** And let the scripted pilot fly, `seconds` at most, until `done`. */
async function flyUnseen({ page, well, nextPicture }, seconds, done = never) {
  for (let t = 0; t < seconds && !await done(); t += 5) {
    await page.evaluate(n => window.game.fly_on(n), Math.min(5, seconds - t));
    well();
  }
  await nextPicture();
}

/** Flight school: the trainer is fetched when something of its own is chosen, and a loop is flown in it for an instructor. */
export async function flyTheLoop(browser, address, out, watch) {
  const visit = await overMap("canyon", browser, address, out, watch, "loop");
  const { context, page, well, heard, hands, picture, nextPicture } = visit;
  let fetched = 0;
  page.on("request", r => { if (/\/data\/swift_/.test(r.url())) fetched++; });
  await hands.menus.show("learn");
  await nextPicture();
  assert.equal(fetched, 0, "nobody has chosen the trainer yet");
  await picture("1-school");
  await hands.menus.pick("canyon-school-loop");
  await heard("the trainer is here", 600);
  assert(fetched > 0, "the trainer came from somewhere");
  await nextPicture();
  await picture("2-trainer");
  await flyUntil(visit, "loop", 1, pictures(12));
  const climb = () => page.evaluate(() => window.game.state()[2]);
  await flyUnseen(visit, 60, async () => await climb() > 40);
  assert(await climb() > 20, "it is on the way up");
  await picture("3-going-up");
  await flyUnseen(visit, 40, async () => await climb() < -40);
  await picture("4-going-down");
  await flyUntil(visit, "loop", 1, never);
  assert.match(await page.evaluate(() => window.game.goal()), /^After 9$/, "every line of the sheet has something on it");
  await page.waitForTimeout(1500);
  await picture("5-sheet");
  well();
  await context.close();
}

/** Up beside a leader who is turning, in the trainer. */
export async function flyTheRejoin(browser, address, out, watch) {
  const visit = await overMap("canyon", browser, address, out, watch, "rejoin");
  const { context, page, well, heard, hands, picture, nextPicture } = visit;
  await hands.menus.show("learn");
  await nextPicture();
  await hands.menus.pick("canyon-school-follow");
  await heard("the trainer is here", 600);
  await nextPicture();
  await picture("1-behind");
  const part = () => page.evaluate(() => window.game.goal());
  await flyUntil(visit, "rejoin", 1, pictures(30));
  assert.equal(await part(), "Coming");
  await picture("2-coming");
  await flyUnseen(visit, 200, async () => await part() === "Beside");
  assert.equal(await part(), "Beside");
  await picture("3-beside");
  await flyUntil(visit, "rejoin", 1, pictures(12));
  await flyUnseen(visit, 90);
  assert.equal((await visit.look()).stage, RESULTS);
  await page.waitForTimeout(1500);
  await picture("4-end");
  well();
  await context.close();
}

/** Laps of the runway in the trainer: down, off again, round, and at the end all of them beside the book. */
export async function flyTheLaps(browser, address, out, watch) {
  const visit = await overMap("canyon", browser, address, out, watch, "closed");
  const { context, page, well, heard, hands, picture, nextPicture } = visit;
  await hands.menus.show("learn");
  await nextPicture();
  await hands.menus.pick("canyon-school-closed");
  await heard("the trainer is here", 600);
  await nextPicture();
  await picture("1-final");
  const goal = () => page.evaluate(() => window.game.goal());
  assert.equal(await goal(), "Final 0");
  await flyUntil(visit, "closed", 1, pictures(12));
  await flyUnseen(visit, 120, async () => /^Break/.test(await goal()));
  await picture("2-round");
  await flyUnseen(visit, 120, async () => /^Base/.test(await goal()));
  await picture("3-last-turn");
  await flyUnseen(visit, 120, async () => / 1$/.test(await goal()));
  assert.match(await goal(), / 1$/, "once round");
  await picture("4-again");
  await flyUntil(visit, "closed", 1, pictures(8));
  await flyUnseen(visit, 600, async () => (await visit.look()).stage === RESULTS);
  assert.equal((await visit.look()).stage, RESULTS);
  assert.match(await goal(), / 3$/, "three laps");
  await page.waitForTimeout(1500);
  await picture("5-sheet");
  well();
  await context.close();
}

/** About on the ramp in the tug, and then with a jet behind it. Both begin at once: there is nothing to fetch. */
export async function driveAbout(browser, address, out, watch) {
  const { context, page, well, hands, picture, nextPicture } = await overAlaska(browser, address, out, watch, "drive");
  const gone = async () => Number.parseFloat(await page.evaluate(() => window.game.goal()));
  const go = async metres => {
    await page.evaluate(() => window.game.hurry(1));
    await page.keyboard.down("ArrowUp");
    for (const end = Date.now() + SLOW * 600_000; await gone() < metres; await nextPicture()) {
      well();
      assert(Date.now() < end, `it has gone ${await gone()} m`);
    }
    await page.keyboard.up("ArrowUp");
    await page.evaluate(() => window.game.hurry(0));
  };
  await hands.menus.pick("alaska-drive");
  await nextPicture();
  assert.equal(await gone(), 0);
  await picture("1-tug");
  await go(25);
  await picture("2-driving");
  // Hold view for the next truck station.
  await page.keyboard.press("KeyX");
  await nextPicture();
  await page.keyboard.down("KeyC");
  await page.evaluate(() => window.game.hurry(1));
  for (const end = Date.now() + SLOW * 120_000; !/^dial road$/m.test(await page.evaluate(name => localStorage.getItem(name), SAVED)); await nextPicture()) assert(Date.now() < end, "the dial turns");
  await page.keyboard.up("KeyC");
  let line = "";
  for (const end = Date.now() + SLOW * 240_000; !(line = await page.evaluate(() => window.game.said())); await nextPicture()) assert(Date.now() < end, "somebody speaks");
  await page.evaluate(() => window.game.hurry(0));
  console.log(`radio: "${line}"`);
  // From the fetched station file.
  const wrote = await page.evaluate(async () => {
    const code = document.querySelector("script[type=module][src]").src;
    const [{ fetchFile }, { FILES }] = await Promise.all(["files.js", "manifest.js"].map(f => import(new URL(f, code))));
    return new TextDecoder().decode(await fetchFile(new URL("../", code), FILES.mail));
  });
  assert(wrote.split("== radio road")[1].includes(line), line);
  await nextPicture();
  await picture("2-radio");
  // The page of the wheel is short: what else there is stands behind the main menu. For half a second no press counts on what has just come up.
  const settle = async () => { await page.waitForTimeout(600); for (let i = 0; i < 8; i++) await nextPicture(); };
  await hands.menu();
  await settle();
  await hands.menus.line("end");
  await settle();
  await hands.menus.line("else");
  await hands.menus.pick("alaska-tow");
  await nextPicture();
  await picture("3-jet");
  await go(6);
  await picture("4-towing");
  well();
  await context.close();
}

/** A training fight, to its end, and then again. */
export async function flyTheDuel(browser, address, out, watch) {
  const visit = await overAlaska(browser, address, out, watch, "duel");
  const { context, page, well, hands, picture, nextPicture } = visit;
  const goal = () => page.evaluate(() => window.game.goal());
  await hands.menus.pick("alaska-halo");
  await nextPicture();
  assert.equal(await goal(), "fight 0");
  await picture("1-fights-on");
  await flyUnseen(visit, 5);
  await picture("2-after-him");
  const over = async () => (await visit.look()).stage === RESULTS;
  await flyUnseen(visit, 125, over);
  assert(await over(), "a round is under two minutes");
  assert.match(await goal(), /^(Held|Longer)\(0\)$/, "whoever does as he is told has the first one");
  // Ignore residual jet input for half a second.
  await page.waitForTimeout(1500);
  for (let i = 0; i < 6; i++) await nextPicture();
  await picture("3-result");
  await page.keyboard.press("Enter");
  await nextPicture();
  await nextPicture();
  assert.equal(await goal(), "fight 1", "one press, and it is the next");
  await picture("4-rematch");
  well();
  await context.close();
}

/** An errand: by truck through a gate where a card is shown, out at the ramp, and on foot to the jet and into it. */
export async function goOnFoot(browser, address, out, watch) {
  const { context, page, well, hands, picture, nextPicture } = await overAlaska(browser, address, out, watch, "foot");
  const now = () => page.evaluate(() => {
    const [leg, offer, left, line, aside, speed, things] = window.game.goal().split("|");
    return { leg: Number(leg), offer, left: Number(left), line: Number(line), aside: Number(aside), speed: Number(speed), things: Number(things) };
  });
  const down = new Set();
  const hold = async keys => {
    for (const key of ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"]) {
      if (keys.includes(key) === down.has(key)) continue;
      await page.keyboard[down.has(key) ? "up" : "down"](key);
      down.has(key) ? down.delete(key) : down.add(key);
    }
  };
  await hands.menus.pick("alaska-errand");
  await nextPicture();
  // Day one obstacles from the mail.
  assert((await now()).things > 9, JSON.stringify(await now()));
  await picture("1-road");
  /** So many tenths of a second for each of two pictures, and then it waits for whoever looks: hurried on meanwhile, a quick machine
   *  would drive for a second between two looks with the wheel held over. */
  const go = tenths => page.evaluate(async n => {
    window.game.hurry(n);
    for (let i = 0; i < 2; i++) await new Promise(done => requestAnimationFrame(done));
    window.game.hurry(0);
  }, tenths);
  const done = [], began = Date.now();
  let pictures = 0, since = 0;
  let s;
  for (const end = Date.now() + SLOW * 900_000; (s = await now()).offer !== undefined; pictures++) {
    well();
    assert(Date.now() < end, `still at it: ${JSON.stringify(s)}`);
    const wanted = s.leg === 0 ? (s.line >= 0 ? "SHOW YOUR ID" : s.left < 14 ? "GET OUT" : null) : "CLIMB IN";
    if (s.offer && s.offer === wanted) {
      await hold([]);
      console.log(`foot: ${s.offer}, ${pictures} pictures, ${((Date.now() - began) / 1000).toFixed()} s`);
      await picture(`${done.push(s.offer) + 1}-${s.offer.toLowerCase().replaceAll(" ", "-")}`);
      await page.keyboard.press("Space");
      for (let i = 0; i < 3; i++) await nextPicture();
      await go(1);
      since = pictures;
      continue;
    }
    // Allow for motion between frames.
    const turn = s.offer !== "GET IN" && Math.abs(s.aside) > (s.leg === 0 ? 0.06 : 0.3) && (s.aside > 0 ? "ArrowRight" : "ArrowLeft");
    // Off the pedal in good time: a picture is a long way at this speed.
    const stop = s.line >= 0 ? s.line - 3 : s.leg === 0 ? s.left - 6 : Infinity;
    // And there he stands: creeping on he would go past it, and round it for as long as anybody watched.
    const fast = s.leg === 0 && s.line < 0 && s.left < 9 ? 0 : s.leg === 0 ? Math.min(11, 0.32 * Math.max(stop, 0) + 0.8, Math.abs(s.aside) > 0.25 ? 6 : 11) : Infinity;
    // On foot the arrows point where he goes, as he sees it.
    const off = s.leg > 0 && s.offer !== "GET IN" ? Math.abs(s.aside) : 0;
    const pedal = off > 2 ? "ArrowDown" : off > 1.2 ? null : s.speed < fast ? "ArrowUp" : s.speed > fast + 1 ? "ArrowDown" : null;
    await hold([pedal, turn].filter(Boolean));
    // The first of each way with real keys, and the end of it. What is between goes by unseen, a few seconds between pictures:
    // all of it would take most of an hour drawn in software.
    if (pictures - since > 6 && (s.leg === 0 ? stop > 25 : s.left > 20)) {
      await hold([]);
      await page.evaluate(() => window.game.fly_on(3));
    }
    await go(s.leg === 0 && turn ? 1 : 2);
  }
  await hold([]);
  await nextPicture();
  await picture("5-jet");
  assert.deepEqual(done, ["SHOW YOUR ID", "GET OUT", "CLIMB IN"]);
  well();
  await context.close();
}

/** The small drone: up and ahead with real keys, through the gap, into the roof with a key, back where it came in, round, and
 *  down on the toolbox. What is not said to be with keys is flown unseen. Nothing is fetched for it. */
export async function flyTheDrone(browser, address, out, watch) {
  const { context, page, well, hands, picture, nextPicture } = await overAlaska(browser, address, out, watch, "quad");
  const now = async () => {
    const [part, broke, high, clock, right, ahead, up] = (await page.evaluate(() => window.game.goal())).split("|").map(Number);
    return { part, broke, high, clock, right, ahead, up };
  };
  const down = new Set();
  const hold = async keys => {
    for (const key of ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "KeyW", "KeyS"]) {
      if (keys.includes(key) === down.has(key)) continue;
      await page.keyboard[down.has(key) ? "up" : "down"](key);
      down.has(key) ? down.delete(key) : down.add(key);
    }
  };
  /** These keys, as `keys` picks them for each picture, until something is so. */
  const until = async (what, is, keys) => {
    await page.evaluate(() => window.game.hurry(1));
    let s, pictures = 0;
    for (const end = Date.now() + SLOW * 900_000; !is(s = await now()); await nextPicture(), pictures++) {
      well();
      assert(Date.now() < end, `${what}: ${JSON.stringify(s)}`);
      await hold(keys(s, pictures).filter(Boolean));
    }
    await hold([]);
    await page.evaluate(() => window.game.hurry(0));
    console.log(`quad: ${what}, ${pictures} pictures`);
    return s;
  };
  /** The narrow places, unseen: with seconds between two pictures nobody could fly those by hand. */
  const unseen = async (what, is, seconds) => {
    let s;
    for (let i = 0; !is(s = await now()); i++) {
      assert(i < 60, `${what}: ${JSON.stringify(s)}`);
      await page.evaluate(n => window.game.fly_on(n), seconds);
      await nextPicture();
      well();
    }
    console.log(`quad: ${what}`);
    return s;
  };
  await hands.menus.pick("alaska-drone");
  await nextPicture();
  const first = await now();
  assert(first.high > 1 && first.high < 1.1 && first.clock === 0, JSON.stringify(first));
  await picture("1-toolbox");
  await until("up", s => s.high > 1.7, () => ["KeyW"]);
  await picture("2-up");
  const from = (await now()).ahead;
  await until("ahead", s => from - s.ahead > 0.4 || s.broke > 0, () => ["ArrowUp"]);
  assert.equal((await now()).broke, 0);
  const inside = await unseen("through the gap", s => s.part === 1, 1);
  assert.equal(inside.broke, 0);
  await picture("3-inside");
  const again = await until("broken", s => s.broke === 1, () => ["KeyW"]);
  assert(again.part === 1 && again.clock < inside.clock + 1.5, `it is not back where it came in: ${JSON.stringify(again)}`);
  await picture("4-another");
  await unseen("on the way back", s => s.part >= 3, 6);
  await picture("5-back");
  const over = await unseen("down", s => s.part === 4, 3);
  await nextPicture();
  await picture("6-down");
  assert(over.clock > 10, JSON.stringify(over));
  const kept = await page.evaluate(key => localStorage.getItem(key), SAVED);
  assert(kept.includes("quickest alaska-drone"), kept);
  well();
  await context.close();
}

/** A day of the sample that was begun on another visit and left at the office: on with it to the door with the mail behind it, to the
 *  jet, a little of the flight, off on the way home, and the end of it. The whole of both drives takes longer than everything else
 *  here together: tests/day.rs does those. */
export async function goThroughADay(browser, address, out, watch) {
  const page = await browser.newPage({ viewport: { width: 480, height: 270 } });
  const { heard, well } = watch(page);
  await page.addInitScript(name => localStorage.getItem(name) ?? localStorage.setItem(name, "begun yes\nview chase\nover alaska-knik\nsample 1 step 1"), SAVED);
  await page.goto(`${address}/`);
  // The draft of the land is there before the first picture, and only then is there a game to ask.
  await heard("page: flying", 400);
  await heard("the land has arrived", 400);
  const hands = keys(page);
  let n = 0;
  const picture = name => page.screenshot({ path: join(out, `day-${++n}-${name}.png`), timeout: 180_000 });
  const nextPicture = () => page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
  const kept = () => page.evaluate(name => localStorage.getItem(name), SAVED);
  const goal = async () => (await page.evaluate(() => window.game.goal())).split("|");
  const names = async () => (await hands.menus.read()).map(l => l.name);
  /** Along the way until this is offered, and then done. */
  const until = async what => {
    let there = false;
    // GitHub's machines may take ten seconds over one picture here.
    for (const end = Date.now() + SLOW * 600_000; ;) {
      well();
      assert(Date.now() < end, `${what}: ${await goal()}`);
      const now = (await goal())[1] ?? "";
      // It is still offered under the mail.
      if (there && (now !== what || (await names()).length)) return console.log(`day: ${what}`);
      if (now === what) {
        if (!there) await picture(what.toLowerCase().replaceAll(" ", "-"));
        there = true;
        // A press soon after a picture may come to nothing, and is made again; but not before there was time to see what came of it.
        await hands.menus.press("Space");
        for (let i = 0; i < 12 && ((await goal())[1] ?? "") === what && !(await names()).length; i++) await nextPicture();
        continue;
      } else {
        await page.evaluate(() => window.game.fly_on(12));
      }
      for (let i = 0; i < 3; i++) await nextPicture();
    }
  };
  /** Off along the road, and a little nearer. */
  const drives = async () => {
    const [, , far] = await goal();
    await page.evaluate(() => window.game.fly_on(10));
    await nextPicture();
    const [, , left] = await goal();
    assert(left < far - 40, `${far} m, and then ${left}`);
  };
  await hands.menu();
  await hands.menus.line("end");
  await picture("front");
  await hands.menus.fly("alaska-day");
  for (let i = 0; i < 3; i++) await nextPicture();
  assert.match(await kept(), /^over alaska-day\n(.*\n)*sample 1 step 1$/m);
  await until("GO IN");
  assert((await names()).includes("fridge"), "the mail is behind it");
  await hands.menus.press("Escape");
  await until("CLIMB IN");
  for (let i = 0; i < 6; i++) await nextPicture();
  await picture("flight");
  for (let i = 0; i < 3; i++) await nextPicture();
  assert.match(await kept(), /^over alaska-low$/m);
  await hands.menu();
  await hands.menus.reach("endday");
  await hands.menus.line("day");
  for (let i = 0; i < 3; i++) await nextPicture();
  assert.match(await kept(), /^sample 1 step 4$/m);
  await drives();
  await picture("home-again");
  for (let i = 0; i < 3; i++) await nextPicture();
  await hands.menu();
  await hands.menus.line("endday");
  for (let i = 0; i < 3; i++) await nextPicture();
  assert.deepEqual(await names(), ["dogfight", "drive", "free", "else", "settings"], "it is the next day");
  await picture("tuesday");
  assert.match(await kept(), /^sample 2$/m);
  well();
  await page.close();
}

/** To the gravel bar in the small aeroplane, which nobody has fetched before. */
export async function flyToTheBar(browser, address, out, watch) {
  const { context, page, well, heard, hands, picture, nextPicture } = await overAlaska(browser, address, out, watch, "gravel");
  await hands.menus.pick("alaska-bar");
  await heard("the small aeroplane is here", 600);
  await nextPicture();
  await picture("1-bar");
  await page.keyboard.down("KeyW");
  await page.waitForTimeout(8000);
  await page.keyboard.up("KeyW");
  await picture("2-flying");
  well();
  await context.close();
}

/** A departure in trail, flown and spoken with keys, and then again from just before the leader turns. */
export async function flyTheTrail(browser, address, out, watch) {
  const visit = await overAlaska(browser, address, out, watch, "trail");
  const { context, page, well, hands, picture, nextPicture, look } = visit;
  await hands.menus.pick("alaska-trail");
  await nextPicture();
  await picture("1-runway");
  const spoken = [];
  const talk = async () => {
    const say = await page.evaluate(() => window.game.goal());
    if (!say) return;
    spoken.push(say);
    await page.keyboard.press("Space");
    if (["TURNING", "VISUAL"].includes(say)) await picture(`2-${say.toLowerCase()}`);
  };
  // Down the runway and off it; then with keys into the cloud, until he has turned after his leader; and then out on top.
  await flyUnseen(visit, 30);
  await flyUntil(visit, "trail", 1, async () => spoken.includes("NEGATIVE CONTACT"), talk);
  await flyUnseen(visit, 15);
  await flyUntil(visit, "trail", 1, async () => spoken.includes("TURNING"), talk);
  await flyUnseen(visit, 40);
  await flyUntil(visit, "trail", 3, never, talk);
  console.log(`trail: ${spoken.join(", ")}`);
  assert(["NEGATIVE CONTACT", "TURNING", "VISUAL"].every(what => spoken.includes(what)), spoken.join());
  await page.waitForTimeout(1500);
  // A slow machine draws less than one picture in that time, and the card answers only once it has been seen.
  for (let i = 0; i < 8; i++) await nextPicture();
  await picture("3-card");
  // The first button.
  await page.keyboard.press("Enter");
  await nextPicture();
  const again = await look();
  assert(again.stage === FLYING && again.where === AIR, JSON.stringify(again));
  assert(await page.evaluate(() => window.game.state()[3]) > 250, "it begins again in the climb");
  await picture("4-again");
  well();
  await context.close();
}

/** It is a PNG file of the right size, a browser can open it, and there is something on it. */
async function isAPhotograph(page, file, size, kind) {
  assert.equal(file.subarray(1, 4).toString(), "PNG");
  const seen = await page.evaluate(async bytes => {
    const drawn = await createImageBitmap(new Blob([Uint8Array.from(atob(bytes), c => c.charCodeAt(0))], { type: "image/png" }));
    const paper = new OffscreenCanvas(drawn.width, drawn.height).getContext("2d");
    paper.drawImage(drawn, 0, 0);
    const { data } = paper.getImageData(0, 0, drawn.width, drawn.height);
    const [reds, greens] = [0, 1].map(one => data.filter((_, i) => i % 4 === one).sort()), mean = greens.reduce((sum, v) => sum + v, 0) / greens.length;
    const spread = all => all[Math.floor(all.length * 0.997)] - all[Math.floor(all.length * 0.003)];
    return { size: [drawn.width, drawn.height], mean, green: spread(greens), red: spread(reds) };
  }, file.toString("base64"));
  console.log(`${kind}: saved ${file.length} bytes, ${JSON.stringify(seen)}`);
  assert.deepEqual(seen.size, size);
  // A jet far off in a plain sky is still a photograph: something on it is much darker than the rest, or, with the sun on it, as
  // bright as the sky but not as blue. Sky alone, with its thin cloud, spreads over some 20 in green and 40 in red.
  assert(seen.mean > 20 && seen.mean < 235 && (seen.green > 40 || seen.red > 55), "there is something to see on it");
}

function keys(page) {
  const down = new Set();
  const press = async key => { await page.keyboard.press(key); await page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go)))); };
  const hold = async wanted => {
    for (const key of [...down]) if (!wanted.has(key)) { down.delete(key); await page.keyboard.up(key); }
    for (const key of wanted) if (!down.has(key)) { down.add(key); await page.keyboard.down(key); }
  };
  // A key is on or off, so a little is a tap now and then.
  const owed = [0, 0];
  const tapped = amounts => amounts.map((amount, i) => {
    owed[i] = amount ? owed[i] + amount : 0;
    const now = Math.abs(owed[i]) >= 0.5 ? Math.sign(owed[i]) : 0;
    owed[i] -= now;
    return now;
  });
  const arrows = ([right, up]) => [right > 0 && "ArrowRight", right < 0 && "ArrowLeft", up > 0 && "ArrowDown", up < 0 && "ArrowUp"];
  return {
    does: ({ right, up, power, round }) => hold(new Set([...arrows(tapped([right, up])),
      power > 0.3 && "KeyW", power < -0.3 && "KeyS", round && "KeyL"].filter(Boolean))),
    rest: () => hold(new Set()),
    menu: () => press("Escape"),
    leave: () => press("Escape"),
    menus: menusByKeys(page, press),
    button: async which => { for (let i = 0; i < which; i++) await press("ArrowRight"); await press("Enter"); },
  };
}

async function fingers(context, page, size, insets) {
  const glass = await context.newCDPSession(page);
  await glass.send("Emulation.setSafeAreaInsetsOverride", { insets });
  const { touch, tap } = touching(glass);
  const [x, y] = [size.width * 0.5, size.height * 0.62];
  let down = 0;
  /** One of the four buttons under a photograph, laid out as page.rs does. */
  const button = which => {
    const [left, right] = [insets.left + 12, size.width - insets.right - 12];
    const across = Math.min((right - left - 24) / 4, 150), start = (left + right - across * 4 - 24) / 2;
    return tap(start + which * (across + 8) + across / 2, size.height - insets.bottom - 12 - 23);
  };
  // A thumb that hardly moves and is gone within half a second is a tap, and a tap is the menu. This one means to steer.
  let began = 0, far = 0;
  const lift = async () => {
    if (down === 1 && far <= 12) await page.waitForTimeout(Math.max(0, began + 600 - Date.now()));
    if (down) await touch("touchEnd", []);
    down = far = 0;
  };
  return {
    does: async ({ right, up, power, round }) => {
      if (power) {
        await lift();
        const button = await page.getByRole("button", { name: power > 0 ? "More power" : "Less power" }).boundingBox({ timeout: 5000 }).catch(() => null);
        if (button) await tap(button.x + button.width / 2, button.y + button.height / 2);
      }
      // The thumb is the stick, so to climb is to pull it down the glass.
      const at = [[x, y]], to = [[x + 72 * right, y + 72 * up]];
      if (round) { at.push([x - 90, y - 60]); to.push([x - 90 + 60 * round, y - 60]); }
      if (!right && !up && !round) return lift();
      if (down !== at.length) {
        await lift();
        await touch("touchStart", at);
        [down, began] = [at.length, Date.now()];
      }
      far = Math.max(far, 72 * Math.hypot(right, up));
      await touch("touchMove", to);
    },
    rest: lift,
    /** To the question of how to steer: 0 is with a thumb and 1 by tilting. */
    answer: which => tap(...steering(which, size, insets)),
    menu: () => tap(x, y),
    /** Where MENU is written on foot and at the wheel. */
    corner: () => tap(size.width * 0.08, size.height * 0.09),
    leave: () => button(3),
    menus: menusByFinger(page, tap, () => size),
    button,
  };
}
