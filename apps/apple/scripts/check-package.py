#!/usr/bin/env python3
"""Read-only comparison of an Apple build with the checked-out game."""
import argparse
import hashlib
import plistlib
import subprocess
from pathlib import Path

from tv_identity import check_package

ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / "core/assets"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check_discovery(info):
    # Different mine geometry revisions use different Bonjour names. An old
    # package can still match every asset hash while being invisible to its peer.
    apple = ROOT / "apps/apple"
    services = []
    for platform in ("macOS", "tvOS"):
        source = plistlib.loads((apple / platform / "Info.plist").read_bytes())
        services.append(set(source.get("NSBonjourServices", [])))
    mac, tv = services
    if not mac or mac != tv:
        raise ValueError(f"Mine Link discovery differs between Mac {sorted(mac)} and TV {sorted(tv)}")
    actual = set(info.get("NSBonjourServices", []))
    if actual != tv:
        raise ValueError(f"Expected Bonjour services {sorted(tv)}, found {sorted(actual)}")
    if not info.get("NSLocalNetworkUsageDescription", "").strip():
        raise ValueError("Missing local network permission explanation")


def check(app, bundle_id, signed):
    contents = app / "Contents"
    mac = contents.is_dir()
    base = contents if mac else app
    resources = base / "Resources" if mac else base
    info = plistlib.loads((base / "Info.plist").read_bytes())
    check_package(info)
    if info["CFBundleIdentifier"] != bundle_id:
        raise ValueError(f"Expected {bundle_id}, found {info['CFBundleIdentifier']}")
    if mac or {"AppleTVOS", "AppleTVSimulator"}.intersection(info.get("CFBundleSupportedPlatforms", [])):
        check_discovery(info)
    binary = (base / "MacOS" if mac else base) / info["CFBundleExecutable"]
    if not binary.is_file() or not binary.stat().st_size:
        raise ValueError("No game executable")
    privacy = plistlib.loads((resources / "PrivacyInfo.xcprivacy").read_bytes())
    if privacy.get("NSPrivacyTracking") is not False or privacy.get("NSPrivacyCollectedDataTypes") != []:
        raise ValueError("Review changed privacy declarations before release")
    package = resources / "assets"
    subprocess.run(["python3", str(ROOT / "tools/private-mail"), str(package)], check=True)
    paths = subprocess.check_output(["git", "ls-files", "-z", "--", "core/assets"], cwd=ROOT)
    files = {Path(name).relative_to("core/assets") for name in paths.decode().split("\0") if name}
    required = {"world/ATTRIBUTION.md", "sky/ATTRIBUTION.md", "sound/SOURCES.md"}
    if not {Path(name) for name in required} <= files:
        raise ValueError("The source checkout is missing asset credits")
    actual = {p.relative_to(package) for p in package.rglob("*") if p.is_file()}
    if files != actual:
        raise ValueError(f"Missing {sorted(files - actual)}, unexpected {sorted(actual - files)}")
    for path in sorted(files):
        if digest(package / path) != digest(ASSETS / path):
            raise ValueError(f"Packaged file differs from the checkout: {path}")
    if signed:
        subprocess.run(["codesign", "--verify", "--deep", "--strict", str(app)], check=True)
        signature = subprocess.check_output(["codesign", "-dv", str(app)], stderr=subprocess.STDOUT)
        if b"Authority=Apple Distribution:" not in signature:
            raise ValueError("Expected an Apple Distribution signature on the exported app")
    print(bundle_id, info["CFBundleShortVersionString"], info["CFBundleVersion"],
          len(files), "matching files including credits", "distribution signature checked" if signed else "signature unchecked")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app", type=Path)
    parser.add_argument("bundle_id")
    parser.add_argument("--signed", action="store_true")
    args = parser.parse_args()
    check(args.app, args.bundle_id, args.signed)
