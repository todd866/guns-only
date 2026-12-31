"""Read-only check for one Guns Only app on the paired Apple TV."""
import argparse
import json
import subprocess

BUNDLE = "com.gunsonly.tv"
NAME = "Guns Only"


def check_package(info):
    if "AppleTVOS" in info.get("CFBundleSupportedPlatforms", []):
        if (info.get("CFBundleIdentifier"), info.get("CFBundleDisplayName")) != (BUNDLE, NAME):
            raise ValueError(f"Physical TV packages must use {NAME} ({BUNDLE})")


def check_installed(report):
    result = report["result"]
    if report["info"]["outcome"] != "success" or result["removableAppsIncluded"] is not True:
        raise ValueError("Incomplete device application inventory")
    games = []
    for app in result["apps"]:
        bundle, name = app["bundleIdentifier"], app["name"]
        if bundle == BUNDLE or bundle.startswith(BUNDLE + ".") or name.casefold().startswith(NAME.casefold()):
            games.append((bundle, name))
    if games != [(BUNDLE, NAME)]:
        raise ValueError(f"Expected one {NAME} ({BUNDLE}), found {games}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("device")
    args = parser.parse_args()
    try:
        report = subprocess.run(
            ["xcrun", "devicectl", "device", "info", "apps", "--device", args.device,
             "--include-default-apps", "--include-removable-apps", "--json-output", "-", "--timeout", "10"],
            capture_output=True, check=True, timeout=15)
        check_installed(json.loads(report.stdout))
    except (subprocess.SubprocessError, OSError, json.JSONDecodeError, KeyError, TypeError, AttributeError):
        parser.exit(1, "Could not verify the Apple TV application inventory\n")
    except ValueError as error:
        parser.exit(1, f"{error}\n")
    print(f"One installed {NAME} app ({BUNDLE})")
