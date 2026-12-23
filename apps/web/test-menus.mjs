// Through the menus by the names of their lines, as a person reads them, so that no test minds where a line is.
//
// `window.game.menu()` says what is on the page that is open: see `Game.menu` in guns-web.
import assert from "node:assert/strict";

const read = page => page.evaluate(() => JSON.parse(window.game.menu()));
const nextPicture = page => page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
/** The lines of the page once `is` finds what it looks for among them. A picture may take seconds, and a page comes with one. */
async function once(page, what, is) {
  let all;
  for (const end = Date.now() + 120_000; Date.now() < end; await nextPicture(page)) {
    all = await read(page);
    if (all.some(is)) return all;
  }
  assert.fail(`${what} is not there: ${JSON.stringify(all)}`);
}
/** What flies it, by its word. */
const craft = word => ["-heli-", "-school-"].find(part => word.includes(part)) ?? "jet";

/** `show` goes to a line, `choose` presses it, and `inside` goes from a group to what is in it. */
function menus(page, { show, choose, inside }) {
  const line = async name => { await choose(name); await nextPicture(page); };
  /** From the page of things to fly, by the word that the game keeps each of them by, such as "alaska-low". */
  const pick = async word => {
    for (const group of (await once(page, "what there is to fly", l => l.column === 1)).filter(l => l.column === 0)) {
      await show(group.name);
      if ((await once(page, `${group.name}, lit`, l => l.column === 0 && l.lit && l.name === group.name)).some(l => l.column === 1 && l.name === word)) {
        await inside();
        return choose(word);
      }
    }
    await show("fly about");
    await inside();
    const here = async () => (await once(page, "here", l => l.name === "here")).find(l => l.name === "here").says;
    for (let i = 0; i < 4 && craft(await here()) !== craft(word); i++) await line("in");
    for (let i = 1; i < 25; i++) {
      if (await here() === word) return choose("here");
      await line(i % 8 ? "from" : "over");
    }
    assert.fail(`no way to ${word}`);
  };
  return { read: () => read(page), show: async group => { await show(group); await nextPicture(page); }, line, pick, fly: async word => { await line("else"); await pick(word); } };
}

export function menusByKeys(page, press) {
  const show = async name => {
    const all = await once(page, name, l => l.name === name), to = all.findIndex(l => l.name === name);
    const from = all.findIndex(l => l.lit && l.column === all[to].column);
    for (let i = 0; i < Math.abs(to - from); i++) await press(to > from ? "ArrowDown" : "ArrowUp");
  };
  return { ...menus(page, { show, choose: async name => { await show(name); await press("Enter"); }, inside: () => press("Enter") }), press };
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
  return { ...menus(page, { show: touch, choose: touch, inside: async () => {} }), at };
}
