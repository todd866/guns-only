import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { RELEASE_QUERY_TOKEN } from "../../../../../tools/release/stamp-release.mjs";
import {
  buildInfoUrl,
  createReleaseIdentity,
  RELEASE_BUILD,
  runningBuildInfoUrl,
} from "../release_identity.js";

const require = createRequire(import.meta.url);
const buildInfo = require("../../../api/build-info.js");
const WEB_ROOT = new URL("../../../", import.meta.url);
const REPOSITORY_ROOT = fileURLToPath(new URL("../../../../../", import.meta.url));

function git(args) {
  return spawnSync("git", args, {
    cwd: REPOSITORY_ROOT,
    encoding: "utf8",
  });
}

function asPublished(source) {
  return source.replaceAll(RELEASE_QUERY_TOKEN, RELEASE_BUILD);
}

function laterCommit(left, right) {
  if (!left) return right;
  if (!right || left === right) return left;
  if (git(["merge-base", "--is-ancestor", left, right]).status === 0) return right;
  if (git(["merge-base", "--is-ancestor", right, left]).status === 0) return left;
  return left;
}

function responseRecorder() {
  const headers = new Map();
  return {
    headers,
    statusCode: 0,
    body: undefined,
    setHeader(name, value) { headers.set(String(name).toLowerCase(), value); },
    end(body) { this.body = body; },
  };
}

test("release identity detects mixed shell and superseded production builds", () => {
  const nextBuild = String(Number(RELEASE_BUILD) + 1);
  const current = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    running: { build: RELEASE_BUILD, revision: "abcdef1234567890", deployment: "dpl_current" },
    current: { build: RELEASE_BUILD, revision: "abcdef1234567890", deployment: "dpl_current" },
    lookup: "complete",
  });
  assert.equal(current.stale, false);
  assert.equal(current.state, "current");
  assert.equal(current.telemetryBuild,
    `${RELEASE_BUILD}+rev.abcdef1234567890.dep.dpl_current`);
  assert.match(current.label,
    new RegExp(`BUILD ${RELEASE_BUILD} · REV abcdef12 · DEP dpl_current`));

  const mixed = createReleaseIdentity({
    entrypointBuild: "47",
    current: { build: RELEASE_BUILD },
    lookup: "complete",
  });
  assert.equal(mixed.stale, true);
  assert.equal(
    mixed.label,
    `UPDATE AVAILABLE · RUNNING BUILD 47 · CURRENT BUILD ${RELEASE_BUILD}`,
  );

  const superseded = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    current: { build: nextBuild },
    lookup: "complete",
  });
  assert.equal(superseded.stale, true);
  assert.match(superseded.label, new RegExp(`CURRENT BUILD ${nextBuild}`));

  const redeployed = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    running: { build: RELEASE_BUILD, revision: "aaaaaaaa11111111" },
    current: { build: RELEASE_BUILD, revision: "bbbbbbbb22222222" },
    lookup: "complete",
    locationLike: { hostname: "guns-only.com" },
  });
  assert.equal(redeployed.stale, true);
  assert.match(redeployed.label,
    new RegExp(`RUNNING BUILD ${RELEASE_BUILD} · REV aaaaaaaa`));
  assert.match(redeployed.label,
    new RegExp(`CURRENT BUILD ${RELEASE_BUILD} · REV bbbbbbbb`));

  const sameRevisionNewDeployment = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    running: { build: RELEASE_BUILD, revision: "same-sha", deployment: "dpl_old" },
    current: { build: RELEASE_BUILD, revision: "same-sha", deployment: "dpl_new" },
    lookup: "complete",
  });
  assert.equal(sameRevisionNewDeployment.stale, true,
    "a deployment change remains meaningful even when Git revision is unchanged");
  assert.match(sameRevisionNewDeployment.telemetryBuild, /rev\.same-sha\.dep\.dpl_old/);

  const previewCandidate = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    running: { build: RELEASE_BUILD, revision: "candidate-sha", deployment: "dpl_candidate" },
    current: { build: nextBuild, revision: "production-sha", deployment: "dpl_production" },
    lookup: "complete",
    locationLike: { hostname: "guns-only-git-pivot-hardening.vercel.app" },
  });
  assert.equal(previewCandidate.stale, false,
    "an immutable preview which differs from production must remain flyable");
  assert.equal(previewCandidate.candidate, true);
  assert.equal(previewCandidate.state, "candidate");
  assert.match(previewCandidate.label, /PREVIEW CANDIDATE/);
  assert.match(previewCandidate.label, new RegExp(`PRODUCTION BUILD ${nextBuild}`));
  assert.equal(previewCandidate.telemetry.candidate, true);

  const brokenPreviewRuntime = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    running: { build: "47", revision: "mixed-preview-runtime" },
    current: { build: RELEASE_BUILD, revision: "production-runtime" },
    lookup: "complete",
    locationLike: { hostname: "guns-only-git-pivot-hardening.vercel.app" },
  });
  assert.equal(brokenPreviewRuntime.stale, true,
    "preview leniency must not bless a mixed local shell/runtime");
  assert.equal(brokenPreviewRuntime.candidate, false);

  const mixedRuntimeTuple = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    running: { build: "47", revision: "old-runtime" },
    current: { build: RELEASE_BUILD, revision: "current-runtime" },
    lookup: "complete",
  });
  assert.equal(mixedRuntimeTuple.stale, true,
    "a mixed cached runtime cannot be cleared merely because entrypoint and canonical agree");
  assert.match(mixedRuntimeTuple.label, /RUNNING BUILD 47/);

  const unverified = createReleaseIdentity({
    entrypointBuild: RELEASE_BUILD,
    lookup: "unverified",
  });
  assert.equal(unverified.stale, false);
  assert.equal(unverified.state, "unverified");
  assert.match(unverified.label, /UNVERIFIED/);
});

