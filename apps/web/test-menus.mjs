// Through the menus by the names of their lines, as a person reads them, so that no test minds where a line is.
//
// `window.game.menu()` says what is on the page that is open: see `Game.menu` in guns-web.
import assert from "node:assert/strict";

/** How many times longer than usual everything may take, for a machine that has other work: SLOW=4 node test.mjs … */
export const SLOW = Number(process.env.SLOW ?? 1);

const read = page => page.evaluate(() => JSON.parse(window.game.menu()));
const nextPicture = page => page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
/** The lines of the page once `is` finds what it looks for among them. A picture may take seconds, and a page comes with one. */
async function once(page, what, is) {
  let all;
  for (const end = Date.now() + SLOW * 120_000; Date.now() < end; await nextPicture(page)) {
    all = await read(page);
    if (all.some(is)) return all;
  }
  assert.fail(`${what} is not there: ${JSON.stringify(all)}`);
}
/** What flies it, by its word. */
const craft = word => ["-heli-", "-school-"].find(part => word.includes(part)) ?? "jet";
/** The lines of the page of things to fly that have a shorter list behind them. */
const DOORS = ["free flight", "helicopter", "ground"];

/** The lines of the pause page. What else stood there is in settings: in its first page, or behind IN THIS GAME. */
const PAUSED = ["resume", "newfight", "restart", "saveddrive", "car", "map", "end", "comfort"];
/** What leads to a line that is not on the page that is open, the nearest first. What else there is to fly is behind the main menu. */
const ways = name => PAUSED.includes(name) ? ["back to the settings", "back to the menu"]
  : ["back to the settings", ...name === "else" ? ["back to the menu", "end"] : ["comfort", "in this game"]];

/** `show` goes to a line, `choose` presses it, `inside` goes from a group to what is in it, and `turn` presses left on the line it is shown. */
function menus(page, { show, choose, inside, turn }) {
  /** Through the pages between, until the line is on the one that is open. */
  const reach = async name => {
    for (let i = 0; i < 5; i++) {
      const all = await once(page, name, l => l.name === name || ways(name).includes(l.name));
      if (all.some(l => l.name === name)) return;
      await choose(ways(name).find(way => all.some(l => l.name === way)));
      // What has just come up takes no press for half a second.
      await page.waitForTimeout(600);
      for (let j = 0; j < 8; j++) await nextPicture(page);
    }
  };
  const line = async name => { await reach(name); await choose(name); await nextPicture(page); };
  /** From the page of things to fly, by the word that the game keeps each of them by, such as "alaska-low". */
  const pick = async word => {
    for (const group of (await once(page, "what there is to fly", l => l.column === 1)).filter(l => l.column === 0)) {
      await show(group.name);
      await once(page, `${group.name}, lit`, l => l.column === 0 && l.lit && l.name === group.name);
      let lines = () => once(page, word, l => l.column === 1);
      if ((await lines()).some(l => l.name === word)) {
        await inside();
        return choose(word);
      }
      // Behind a line of the group: one press opens that list, with what is wanted in it.
      // The gravel bar is behind the first of them as well; the ways to begin are found further down.
      const door = (await lines()).find(l => DOORS.includes(l.name) && (l.name !== "free flight" || word === "alaska-bar") && l.rest.includes(word));
      if (door) {
        await inside();
        await choose(door.name);
        return choose(word);
      }
      // A near duplicate: turned, a press at a time, until it is the one that is wanted.
      if ((await lines()).some(l => l.rest.includes(word))) {
        await inside();
        for (let i = 0; i < 8 && !(await lines()).some(l => l.name === word); i++) {
          await turn((await lines()).find(l => l.name === word || l.rest.includes(word)).name);
        }
        assert((await lines()).some(l => l.name === word), `no way to ${word}`);
        return choose(word);
      }
    }
    // A way to begin with nothing to do.
    await show("fly");
    await inside();
    await choose("free flight");
    const here = async () => (await once(page, "here", l => l.name === "here")).find(l => l.name === "here").says;
    for (let i = 0; i < 4 && craft(await here()) !== craft(word); i++) await line("in");
    for (let i = 1; i < 25; i++) {
      if (await here() === word) return choose("here");
      await line(i % 8 ? "from" : "over");
    }
    assert.fail(`no way to ${word}`);
  };
  return { read: () => read(page), show: async group => { await show(group); await nextPicture(page); }, line, reach, pick, fly: async word => { await line("else"); await pick(word); } };
}

export function menusByKeys(page, press) {
  const show = async name => {
    const all = await once(page, name, l => l.name === name), to = all.findIndex(l => l.name === name);
    const from = all.findIndex(l => l.lit && l.column === all[to].column);
    for (let i = 0; i < Math.abs(to - from); i++) await press(to > from ? "ArrowDown" : "ArrowUp");
  };
  return { ...menus(page, { show, choose: async name => { await show(name); await press("Enter"); }, inside: () => press("Enter"), turn: async name => { await show(name); await press("ArrowLeft"); } }), press };
}

/** `size` says how large the phone is just now. */
export function menusByFinger(page, tap, size) {
  const at = async name => {
    // The edges of the glass may be known a picture later than the page, and move all of it.
    let at, was;
    do {
      was = at;
      at = (await once(page, name, l => l.name === name && l.at)).find(l => l.name === name).at;
      await nextPicture(page);
    } while (String(at) !== String(was));
    const [x, y] = at;
    const { width, height } = size();
    return [x * width, y * height];
  };
  const touch = async name => { await tap(...await at(name)); await nextPicture(page); };
  // A finger turns a line by touching it: what it leads to is a list of its own.
  return { ...menus(page, { show: touch, choose: touch, inside: async () => {}, turn: touch }), at };
}
