// Simulate 60 Hz hand motion and a permission prompt on touch release. Hardware needs a real phone.
import assert from "node:assert/strict";
import { join } from "node:path";
import { SLOW, menusByFinger } from "./test-menus.mjs";
import { IPHONE, listenIn, steering, touching } from "./test-phone.mjs";

const LYING = { size: { width: 844, height: 390 }, edges: { left: 47, right: 47, top: 0, bottom: 21 } };
const UPRIGHT = { size: { width: 390, height: 844 }, edges: { left: 0, right: 0, top: 47, bottom: 34 } };
const AIR = 1, MENU = 2, LINE_UP = 1, ROTATE = 3;
const SAVED = "guns-only-flight";

/** Runs in the page: a phone held at a slant, which `hand` tilts to the right and nearer, degrees. */
function aPhone(says) {
  const hand = window.hand = { right: 0, near: 0, turned: 90, asked: 0, wrongly: 0, speaks: false };
  Object.defineProperty(screen.orientation, "angle", { configurable: true, get: () => hand.turned });
  DeviceOrientationEvent.requestPermission = () => {
    if (window.event?.type !== "touchend") {
      hand.wrongly++;
      return Promise.reject(new DOMException("not from the lifting of a finger", "NotAllowedError"));
    }
    hand.asked++;
    dispatchEvent(new Event("blur"));
    return new Promise(answer => setTimeout(() => { hand.speaks = says === "granted"; answer(says); }, 400));
  };
  setInterval(() => {
    if (!hand.speaks) return;
    const shake = 0.2 * Math.sin(performance.now() * 0.0565), right = hand.right + shake, near = hand.near - shake;
    const [beta, gamma] = { 0: [40 + near, right], 90: [right, -40 - near], 270: [-right, 40 + near] }[hand.turned];
    dispatchEvent(new DeviceOrientationEvent("deviceorientation", { alpha: 123, beta, gamma }));
  }, 1000 / 60);
}