test("build lookup uses canonical production from Vercel deployments but stays offline locally", () => {
  assert.equal(buildInfoUrl({ hostname: "guns-only.com" }), "/api/build-info");
  assert.equal(runningBuildInfoUrl({ hostname: "guns-only.com" }), "/api/build-info");
  assert.equal(buildInfoUrl({ hostname: "guns-only.cohort.md" }), "/api/build-info");
  assert.equal(runningBuildInfoUrl({ hostname: "guns-only.cohort.md" }), "/api/build-info");
  assert.equal(
    buildInfoUrl({ hostname: "guns-only.vercel.app" }),
    "https://guns-only.com/api/build-info",
    "the retired vercel.app alias compares against canonical production like any preview",
  );
  assert.equal(
    buildInfoUrl({ hostname: "guns-only-git-old.vercel.app" }),
    "https://guns-only.com/api/build-info",
  );
  assert.equal(
    runningBuildInfoUrl({ hostname: "guns-only-git-old.vercel.app" }),
    "/api/build-info",
    "a direct deployment must establish its own provenance before canonical comparison",
  );
  assert.equal(buildInfoUrl({ hostname: "127.0.0.1" }), null);
  assert.equal(runningBuildInfoUrl({ hostname: "127.0.0.1" }), null);
  assert.equal(buildInfoUrl({ hostname: "localhost" }), null);
});

test("local release scripts and GitHub verification require the same Node 24 runtime", async () => {
  assert.equal(process.versions.node.split(".")[0], "24",
    `release contracts must run on Node 24; found ${process.version}`);
  const [checkScript, deployScript, workflow] = await Promise.all([
    readFile(new URL("../../../../../bin/check", import.meta.url), "utf8"),
    readFile(new URL("../../../../../bin/deploy-web", import.meta.url), "utf8"),
    readFile(new URL("../../../../../.github/workflows/verify.yml", import.meta.url), "utf8"),
  ]);
  assert.match(checkScript, /node_major[\s\S]*?!= "24"/,
    "the complete local gate must reject a different Node major");
  assert.match(deployScript, /node_major[\s\S]*?!= "24"/,
    "deployment must reject a different Node major before verification or publishing");
  const jobs = workflow.split(/(?=^  [a-z-]+:\s*$)/m);
  for (const name of ["deterministic", "browser-smoke", "flight-package"]) {
    const job = jobs.find(section => section.startsWith(`  ${name}:`));
    assert.ok(job, `missing ${name} job`);
    assert.deepEqual([...job.matchAll(/node-version: "([^"]+)"/g)].map(match => match[1]), ["24"],
      `${name} must install Node 24`);
  }
});

