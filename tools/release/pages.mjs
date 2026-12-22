// Pages serves the custom domain at /. Keep the original flight files and
// worker digests, and add the independently packaged car under /rc/. Then put the new game at the front:
// the old front page becomes /classic.html, and every other old page stays where it was.
import {readFile, writeFile, stat, cp, rename, mkdir} from "node:fs/promises";
import {createHash} from "node:crypto";
import {resolve, join} from "node:path";
import {pathToFileURL} from "node:url";
import assert from "node:assert/strict";

const [directory, revision, car, game] = process.argv.slice(2);
const root = resolve(directory);
const read = name => readFile(join(root, name));
const hash = data => createHash("sha256").update(data).digest("hex");
const info = JSON.parse(await read("flight-build.json"));
const raw = await read("offline-manifest.json");
assert.equal(hash(raw).slice(0,20), info.deployment);
const manifest = JSON.parse(raw);
assert.equal(info.build, manifest.build);
assert.equal(info.revision, revision);
for (const entry of manifest.assets) {
  assert.match(entry.url, /^\/[^/]/);
  const name = entry.url.slice(1);
  assert(!name.includes("..") && !name.startsWith("rc/"));
  const data = await read(name);
  assert.equal(hash(data), entry.sha256, name);
  assert.equal(data.length, entry.size, name);
}
for (const entry of ["index.html","cobra-lab/index.html","okanagan/index.html"]) {
  assert.match((await read(entry)).toString(), /<base href="\/">/);
}
assert.match((await read("render/progression/campaign_progression.js")).toString(), /route: "\/rc\/"/);
await cp(resolve(car,"rc"),join(root,"rc"),{recursive:true,force:false,errorOnExist:true});
assert.match((await read("rc/index.html")).toString(), /<base href="\/rc\/">/);
for (const asset of ["rc/main.js","rc/assets/world/manifest.json","rc/assets/buggy.glb.gz"]) {
  assert((await stat(join(root,asset))).size > 0, asset);
}
await rename(join(root,"index.html"),join(root,"classic.html"));
await cp(resolve(game),root,{recursive:true,force:true});
const code = (await read("index.html")).toString().match(/src="\.\/(play\/code-[0-9a-f]+)\/main\.js"/)?.[1];
assert(code, "the new game's page should name its scripts");
const { FILES } = await import(pathToFileURL(join(root,code,"manifest.js")));
for (const [name, file] of Object.entries(FILES)) {
  assert.equal((await stat(join(root,"play",file.path))).size, file.bytes, name);
}
await mkdir(join(root,"next"));
await writeFile(join(root,"next/index.html"),'<!doctype html><meta http-equiv="refresh" content="0; url=/"><a href="/">Guns Only</a>\n');
await writeFile(join(root,"CNAME"),"guns-only.com\n");
await writeFile(join(root,".nojekyll"),"");
console.log("Verified",manifest.assets.length,"flight assets and RC for guns-only.com",info.build);
