// Stage an already verified release for the public GitHub project URL.
// Never change the archive consumed by the VPS updater.
import {readFile, writeFile, stat} from "node:fs/promises";
import {createHash} from "node:crypto";
import {resolve, join} from "node:path";
import assert from "node:assert/strict";
const root = resolve(process.argv[2]);
const prefix = "/guns-only";
const read = name => readFile(join(root, name));
const hash = data => createHash("sha256").update(data).digest("hex");
const info = JSON.parse(await read("flight-build.json"));
const raw = await read("offline-manifest.json");
assert.equal(hash(raw).slice(0,20), info.deployment);
const manifest = JSON.parse(raw);
assert.equal(info.build, manifest.build);
assert.equal((await read("index.html")).toString().includes('<base href="/">'), true);
if (process.argv[3]) assert.equal(info.revision, process.argv[3]);
for (const entry of manifest.assets) {
  const name = entry.url.slice(1);
  assert(!name.includes("..") && !name.startsWith("/"));
  const data = await read(name);
  assert.equal(hash(data), entry.sha256, name);
  assert.equal((await stat(join(root,name))).size,entry.size);
  entry.url = prefix + entry.url;
  if (!/\.(?:html|js|mjs|css)$/.test(name) || /^(?:_framework|vendor)\//.test(name)) continue;
  let source = data.toString()
    .replaceAll('<base href="/">', '<base href="/guns-only/">')
    .replace(/(["'`(])\/(?=(_framework|art|content|render|cobra-lab|okanagan|medevac|indoor|weekend-ride)\/|\?|flight-build\.json)/g, "$1/guns-only/")
    .replaceAll('../service-worker.js?', '/guns-only/service-worker.js?');
  if (name === 'render/progression/campaign_progression.js') {
    source = source.replace('route: "/rc/"', 'route: "https://guns-only.cohort.md/rc/"')
      .replace('`/${definition.id}/`', '`/guns-only/${definition.id}/`');
  }
  if (name === 'render/shell/standalone_navigation.js') {
    source = source.replace('target.pathname !== "/"','target.pathname !== "/guns-only/"');
  }
  if (name === "render/release/quarantine_gate.js") {
    source = source.replace('standaloneNavigationHref("/",', 'standaloneNavigationHref("/guns-only/",');
  }
  if (source !== data.toString()) {
    await writeFile(join(root,name),source);
    entry.sha256 = hash(source);
    entry.size = Buffer.byteLength(source);
  }
}
const worker = (await read("service-worker.js")).toString()
  .replaceAll('"/index.html"', '"/guns-only/index.html"')
  .replace('"/offline-manifest.json"', '"/guns-only/offline-manifest.json"')
  .replace('"/.guns-offline-ready"', '"/guns-only/.guns-offline-ready"')
  .replace('cache.put("/",', 'cache.put("/guns-only/",')
  .replace('if (url.origin !== self.location.origin || NEVER_CACHE', 'if (!url.pathname.startsWith("/guns-only/") || url.origin !== self.location.origin || NEVER_CACHE');
await writeFile(join(root, "service-worker.js"), worker);
const published = JSON.stringify(manifest);
await writeFile(join(root,"offline-manifest.json"),published);
await writeFile(join(root,"flight-build.json"),JSON.stringify({...info, deployment:hash(published).slice(0,20), mirror:true})+"\n");
await writeFile(join(root,".nojekyll"),"");
console.log("Verified",manifest.assets.length,"assets for",prefix,info.build);