test("shell, browser module, service worker, and deployment endpoint share one release number", async () => {
  const [indexSource, appSource, hudSource, serviceWorkerSource, deployScript, sceneBuildersSource,
    airframeBuilderSource, airframePrimitivesSource] = await Promise.all([
    readFile(new URL("index.html", WEB_ROOT), "utf8"),
    readFile(new URL("app.js", WEB_ROOT), "utf8"),
    readFile(new URL("hud.js", WEB_ROOT), "utf8"),
    readFile(new URL("service-worker.js", WEB_ROOT), "utf8"),
    readFile(new URL("../../../../../bin/deploy-web", import.meta.url), "utf8"),
    readFile(new URL("render/scene/scene_builders.js", WEB_ROOT), "utf8"),
    readFile(new URL("render/scene/airframe_from_definition.js", WEB_ROOT), "utf8"),
    readFile(new URL("render/scene/airframe_primitives.js", WEB_ROOT), "utf8"),
  ]);
  for (const [label, source] of [
    ["index", indexSource],
    ["app", appSource],
    ["hud", hudSource],
    ["service worker", serviceWorkerSource],
    ["scene builders", sceneBuildersSource],
  ]) {
    assert.doesNotMatch(source, /\?v=\d+/, `${label} must not hard-code a numeric cache buster`);
  }
  assert.match(indexSource, new RegExp(`Build ${RELEASE_QUERY_TOKEN} · verifying`));
  assert.match(serviceWorkerSource, new RegExp(`const RELEASE_BUILD = "${RELEASE_QUERY_TOKEN}"`));
  const index = asPublished(indexSource);
  const app = asPublished(appSource);
  const hud = asPublished(hudSource);
  const serviceWorker = asPublished(serviceWorkerSource);
  const sceneBuilders = asPublished(sceneBuildersSource);
  const airframeBuilder = asPublished(airframeBuilderSource);
  const airframePrimitives = asPublished(airframePrimitivesSource);
  const entrypoint = index.match(/await import\("\.\/app\.js\?v=([^"]+)"\)/);
  const blazorLoader = index.match(
    /loadClassicScript\("\.\/_framework\/blazor\.webassembly\.js\?v=([^"]+)"/,
  );
  const worker = serviceWorker.match(/const RELEASE_BUILD = "([^"]+)"/);
  assert.ok(entrypoint, "index must cache-bust the application entrypoint");
  assert.ok(blazorLoader, "index must cache-bust the Blazor loader");
  assert.ok(worker, "service worker must carry the release cache stamp");
  assert.equal(entrypoint[1], RELEASE_BUILD, "index and canonical release must advance together");
  assert.equal(blazorLoader[1], RELEASE_BUILD,
    "the Blazor loader and canonical release must advance together");
  assert.equal(worker[1], RELEASE_BUILD,
    "service-worker cache and canonical release must advance together");
  assert.equal(buildInfo.RELEASE_BUILD, RELEASE_BUILD, "endpoint and canonical release must match");
  assert.match(deployScript,
    /verify_korea_atlas\.py" "\$atlas_manifest"/,
    "deployments must verify the gitignored terrain atlas before publishing");
  assert.match(deployScript,
    /rsync[\s\S]*?verify_korea_atlas\.py" "\$staged_atlas_manifest"/,
    "deployments must verify the exact staged atlas bytes after copying");
  assert.doesNotMatch(deployScript, /Ukraine atlas pages missing; Rapier theatre may render empty/,
    "a missing deployment atlas must be fatal, not a warning");
  for (const path of [
    "./hud.js",
    "./render/audio/flight_audio.js",
    "./render/debrief/sortie_result.js",
    "./render/hud/limits_panel.js",
    "./render/release/release_identity.js",
    "./render/scene/scene_builders.js",
    "./render/settings/player_settings.js",
    "./render/telemetry/ai_frame_pressure.js",
    "./render/telemetry/telemetry_batch.js",
  ]) {
    const escapedPath = path.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    assert.match(
      app,
      new RegExp(`from "${escapedPath}\\?v=${RELEASE_BUILD}"`),
      `${path} must bypass the previous release worker's cache on the first upgraded load`,
    );
    assert.doesNotMatch(app, new RegExp(`from "${escapedPath}"`),
      `${path} must not retain an unversioned direct import`);
  }
  assert.match(
    hud,
    new RegExp(`from "\\./render/audio/flight_audio\\.js\\?v=${RELEASE_BUILD}"`),
    "the HUD gesture path and render loop must import the same flight-audio module identity",
  );
  assert.doesNotMatch(
    hud,
    /from "\.\/render\/audio\/flight_audio\.js";/,
    "the HUD must not reintroduce an unversioned second flight-audio controller",
  );
  assert.match(sceneBuilders,
    new RegExp(`from "\\./airframe_from_definition\\.js\\?v=${RELEASE_BUILD}"`),
    "the versioned scene graph must not re-enter an older cached airframe builder");
  assert.match(sceneBuilders,
    new RegExp(`from "\\./airframe_primitives\\.js\\?v=${RELEASE_BUILD}"`),
    "scene builders must share the versioned airframe primitive module");
  assert.match(airframeBuilder,
    new RegExp(`from "\\./airframe_primitives\\.js\\?v=${RELEASE_BUILD}"`),
    "the airframe builder must depend on one-way shared primitives");
  assert.doesNotMatch(airframeBuilder, /from "\.\/scene_builders\.js/,
    "airframe construction must not recreate the former ESM circular dependency");
  assert.match(airframePrimitives, /export function createPlanformGeometry/);
  assert.doesNotMatch(app, /const BUILD = new URL\(import\.meta\.url\)/);
  assert.match(app, /BUILD_IDENTITY_REVALIDATE_MS = 60_000/);
  assert.match(app, /function buildIdentityBlocksSortie\(\) \{[^}]*return buildIdentity\.stale === true;\s*\}/,
    "a sortie must block only on a confirmed stale identity, never while checking");
  assert.doesNotMatch(app, /function buildIdentityBlocksSortie\(\) \{[^}]*checking/,
    "build verification must run in the background without locking Fly");
  assert.match(app, /readyStart\.disabled = buildIdentityBlocksSortie\(\)/);
  assert.match(app, /function beginFlight\(\)[\s\S]*?if \(buildIdentityBlocksSortie\(\)/);
  assert.match(app, /buildIdentityLookupSucceeded\s*\?\s*"complete"[\s\S]*?"unverified"/,
    "a failed first lookup must not report the build as verified current");
  assert.match(app,
    /runningBuildInfo = await fetchBuildInfo\(runningUrl, controller\.signal\)[\s\S]*?const current = await fetchBuildInfo\(currentUrl, controller\.signal\)/,
    "direct deployments must read running provenance before canonical current provenance");
  assert.match(app,
    /!runningBuildInfo[\s\S]*?runningUrl === currentUrl[\s\S]*?runningBuildInfo = current/,
    "a preview must never borrow canonical production metadata as its running provenance");
  assert.match(app, /installDisposedPageRestore\(\)/,
    "BFCache restore must reload the disposed runtime before flying again");
  assert.match(app, /showScreen && ready && !wasScreenVisible/,
    "only an actually visible Ready boundary may revalidate the release");
  assert.match(app, /!document\.hidden\) void resolveBuildIdentity\(\)/);
  assert.match(app, /window\.addEventListener\("focus", \(\) => void resolveBuildIdentity\(\)\)/);
  assert.doesNotMatch(app, /setInterval\([^)]*resolveBuildIdentity/);
  assert.match(app, /async function reloadCurrentBuild\(\)/,
    "reload must be async so it can drop the service-worker cache before navigating");
  assert.match(app, /registration\.update\(\)/,
    "reload must request an update while preserving a usable offline release");
  assert.doesNotMatch(app, /caches\.delete/,
    "a user reload must not erase the only offline copy");
  assert.match(app,
    /new URLSearchParams\(window\.location\.search\)\.get\("audioQa"\) === "silent"[\s\S]*?destination\.searchParams\.set\("audioQa", "silent"\)/,
    "stale-build reload must preserve the explicit shared-machine silent audio clamp");
  assert.match(index, /id="ready-build"[^>]*hidden/,
    "retain the inspectable identity without a visible build line");
  assert.match(index, new RegExp(`id="ready-settings"[^>]*title="Build ${RELEASE_BUILD} · verifying"`),
    "the initial identity belongs in the Settings tooltip");
  assert.match(app, /readySettings\.title = buildIdentity\.label/,
    "the tooltip must follow release lookup state");
  assert.match(app, /readyBuild\.parentElement\.hidden = !buildIdentity\.stale/,
    "only a stale release should reveal the reload row");
  assert.match(index, /id="ready-build-reload"/);

  const prebootGate = index.indexOf("globalThis.__gunsPrebootReady = (async () =>");
  const prebootAwait = index.indexOf("await globalThis.__gunsPrebootReady;");
  const appEntrypoint = index.indexOf(`./app.js?v=${RELEASE_BUILD}`);
  const blazorEntrypoint = index.indexOf(
    `./_framework/blazor.webassembly.js?v=${RELEASE_BUILD}`,
  );
  assert.ok(prebootGate >= 0, "index must establish the upgrade gate");
  assert.ok(prebootGate < prebootAwait
    && prebootAwait < appEntrypoint
    && prebootAwait < blazorEntrypoint,
  "the upgrade gate must settle before either runtime graph can be fetched");
  assert.doesNotMatch(index,
    /<script[^>]+(?:src="\.\/app\.js|src="\.\/_framework\/blazor\.webassembly\.js)/,
    "static runtime tags can race ESM linking against an older controlling worker");
  assert.match(index,
    new RegExp(`const releaseBuild = new URL\\("\\.\/service-worker\\.js\\?v=${RELEASE_BUILD}"`),
    "the preboot comparison must derive from an automatically stamped release URL");
  assert.match(index,
    /navigator\.serviceWorker\?\.controller[\s\S]*?\[controller, \.\.\.registeredWorkers\][\s\S]*?worker\.scriptURL[\s\S]*?searchParams\.get\("v"\)/,
    "the gate must distinguish every current or pending worker by its release query");
  assert.match(index,
    /registration\.active,[\s\S]*?registration\.waiting,[\s\S]*?registration\.installing,[\s\S]*?staleWorker/,
    "the gate must catch a stale registration before it becomes the controlling worker");
  assert.match(index, /controllerchange[\s\S]*sw\.register\(/,
    "the gate must wait for a prepared worker");
  assert.doesNotMatch(index, /caches\.delete|registration\.unregister/,
    "preboot must retain working caches during a failed update");
  assert.match(app,
    /async function boot\(\) \{[\s\S]*?await \(globalThis\.__gunsPrebootReady \?\? Promise\.resolve\(\)\);[\s\S]*?await blazor\.start\(\);/,
    "Blazor startup must await the index upgrade gate");
  assert.match(app,
    new RegExp(`serviceWorker\\.register\\("service-worker\\.js\\?v=${RELEASE_BUILD}"\\)`),
    "the installed worker URL must carry the release query inspected by the next upgrade");
});

