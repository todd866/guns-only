"""Apple TV package and device inventory checks, without a paired device."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "apps/apple/scripts"))
from tv_identity import BUNDLE, NAME, check_installed, check_package


def inventory(*games):
    apps = [{"bundleIdentifier": bundle, "name": name} for bundle, name in games]
    return {"info": {"outcome": "success"}, "result": {"removableAppsIncluded": True, "apps": apps}}


class TVIdentity(unittest.TestCase):
    def test_trial_is_simulator_only(self):
        info = {"CFBundleSupportedPlatforms": ["AppleTVSimulator"],
                "CFBundleIdentifier": BUNDLE + ".minelink", "CFBundleDisplayName": NAME}
        check_package(info)
        info["CFBundleSupportedPlatforms"] = ["AppleTVOS"]
        with self.assertRaises(ValueError):
            check_package(info)
        info["CFBundleIdentifier"] = BUNDLE
        check_package(info)
        info["CFBundleDisplayName"] = NAME + " Trial"
        with self.assertRaises(ValueError):
            check_package(info)

    def test_only_main_app(self):
        main = (BUNDLE, NAME)
        check_installed(inventory(main, ("example.other", "Other")))
        for extra in [main, (BUNDLE + ".minelink", "Mine Link"), ("example.test", NAME + " Trial")]:
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                check_installed(inventory(main, extra))
        with self.assertRaises(ValueError):
            check_installed(inventory())

    def test_partial_inventory(self):
        report = inventory((BUNDLE, NAME))
        report["result"]["removableAppsIncluded"] = False
        with self.assertRaises(ValueError):
            check_installed(report)
