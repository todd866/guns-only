# Flight site and release checks

## What failed on 12 December 2026

| Address | Observed response |
| --- | --- |
| [guns-only.com](https://guns-only.com/?audioQa=silent) | Vercel returned 404 DEPLOYMENT_NOT_FOUND at the root, Cobra and RC. |
| [guns-only.cohort.md](https://guns-only.cohort.md/?audioQa=silent) | The main page contained the literal release placeholder. The Blazor loader under /_framework returned HTTP 404. The main page reported a startup error and Cobra stayed on its loading screen. |

The address records for the apex returned 216.198.79.65 and 64.29.17.1 at the time of the check. The fleet inventory from 30 November places Caddy and guns-only-web.service on md3-vps, with a document root at `/srv/sites/guns-only/wwwroot`. That inventory could be stale. The live filesystem, service and proxy configuration still need inspection. Both the static release and domain routing matter for recovery.

## Play the local candidate

From the repository root, `bin/preview-web` publishes the simulator, prints a loopback URL and serves in the foreground without opening a browser. It leaves other listeners running. The default URL is [the aircraft picker](http://127.0.0.1:8877/?audioQa=silent). Follow the printed port if it changes. Stop with Ctrl+C. For Cobra, choose AH-1G and Free flight, or visit [the pad start](http://127.0.0.1:8877/cobra-lab/?flight=free&audioQa=silent).

| Action | Keyboard defaults | Standard controller |
| --- | --- | --- |
| Navigate and confirm | Tab or Shift+Tab, Enter | D-pad or left stick, A |
| Pause or resume | Esc | Start |
| Reference in F-22 or Cobra | H | Select |
| Pitch and roll | Arrows | Left stick |
| Throttle or collective | W / S | RT / LT |
| Rudder or pedals | A / D | LB / RB |
| Cobra fine control | Hold Shift | Hold L3 |
| Guided flare | Tap down arrow | Pull left stick back |

For the landing challenge the instructor maintains approach and braking. Release pitch before the green band and pull once on FLARE. A score requires a measured flare, survivable contact and a physical full stop. Fly manual stages the existing Short final exercise with no instructor. On the pad, lift the skids 3–30 ft above terrain and hold within one knot drift and ±50 ft/min. The white dot shows drift. The square points to the pad. After lifting at least 3 ft and settling on the skids, pause and choose **Log landing**. A touchdown within 1 m of pad centre earns 100 points. Each full 10 cm farther costs one point. Retry starts a new flight.

## Local checks on 12 December

The local package (build 448, manifest ID `6a90ed0c24960aba54d0`) linked 294 module URLs and verified 614 manifest assets. The published WebAssembly smoke test drove the simulator with keyboard and synthetic gamepad inputs. Both lifted the helicopter to 8.0 ft and recorded one stable landing 1.54 m from centre for 95/100. Both completed the guided jet approach at 0 kt with 83/100. The instructor controlled the approach and braking. These results cover neither an unassisted approach nor physical hardware.

The picker waits for neutral controls after reconnecting or returning to the window. Pause and resume also require a fresh press. The helicopter and water bomber retain disconnect protection when the pilot resumes with the stick centred. The menu regression tests exercise these cases without a display.

Run the focused input checks with `node --test web/wwwroot/render/input/tests/flight_menu.test.mjs web/wwwroot/render/input/tests/shell_menu_pad.test.mjs`. Before release, check the physical controller through aircraft selection, Free flight, pause, restart, disconnect, reconnect and return. The browser test launched the jet challenge in build 447. In build 448 a keyboard flight from Camp Ember recorded 3.3 m and 77/100. Tab and Enter logged the landing and Retry reset the counter and collective. The [artwork and hover display preview](../evidence/flight-deck/flight-preview.jpg) illustrates the components separately.

## Prepare the server files

1. Use the normal release process to assign a fresh build before promotion. The local development package keeps the repository's current number. Reusing a public build number can leave installed clients with an older cached shell.
2. Run `CHECK=1 bin/build-flight-core` when changing the control law. Rust builds the embedded stick, lever, hover and landing rules. Lean proves bounds and ordering on the integer model and emits 387 comparison vectors for the compiled Wasm. The browser supplies the recovery gate and quantises the measurements. This checks agreement on those cases, without proving the compiler or the full simulator. The compiled artifact is checked in. Regular web builds need no Rust or Lean installation.
3. Run `bin/package-flight` from a checkout with hydrated terrain, .NET 8, Node 24 and Python 3. It stages a fresh directory, validates the runtime hashes, links the three static browser module graphs, regenerates the offline manifest and verifies the terrain pages. The final smoke runs the published WebAssembly simulator for both input paths. It prints the verified static root only on success. This command has no remote effects.
4. For an approved release, inspect the running service, Caddy routes and current document root first. Preserve the previous root for rollback. Stage only the verified **wwwroot** as a sibling release. Keep RC separately mounted at /rc/ and preserve telemetry and other API routes. Packaging excludes the independently released RC tree and moves the Vercel function sources outside the static root. The static /api/build-info response identifies the flight build. It does not implement reporting or multiplayer services.
5. Test the candidate origin before directing traffic there. Confirm /api/build-info returns the intended build, /_framework/blazor.webassembly.js returns JavaScript, /_framework/blazor.boot.json lists GunsOnly.Web.wasm and runtime Wasm files return application/wasm. Missing files must return 404. Check both hostnames and certificates. Keep HTML, the service worker and build metadata revalidating.
6. Check a new client and an existing service-worker client with `?audioQa=silent`. Verify aircraft selection, the landing challenge through full stop, Cobra free flight, pause, retry, return and the independent RC route. Restore the previous root and routing if startup or existing services regress.

## VPS cutover

Run `bin/deploy-flight-vps` for read-only service and filesystem checks. Confirm the document root is a regular directory, RC is static, telemetry writes outside the root and the server reads the root by path on each request. Check that no other per-site data needs migrating. The host needs rsync, Python 3.9 or later, Linux renameat2 and enough space for a sibling release plus the RC copy.

After inspection, `bin/deploy-flight-vps --activate` packages a clean checkout, uploads the new directory, checks manifest hashes, preserves RC and exchanges directories atomically. It tests public HTTPS responses on guns-only.cohort.md against the release and swaps back on failed checks. The previous directory remains at the printed stage path. No DNS, proxy or service changes are included. A successful origin check is required before changing the apex records.

Run `python3 -B tools/release/test_activate_flight.py /path/to/published/wwwroot` to rehearse locally. Build 448 passed both the happy path and a simulated HTML response for the WebAssembly file, including preservation of a separate RC fixture. The remote host has not been inspected over SSH or updated.