test("every published sub-application shares the release-qualified service worker", async () => {
  const subAppSources = await Promise.all([
    readFile(new URL("../../../indoor/index.html", import.meta.url), "utf8"),
    readFile(new URL("../../../indoor/game.js", import.meta.url), "utf8"),
    readFile(new URL("../../../medevac/index.html", import.meta.url), "utf8"),
    readFile(new URL("../../../medevac/app.js", import.meta.url), "utf8"),
  ]);
  for (const source of subAppSources) {
    assert.doesNotMatch(source, /\?v=\d+/, "sub-app source must not hard-code a numeric cache buster");
  }
  const [indoorIndex, indoorApp, medevacIndex, medevacApp] = subAppSources.map(asPublished);
  for (const [label, source] of [
    ["indoor HTML", indoorIndex],
    ["indoor app", indoorApp],
    ["medevac HTML", medevacIndex],
    ["medevac app", medevacApp],
  ]) {
    assert.match(source,
      new RegExp(`(?:release_identity\\.js|(?:game|app)\\.js)\\?v=${RELEASE_BUILD}`),
      `${label} must load its release-qualified entrypoint or identity module`);
  }
  assert.match(indoorApp,
    /serviceWorker\.register\(`\.\.\/service-worker\.js\?v=\$\{RELEASE_BUILD\}`\)/);
  assert.match(medevacApp,
    /serviceWorker\.register\(`\.\.\/service-worker\.js\?v=\$\{RELEASE_BUILD\}`\)/);
  assert.doesNotMatch(`${indoorApp}\n${medevacApp}`,
    /serviceWorker\.register\("\.\.\/service-worker\.js"\)/,
    "a sub-app must never replace the release-qualified worker with an unversioned registration");
  for (const [label, source, entrypoint] of [
    ["indoor", indoorIndex, `./game.js?v=${RELEASE_BUILD}`],
    ["medevac", medevacIndex, `/medevac/app.js?v=${RELEASE_BUILD}`],
  ]) {
    const gate = source.indexOf("globalThis.__gunsPrebootReady = (async () =>");
    const settled = source.indexOf("await globalThis.__gunsPrebootReady;");
    const releaseGate = source.indexOf(
      `../render/release/quarantine_gate.js?v=${RELEASE_BUILD}`,
    );
    const appEntry = source.indexOf(entrypoint);
    assert.ok(gate >= 0 && gate < settled && settled < releaseGate && releaseGate < appEntry,
      `${label} must purge an older worker/cache before linking any release module`);
    assert.doesNotMatch(source, /caches\.delete|registration\.unregister/,
      `${label} must retain the working release until its replacement is ready`);
    assert.match(source, /controllerchange[\s\S]*sw\.register\(/);
    assert.match(source,
      /registration\.active,[\s\S]*?registration\.waiting,[\s\S]*?registration\.installing,[\s\S]*?staleWorker/,
      `${label} must inspect stale registrations even before they control a page`);
    assert.match(source,
      new RegExp(`const releaseBuild = new URL\\("\\.\\.\/service-worker\\.js\\?v=${RELEASE_BUILD}"`),
      `${label} must derive its controller comparison from the stamped release URL`);
    assert.doesNotMatch(source,
      /import \{ renderExperienceGate \} from/,
      `${label} cannot use a static import before its preboot await`);
  }
  assert.match(medevacIndex,
    new RegExp(`script\\.src = "/_framework/blazor\\.webassembly\\.js\\?v=${RELEASE_BUILD}"`),
    "Medevac must fetch its Blazor loader only after the worker handoff");
  assert.doesNotMatch(medevacIndex,
    /<script[^>]+src="\/_framework\/blazor\.webassembly\.js/,
    "Medevac must not leave a parser-fetched Blazor loader racing preboot");
  for (const [label, source, fatalCopy] of [
    ["main", await readFile(new URL("../../../index.html", import.meta.url), "utf8"),
      "#fatal-message"],
    ["indoor", indoorIndex, "#fatal-copy"],
    ["medevac", medevacIndex, "#fatal-copy"],
  ]) {
    assert.match(source,
      new RegExp(`catch \\(error\\)[\\s\\S]*?querySelector\\("${fatalCopy}"\\)[\\s\\S]*?classList\\.add\\("visible"\\)`),
      `${label} bootstrap failures must reveal the existing fatal surface`);
  }
});

test("environment lab immutable module keys use the numeric release identity", async () => {
  const [environmentIndex, environmentApp] = await Promise.all([
    readFile(new URL("../../../environment-lab/index.html", import.meta.url), "utf8"),
    readFile(new URL("../../../environment-lab/main.js", import.meta.url), "utf8"),
  ]);
  const environmentRaw = `${environmentIndex}\n${environmentApp}`;
  assert.doesNotMatch(environmentRaw, /\?v=\d+/);
  assert.doesNotMatch(environmentRaw.replaceAll(`?v=${RELEASE_QUERY_TOKEN}`, ""), /\?v=/,
    "only the publish placeholder may occupy v=; semantic keys become falsely immutable");
  const publishedEnvironment = asPublished(environmentRaw);
  assert.match(publishedEnvironment, new RegExp(`\\./main\\.js\\?v=${RELEASE_BUILD}`));
  assert.match(publishedEnvironment, new RegExp(`tactical_clouds\\.js\\?v=${RELEASE_BUILD}`));
});

test("a committed production runtime change cannot silently reuse this build", (context) => {
  const repository = git(["rev-parse", "--show-toplevel"]);
  if (repository.status !== 0) {
    context.skip("release-history guard requires a Git checkout");
    return;
  }

  // During release preparation the bump may still be unstaged or staged. Require every dirty
  // production runtime change to advance the single release identity in the same worktree.
  // Touching index.html also counts while that edit is uncommitted, because the stable
  // placeholder lives there; history below still rejects a committed runtime change that
  // does not introduce a new RELEASE_BUILD.
  const identityPath = "web/wwwroot/render/release/release_identity.js";
  const indexPath = "web/wwwroot/index.html";
  const dirtyStatus = git([
    "status", "--porcelain=v1", "--untracked-files=all", "--", "web/wwwroot",
  ]).stdout.trimEnd();
  const dirtyRuntimePaths = dirtyStatus.split("\n").filter(Boolean).map((line) => {
    const path = line.slice(3);
    return path.includes(" -> ") ? path.split(" -> ").at(-1) : path;
  }).filter((path) => path.startsWith("web/wwwroot/")
    && !path.includes("/tests/")
    && !/\.test\.(?:js|mjs)$/.test(path));
  const dirtyMarker = dirtyRuntimePaths.includes(identityPath)
    || dirtyRuntimePaths.includes(indexPath);
  const dirtyWithoutMarker = dirtyRuntimePaths.filter(
    (path) => path !== identityPath && path !== indexPath,
  );
  assert.ok(dirtyMarker || dirtyWithoutMarker.length === 0,
    `production runtime changed without advancing ${identityPath}: ${dirtyWithoutMarker.join(", ")}`);

  const unstaged = git(["diff", "--quiet", "--", identityPath, indexPath]);
  const staged = git(["diff", "--cached", "--quiet", "--", identityPath, indexPath]);
  if (unstaged.status === 1 || staged.status === 1) return;

  const identityIntroduced = git([
    "log", "-1", "--format=%H",
    `-Sexport const RELEASE_BUILD = "${RELEASE_BUILD}"`,
    "--", identityPath,
  ]).stdout.trim();
  const tokenIntroduced = git([
    "log", "-1", "--format=%H",
    `-Sapp.js?v=${RELEASE_QUERY_TOKEN}`,
    "--", indexPath,
  ]).stdout.trim();
  const introduced = laterCommit(identityIntroduced, tokenIntroduced);
  assert.ok(introduced, `Build ${RELEASE_BUILD} must have an introduction commit`);
  const laterRuntimeChanges = git([
    "log", "--format=%H", `${introduced}..HEAD`, "--", "web/wwwroot",
    ":(exclude)web/wwwroot/render/**/tests/**",
    ":(exclude)web/wwwroot/api/*.test.js",
  ]).stdout.trim();
  assert.equal(
    laterRuntimeChanges,
    "",
    `Build ${RELEASE_BUILD} was reused after production files changed; advance RELEASE_BUILD in ${identityPath}`,
  );
});

test("build-info is bounded, uncached, public metadata", () => {
  const previousRevision = process.env.VERCEL_GIT_COMMIT_SHA;
  const previousDeployment = process.env.VERCEL_DEPLOYMENT_ID;
  process.env.VERCEL_GIT_COMMIT_SHA = "0123456789abcdef0123456789abcdef01234567";
  process.env.VERCEL_DEPLOYMENT_ID = "dpl_release_identity_test";
  try {
    const response = responseRecorder();
    buildInfo({ method: "GET" }, response);
    assert.equal(response.statusCode, 200);
    assert.equal(response.headers.get("cache-control"), "no-store");
    assert.equal(response.headers.get("access-control-allow-origin"), "*");
    assert.deepEqual(JSON.parse(response.body), {
      build: RELEASE_BUILD,
      revision: "0123456789abcdef0123456789abcdef01234567",
      deployment: "dpl_release_identity_test",
    });

    const rejected = responseRecorder();
    buildInfo({ method: "POST" }, rejected);
    assert.equal(rejected.statusCode, 405);
    assert.equal(rejected.headers.get("allow"), "GET");
  } finally {
    if (previousRevision === undefined) delete process.env.VERCEL_GIT_COMMIT_SHA;
    else process.env.VERCEL_GIT_COMMIT_SHA = previousRevision;
    if (previousDeployment === undefined) delete process.env.VERCEL_DEPLOYMENT_ID;
    else process.env.VERCEL_DEPLOYMENT_ID = previousDeployment;
  }
});