export async function flyByTilting(browser, address, out, watch) {
  const context = await browser.newContext({ viewport: LYING.size, isMobile: true, hasTouch: true, userAgent: IPHONE });
  const visit = async (saved, says) => {
    const page = await context.newPage();
    const watched = watch(page);
    await page.addInitScript(([key, saved]) => { if (saved) { localStorage.setItem(key, `${saved}\nover canyon-about\ngoing on`); sessionStorage.setItem(key, "on the way"); } else if (!sessionStorage.getItem(key)) { localStorage.removeItem(key); sessionStorage.setItem(key, "on the way"); } }, [SAVED, saved]);
    await page.addInitScript(aPhone, says);
    await page.addInitScript(listenIn);
    const glass = await context.newCDPSession(page);
    const hold = async ({ size, edges }) => {
      await page.setViewportSize(size);
      await glass.send("Emulation.setSafeAreaInsetsOverride", { insets: edges });
    };
    await hold(LYING);
    let bringLand;
    const wanted = new Promise(go => { bringLand = go; });
    await page.route(/\/data\/(draft|world|roads|towns)/, async route => { await wanted; await route.continue(); });
    await page.goto(`${address}/?flight&audioQa=silent`);
    await watched.heard("page: flying", 400);
    const state = async () => {
      const [heading, bank, climb, knots, where, leg, , wheels] = await page.evaluate(() => [...window.game.state()]);
      return { heading, bank, climb, knots, where, leg, wheels };
    };
    const until = async (what, is, seconds = 240) => {
      let s;
      for (const end = Date.now() + SLOW * seconds * 1000; Date.now() < end; await page.waitForTimeout(50)) {
        s = await state();
        if (is(s)) return s;
        watched.well();
      }
      assert.fail(`${what}: ${JSON.stringify(s)}`);
    };
    const picture = name => page.screenshot({ path: join(out, `tilt-${name}.png`), timeout: 900_000 });
    const tilt = (right, near, more = {}) => page.evaluate(to => Object.assign(window.hand, to), { right, near, ...more });
    const hurry = tenths => page.evaluate(n => window.game.hurry(n), tenths);
    const pictures = async n => { for (let i = 0; i < n; i++) await page.evaluate(() => new Promise(requestAnimationFrame)); };
    const hands = touching(glass);
    return { page, ...watched, ...hands, menus: menusByFinger(page, hands.tap, () => page.viewportSize()), hold, bringLand, state, until, picture, tilt, hurry, pictures };
  };

  // A first visit opens in the fight and asks nothing. The first flight, from the menu, asks how to steer. Allow tilt for it.
  {
    const v = await visit("", "granted");
    await v.until("it opens in the fight", s => s.where === AIR);
    await v.pictures(3);
    await v.picture("0-fight");
    await v.tap(400, 200);
    await v.until("a tap is the menu", s => s.where === MENU);
    v.lines.length = 0;
    await v.menus.fly("canyon-first").catch(error => assert.match(String(error), /navigation|destroyed|closed/));
    await v.heard("page: flying", 400);
    await v.until("it asks how to steer", s => s.where === MENU);
    await v.pictures(3);
    await v.picture("1-asked");
    assert.equal(await v.page.evaluate(() => window.hand.asked), 0, "Safari is not asked before the player has chosen");
    await v.tap(...steering(1, LYING.size, LYING.edges));
    await v.heard("page: steering by tilt", 60);
    await v.until("and the flight goes on by itself when Safari's question has gone", s => s.where === AIR);
    const { asked, wrongly } = await v.page.evaluate(() => window.hand);
    assert.deepEqual([asked, wrongly], [1, 0], "asked once, from the lifting of a finger");
    await v.hurry(3);
    const said = [];
    for (const end = Date.now() + SLOW * 1_200_000; said.length < 4; await v.pictures(2)) {
      v.well();
      const [words, right, up, power] = await v.page.evaluate(() => [window.game.said(), ...[...window.game.wish()].slice(0, 3)]);
      if (words && words !== said.at(-1)) {
        said.push(words);
        console.log(`tilt: "${words}"`);
        await v.picture(`2-lesson-${said.length}`);
      }
      await v.tilt(18 * right, 18 * up);
      if (power) await slide(v, power > 0 ? -50 : 50);
      assert(Date.now() < end, `the lesson does not go on: ${said.join(" / ")}`);
    }
    assert.match(await v.page.evaluate(key => localStorage.getItem(key), SAVED), /^steer tilt$/m);
    v.well();
    await v.page.close();
  }

  // Remember tilt. The first tap only requests permission again.
  {
    const v = await visit("begun yes\nlandings 5\nview chase\nsteer tilt", "granted");
    await v.until("in the air", s => s.where === AIR);
    await v.pictures(3);
    await v.picture("3-tap-first");
    await v.tap(400, 200);
    await v.heard("page: steering by tilt", 60);
    await v.until("flying", s => s.where === AIR);
    await v.tap(400, 200);
    await v.until("and a tap is the menu again", s => s.where === MENU);
    await v.pictures(3);
    await v.picture("4-menu");
    await v.menus.fly("canyon-about");
    await v.until("flying about", s => s.where === AIR && Math.abs(s.bank) < 1);
    await v.pictures(20);

    await v.tilt(12, 0);
    await v.until("right rolls right", s => s.bank > 35);
    await v.tilt(0, 0);
    await v.pictures(15);
    await v.picture("5-banked");
    const level = await v.state();
    await v.pictures(20);
    const after = await v.state();
    assert(level.bank > 30 && Math.abs(after.bank - level.bank) < 6, `levelled, it keeps its bank: ${level.bank} ${after.bank}`);
    await v.tilt(-12, 0);
    await v.until("and left rolls back", s => s.bank < 4);
    await v.tilt(0, 0);
    await v.pictures(10);
    await v.tilt(0, 10);
    await v.until("nearer raises the nose", s => s.climb > 8);
    await v.tilt(0, -10);
    await v.until("away lowers it", s => s.climb < 0);
    await v.tilt(0, 0);

    // The thumbs. The lever stays where it is put.
    const lever = () => v.page.evaluate(() => window.game.lever());
    const before = await lever();
    await slide(v, -60);
    await v.pictures(5);
    const put = await lever();
    await v.pictures(15);
    assert(put > before + 0.2 && Math.abs(await lever() - put) < 0.01, `the lever: ${before} ${put} ${await lever()}`);
    for (const name of ["VIEW", "WHEELS", "CENTRE"]) {
      const { width, height, x } = await button(v, name).boundingBox();
      assert(width >= 44 && height >= 44 && x + width <= LYING.size.width - LYING.edges.right, `${name}: ${width} by ${height} at ${x}`);
    }
    await press(v, "WHEELS");
    await v.until("the wheels come down", s => s.wheels === 1);
    await press(v, "WHEELS");
    await v.until("and go up", s => s.wheels === 0);
    const { bank } = await v.state();
    await v.touch("touchStart", [[500, 200]]);
    await v.touch("touchMove", [[560, 190]]);
    await v.pictures(12);
    await v.picture("6-look");
    assert(Math.abs((await v.state()).bank - bank) < 4, "a thumb looks round and does not steer");
    await v.touch("touchEnd", []);

    // Held in another way, one tap makes that the middle.
    await v.tilt(14, 0);
    await press(v, "CENTRE");
    await v.pictures(25);
    const from = (await v.state()).bank;
    await v.pictures(20);
    assert(Math.abs((await v.state()).bank - from) < 5, "after CENTRE it does not roll");

    // The other way up, and upright, in the middle of it.
    for (const [turned, way, name] of [[270, LYING, "7-other-way-up"], [0, UPRIGHT, "8-upright"]]) {
      await v.tilt(0, 0, { turned });
      await v.hold(way);
      await v.pictures(25);
      const was = (await v.state()).bank;
      await v.tilt(-10, 0);
      await v.until(`${name}: left is left`, s => ((s.bank - was + 540) % 360) - 180 < -15);
      await v.tilt(0, 0);
      await v.pictures(5);
      await v.picture(name);
    }
    await v.tilt(0, 0, { turned: 90 });
    await v.hold(LYING);

    // The sensors fall silent, and a thumb flies.
    await v.tilt(0, 0, { speaks: false });
    await v.page.locator("#lever").waitFor({ state: "hidden", timeout: 60_000 });
    const still = (await v.state()).bank;
    await v.touch("touchStart", [[300, 200]]);
    await v.touch("touchMove", [[350, 200]]);
    await v.until("a thumb steers", s => ((s.bank - still + 540) % 360) - 180 > 10);
    await v.touch("touchEnd", []);
    await v.tilt(0, 0, { speaks: true });
    await v.page.locator("#lever").waitFor({ timeout: 60_000 });

    // Off the runway with the lever and a tilt.
    v.bringLand();
    await v.heard("the land has arrived", 900);
    await v.heard("everything is here", 900);
    await v.tap(400, 200);
    await v.until("the menu", s => s.where === MENU);
    await v.menus.fly("canyon-take-off");
    await v.until("on the runway", s => s.where === AIR && s.leg === LINE_UP, 600);
    await v.pictures(3);
    await v.picture("9-runway");
    await slide(v, -90);
    await v.hurry(3);
    await v.until("fast enough to lift", s => s.leg === ROTATE);
    await v.tilt(0, 14);
    await v.until("climbing away", s => s.climb > 4);
    await v.tilt(0, 0);
    await v.hurry(0);
    await v.pictures(2);
    await v.picture("10-off");

    // And back to a thumb, by the same line of the menu.
    await v.tap(400, 200);
    await v.until("the menu", s => s.where === MENU);
    await v.menus.line("steer");
    await v.pictures(3);
    assert.match(await v.page.evaluate(key => localStorage.getItem(key), SAVED), /^steer thumb$/m);
    await v.menus.line("resume");
    await v.until("flying", s => s.where === AIR);
    assert(await v.page.locator("#lever").isHidden());
    v.well();
    await v.page.close();
  }

  // Deny tilt. Explain once and switch to touch.
  {
    const v = await visit("begun yes\nlandings 5\nview chase", "denied");
    await v.until("in the air", s => s.where === AIR);
    await v.tap(400, 200);
    await v.until("the menu", s => s.where === MENU);
    await v.menus.line("steer");
    await v.heard("no steering by tilt: denied", 60);
    await v.menus.line("resume");
    await v.until("flying", s => s.where === AIR);
    await v.pictures(3);
    await v.picture("11-refused");
    assert.match(await v.page.evaluate(key => localStorage.getItem(key), SAVED), /^steer thumb$/m);
    v.well();
    await v.page.close();
  }
  await context.close();
}

const button = (v, name) => v.page.getByRole("button", { name, exact: true });

async function press(v, name) {
  const b = await button(v, name).boundingBox();
  await v.tap(b.x + b.width / 2, b.y + b.height / 2);
}

/** A finger on the lever, so many points down from wherever its knob is. */
async function slide(v, down) {
  const b = await v.page.locator("#lever").boundingBox({ timeout: 5000 });
  const [x, y] = [b.x + b.width / 2, b.y + b.height / 2];
  await v.touch("touchStart", [[x, y]]);
  await v.touch("touchMove", [[x, y + down]]);
  await v.pictures(3);
  await v.touch("touchEnd", []);
}
