import assert from "node:assert/strict";
import { readFile, stat } from "node:fs/promises";
import test from "node:test";
import vm from "node:vm";

const root = new URL("../../../", import.meta.url);
const html = await readFile(new URL("cobra-lab/index.html", root), "utf8");
const script = html.split('<script type="module">')[1].split("</script>")[0];
// Substitute just the two dynamic imports. Test the shipping startup order
// with deferred promises rather than assuming elapsed network time.
async function start(allowed) {
  const events = [];
  const runtime = Promise.withResolvers();
  const handoff = Promise.withResolvers();
  const ctx = {
    __gunsPrebootReady: handoff.promise,
    Blazor: { start() { events.push("engine"); return runtime.promise; } },
    window: {
      cobraStage: text => events.push(text),
      cobraBootFailed: () => events.push("retry"),
    },
    document: {
      head: { append(el) { events.push(el.href ?? "loader"); el.load?.(); } },
      createElement: () => ({
        setAttribute() {},
        addEventListener(type, fn) { this[type] = fn; },
      }),
      querySelector: () => null,
    },
    load: async path => {
      if (path.startsWith("/render/release/")) return { renderExperienceGate: () => ({allowed}) };
      events.push("scene");
    },
  };
  const boot = vm.runInNewContext("(async () => {" + script.replaceAll("import(", "load(") + "})()", ctx);
  await Promise.resolve();
  assert.deepEqual(events, []);
  handoff.resolve();
  await boot;
  return {events,runtime,ready:ctx.window.cobraRuntimeReady};
}

test("worker and admission precede scene requests, then scene and engine overlap", async () => {
  const denied = await start(false);
  assert.deepEqual(denied.events, ["Checking flight…", "loader"]);
  const {events,runtime,ready} = await start(true);
  assert.equal(events.filter(t => t === "engine").length, 1);
  assert.ok(events.indexOf("scene") > events.indexOf("engine"));
  assert.ok(!events.includes("Loading scenery…"));
  runtime.resolve();
  await ready;
  assert.equal(events.at(-1), "Loading scenery…");
  const hints = events.filter(t => t.startsWith("/"));
  assert.ok(hints.length > 0);
  for (const href of hints) {
    const asset = new URL(href.slice(1), root);
    assert.ok((await stat(asset)).isFile(), href);
  }
});

test("an early engine failure is still delivered to flight boot", async () => {
  const {runtime,ready,events} = await start(true);
  runtime.reject(new Error("offline"));
  await assert.rejects(ready, /offline/);
  assert.ok(!events.includes("Loading scenery…"));
});
