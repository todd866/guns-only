// Refuse raw source trees, missing runtime resources and mixed-build shells.
// Run after dotnet publish, with server functions already removed.
import assert from "node:assert/strict";
import { SourceTextModule } from "node:vm";
import { createHash } from "node:crypto";
import { access, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { writeOfflineManifest } from "./offline-manifest.mjs";

const [, , directory, revision] = process.argv;
const root = resolve(directory);
const read = name => readFile(join(root, name));
const build = (await read("render/release/release_identity.js")).toString()
  .match(/export const RELEASE_BUILD = "(\d+)"/)?.[1];
assert.ok(build);
for (const name of ["index.html","app.js","cobra-lab/index.html","cobra-lab/main.js",
  "okanagan/index.html","okanagan/main.js","service-worker.js"]) {
  const text = (await read(name)).toString();
  assert.ok(!text.includes("__RELEASE_BUILD__"), "Unpublished shell: " + name);
  if (name.endsWith(".html")) assert.ok(text.includes("?v=" + build), "Build mismatch: " + name);
}
for (const name of ["_framework/blazor.webassembly.js","_framework/dotnet.js",
  "render/shell/flight_deck.css","render/cobra/flight_core.js","render/shell/flight_poster.js",
  "art/jet-f22-generated-v4.webp","art/jet-cobra-generated-v4.webp"]) await access(join(root, name));
const boot = JSON.parse(await read("_framework/blazor.boot.json"));
assert.equal(boot.mainAssemblyName, "GunsOnly.Web");
assert.ok(boot.resources.assembly["GunsOnly.Web.wasm"]);
for (const group of ["assembly","wasmNative","jsModuleNative","jsModuleRuntime"]) {
  for (const [file, digest] of Object.entries(boot.resources[group])) {
    const actual = createHash("sha256").update(await read("_framework/" + file)).digest("base64");
    assert.equal("sha256-" + actual, digest, "Invalid runtime resource: " + file);
  }
}
// Resolve the release URLs as a browser would. Link without evaluating DOM,
// WebGL or audio code. A missing static module can otherwise leave a blank HUD.
// On the VPS /api/build-info is a separate service. Keep the release gate
// coupled to the atomic document-root swap, including on a rollback.
const identity = "render/release/release_identity.js";
const original = (await read(identity)).toString();
assert.ok(original.includes('BUILD_INFO_PATH = "/api/build-info"'));
await writeFile(join(root, identity), original.replace('BUILD_INFO_PATH = "/api/build-info"',
  'BUILD_INFO_PATH = "/flight-build.json"'));
const graph = new Map();
async function link(path, from) {
  assert.match(path, /^(\.|\/)/);
  const url = new URL(path, from?.identifier ?? "https://flight.invalid/");
  if (!graph.has(url.href)) {
    const source = await read(url.pathname);
    if (!graph.has(url.href)) graph.set(url.href, new SourceTextModule(
      source.toString(), { identifier: url.href }));
  }
  return graph.get(url.href);
}
for (const name of ["/app.js", "/cobra-lab/main.js", "/okanagan/main.js"]) {
  const entry = await link(name);
  await entry.link(link);
}
console.log("Linked", graph.size, "module URLs");
const manifest = await writeOfflineManifest(root, build);
const deployment = createHash("sha256").update(await read("offline-manifest.json")).digest("hex").slice(0,20);
const info = { build, revision: revision || null, deployment };
// Deliberately outside the offline manifest so an old worker cannot pin it.
for (const path of ["api/build-info", "flight-build.json"]) {
  await writeFile(join(root, path), JSON.stringify(info) + "\n");
}
console.log("Verified flight build", info, manifest);
