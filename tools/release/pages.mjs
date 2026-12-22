// Pages serves the custom domain at /. Keep the original flight files and
// worker digests, and add the independently packaged car under /rc/, and the new game under /next/
// when there is a build of it.
import {readFile, writeFile, stat, cp, rm} from "node:fs/promises";
import {createHash} from "node:crypto";
import {resolve, join} from "node:path";
import {pathToFileURL} from "node:url";
import assert from "node:assert/strict";

const [directory, revision, car, next] = process.argv.slice(2);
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
  assert(!name.includes("..") && !name.startsWith("rc/") && !name.startsWith("next/"));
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
if (next) {
  // The current game is published whatever is wrong with the new one.
  const place = join(root,"next");
  try {
    await cp(resolve(next),place,{recursive:true,force:false,errorOnExist:true});
    const page = (await read("next/index.html")).toString();
    const code = page.match(/src="\.\/(code-[0-9a-f]+)\/main\.js"/)?.[1];
    assert(code, "its page should name its scripts");
    const { FILES } = await import(pathToFileURL(join(place,code,"manifest.js")));
    for (const [name, file] of Object.entries(FILES)) {
      assert.equal((await stat(join(place,file.path))).size, file.bytes, name);
    }
    console.log("Added /next/ with",Object.keys(FILES).length,"files");
  } catch (error) {
    await rm(place,{recursive:true,force:true});
    console.log("::warning::publishing without /next/:",error.message);
  }
}
await writeFile(join(root,"CNAME"),"guns-only.com\n");
await writeFile(join(root,".nojekyll"),"");
console.log("Verified",manifest.assets.length,"flight assets and RC for guns-only.com",info.build);
