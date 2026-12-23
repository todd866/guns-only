// Through the menus by the names of their lines, as a person reads them, so that no test minds where a line is.
//
// `window.game.menu()` says what is on the page that is open: see `Game.menu` in guns-web.
import assert from "node:assert/strict";

const read = page => page.evaluate(() => JSON.parse(window.game.menu()));
const nextPicture = page => page.evaluate(() => new Promise(go => requestAnimationFrame(() => requestAnimationFrame(go))));
/** What flies it, by its word. */
const craft = word => ["-heli-", "-school-"].find(part => word.includes(part)) ?? "jet";

/** `show` goes to a line, `choose` presses it, and `inside` goes from a group to what is in it. */
function menus(page, { show, choose, inside }) {
  const line = async name => { await choose(name); await nextPicture(page); };
  /** From the page of things to fly, by the word that the game keeps each of them by, such as "alaska-low". */
  const pick = async word => {
    for (const group of (await read(page)).filter(l => l.column === 0)) {
      await show(group.name);
      if ((await read(page)).some(l => l.column === 1 && l.name === word)) {
        await inside();
        return choose(word);
      }
    }
    await show("fly about");
    await inside();
    const here = async () => (await read(page)).find(l => l.name === "here").says;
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
    const all = await read(page), to = all.findIndex(l => l.name === name);
    assert(to >= 0, `${name} is not there: ${JSON.stringify(all)}`);
    const from = all.findIndex(l => l.lit && l.column === all[to].column);
    for (let i = 0; i < Math.abs(to - from); i++) await press(to > from ? "ArrowDown" : "ArrowUp");
  };
  return menus(page, { show, choose: async name => { await show(name); await press("Enter"); }, inside: () => press("Enter") });
}

/** `size` says how large the phone is just now. */
export function menusByFinger(page, tap, size) {
  const at = async name => {
    const all = await read(page), [x, y] = all.find(l => l.name === name)?.at ?? assert.fail(`${name} is not there: ${JSON.stringify(all)}`);
    const { width, height } = size();
    return [x * width, y * height];
  };
  const touch = async name => { await tap(...await at(name)); await nextPicture(page); };
  return { ...menus(page, { show: touch, choose: touch, inside: async () => {} }), at };
}
