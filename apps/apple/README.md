# Apple apps (Mac, Apple TV and iPhone)

Thin Swift shells around one Rust engine (`core/crates/guns-ffi`, with its C interface in `core/crates/guns-ffi/include/guns.h`). Everything shared — sound, gamepad rumble, controller input and settings — lives in `Shared/`. Each platform adds only its window, clock and platform controls:

- `macOS/` — **Guns Only Mac** (`com.gunsonly.mac`), keyboard, controllers and full screen.
- `tvOS/` — **Guns Only TV** (`com.gunsonly.tv`), Siri Remote and controllers.
- `iOS/` — **Guns Only iPhone** (`com.gunsonly.ios`), iPhone only, iOS 18+, landscape both ways, multi-touch, CoreMotion tilt and gamepads (including 8BitDo).

These are development builds. See the [free release plan](../../docs/game/apple-release.md) before setting up distribution.

Check a built app against the source tree with `python3 apps/apple/scripts/check-package.py "PATH/Guns Only.app" com.gunsonly.tv` from the repository root. Supply the intended bundle identifier for each platform. Add `--signed` for an Apple Distribution export. This checks the executable, identifier, packaged asset hashes, credits and privacy declarations. Mac and Apple TV packages must also declare matching Mine Link services and explain local network access. A local signature check does not establish store acceptance.

Physical Apple TV packages must use Guns Only and `com.gunsonly.tv`. Keep separate trial identities on simulators. After an approved install, run `python3 apps/apple/scripts/tv_identity.py "DEVICE"` with the paired TV name or identifier. This reads the installed app list and flags missing or additional game entries. It cannot identify the installed revision, confirm Home Screen placement or remove apps.

## Prerequisites on a Mac

The TV frame cache records a short source revision and the clock source on
each sample. Run `python3 apps/apple/scripts/tv-frames.py --device "DEVICE"`
after a play session, or pass `--log FILE` for a saved log. The route lists
sampled views in order with their pane counts. Short visits can be missed.
For two-player Free Drive and rally on a 50 Hz device, the summary counts
windows at 50 FPS with no late frames or missed slots across scene scales,
separately for each activity. The scale breakdown separates thermal states
when the cache includes them. A state describes the sample at logging time.
Hill shadow swaps list the draw and drawable wait on the swap frame. A swap
alone cannot establish the cause of a gap. The numbered
exceptions count from the first complete frame sample in the session, including
other activities. They are sample positions, not elapsed seconds.
A shared tug uses one view. These samples do not prove who held a controller.
Scripted simulator journeys use a fixed game clock and report no performance
numbers. A cached session identifies the build that wrote it, which may have
since been replaced. An unknown or dirty revision cannot certify a clean build.

Install Xcode and Rust (`https://rustup.rs`), then add the Rust targets you need:

```bash
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
# For Mac and Apple TV as well:
rustup target add aarch64-apple-darwin aarch64-apple-tvos aarch64-apple-tvos-sim
```

`apps/apple/scripts/build-core.sh` runs as an Xcode build phase and invokes `cargo build --locked --release -p guns-ffi --lib` for the active `PLATFORM_NAME` (`iphoneos`, `iphonesimulator`, `appletvos`, `appletvsimulator`, or `macosx`).

## Build and put it on an iPhone

1. Open `apps/apple/GunsOnly.xcodeproj` in Xcode.
2. Select the **Guns Only iPhone** scheme and your connected iPhone as the run destination.
3. In **Signing & Capabilities** for the **Guns Only iPhone** target, select your personal or developer Team. Automatic signing is already enabled and no team ID is kept in the project file.
4. Build and run (`Cmd+R`). On a personal team, trust the signing certificate once on the iPhone under **Settings → General → VPN & Device Management**.

From the command line (unsigned device build check):

```bash
xcodebuild -project apps/apple/GunsOnly.xcodeproj -scheme "Guns Only iPhone" \
  -configuration Release -sdk iphoneos -destination "generic/platform=iOS" \
  CODE_SIGNING_ALLOWED=NO build
```

## Build and fly in the iOS Simulator

```bash
xcodebuild -project apps/apple/GunsOnly.xcodeproj -scheme "Guns Only iPhone" \
  -configuration Release -sdk iphonesimulator -destination "generic/platform=iOS Simulator" \
  -derivedDataPath build build

apps/apple/scripts/fly-in-simulator.sh \
  "build/Build/Products/Release-iphonesimulator/Guns Only.app" out/iphone
```

Pass a specific runtime and device if you want a particular screen size (for example `iOS-18-5 "iPhone 16 Pro"`).

## Icons

`apps/apple/scripts/make-art.py` draws the icons for all three targets from the same artwork:

```bash
uv run --with pillow apps/apple/scripts/make-art.py
```

## App size

`core/assets` is copied whole into the app bundle and accounts for almost all of its size:

| Part | Size |
|---|---|
| `core/assets/world` | 51.5 MB |
| `core/assets/models` | 22.0 MB |
| `core/assets/sound` | 2.9 MB |
| `core/assets/scenery` | 2.5 MB |
| **Assets total** | **78.9 MB** |

Add the stripped `arm64` release executable (linked Swift shell + `libguns.a`, typically 5–10 MB; not yet measured on Xcode) and the 41 KB icon catalog, so the installed iPhone app will be roughly **85–90 MB**. Measure the exact `.app` size on a Mac after the first Release build with `du -sh`.

## Updating a paired development phone

The iPhone starts on the same flight line as the web page. The local WebKit scene, its models and its textures are packed by the build phase. No web server is required. Fly and Storm Wings open the Metal simulator. The development build keeps its version note in Files under On My iPhone → Guns Only.

For an authorised update of an existing development installation, set `GUNS_DEVICE`, `GUNS_BUNDLE` and `DEVELOPMENT_TEAM` locally, then use `apps/apple/scripts/update-phone.sh`. It reads the installed version, increments its build number, checks the signed app, checks that the phone still has the previous build, installs in place and verifies the resulting version. It never uninstalls the existing app or opens it on the phone.
