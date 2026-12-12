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

For the landing challenge the instructor maintains approach and braking. Release pitch before the green band and pull once on FLARE. A score requires a measured flare, survivable contact and a physical full stop. Fly manual stages the existing Short final exercise with no instructor. On the pad, lift the skids 3–30 ft above terrain and hold within one knot drift and ±50 ft/min. The white dot shows drift. The square points to the pad. Pause shows the best hold and landings this flight.

## Local checks on 12 December

The second local package (build 447, manifest ID `c8cdce6613fb27f01877`) linked 294 module URLs and verified 614 manifest assets. The published WebAssembly smoke test drove the simulator with keyboard and synthetic gamepad inputs. Both lifted the helicopter to 8.0 ft and recorded one stable landing. Both completed the guided jet approach at 0 kt with 83/100. The instructor controlled the approach and braking. These results cover neither an unassisted approach nor physical hardware.

The picker waits for neutral controls after reconnecting or returning to the window. Pause and resume also require a fresh press. The helicopter and water bomber retain disconnect protection when the pilot resumes with the stick centred. The menu regression tests exercise these cases without a display.

Run the focused input checks with `node --test web/wwwroot/render/input/tests/flight_menu.test.mjs web/wwwroot/render/input/tests/shell_menu_pad.test.mjs`. Before release, check the physical controller through aircraft selection, Free flight, pause, restart, disconnect, reconnect and return. The local browser could not start during this verification. The [artwork and hover display preview](../evidence/flight-deck/flight-preview.jpg) illustrates the components separately.

## Prepare the server files

1. Use the normal release process to assign a fresh build before promotion. The local development package keeps the repository's current number. Reusing a public build number can leave installed clients with an older cached shell.
2. Run `CHECK=1 bin/build-flight-core` when changing the control law. Rust builds the embedded Cobra stick and lever module. Lean checks the integer model and emits 180 comparison vectors for the compiled Wasm. The compiled artifact is checked in. Regular web builds need no Rust or Lean installation.
3. Run `bin/package-flight` from a checkout with hydrated terrain, .NET 8, Node 24 and Python 3. It stages a fresh directory, validates the runtime hashes, links the three static browser module graphs, regenerates the offline manifest and verifies the terrain pages. The final smoke runs the published WebAssembly simulator for both input paths. It prints the verified static root only on success. This command has no remote effects.
4. For an approved release, inspect the running service, Caddy routes and current document root first. Preserve the previous root for rollback. Stage only the verified **wwwroot** as a sibling release. Keep RC separately mounted at /rc/ and preserve telemetry and other API routes. Packaging excludes the independently released RC tree and moves the Vercel function sources outside the static root. The static /api/build-info response identifies the flight build. It does not implement reporting or multiplayer services.
5. Test the candidate origin before directing traffic there. Confirm /api/build-info returns the intended build, /_framework/blazor.webassembly.js returns JavaScript, /_framework/blazor.boot.json lists GunsOnly.Web.wasm and runtime Wasm files return application/wasm. Missing files must return 404. Check both hostnames and certificates. Keep HTML, the service worker and build metadata revalidating.
6. Check a new client and an existing service-worker client with `?audioQa=silent`. Verify aircraft selection, the landing challenge through full stop, Cobra free flight, pause, retry, return and the independent RC route. Restore the previous root and routing if startup or existing services regress.
