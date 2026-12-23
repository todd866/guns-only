"""python3 -m unittest discover -s tools -p test_private_mail.py"""
import os, shutil, subprocess, sys, tempfile, unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SAMPLE = ROOT / "core/crates/guns-app/tests/inbox"


class PrivateMail(unittest.TestCase):
    def setUp(self):
        self.assets = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.assets)

    def put(self, name, text="[a]\n"):
        path = self.assets / "inbox" / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def passes(self, flag=None, command=None):
        env = {k: v for k, v in os.environ.items() if k != "GUNS_PRIVATE_DAYS"} | ({"GUNS_PRIVATE_DAYS": flag} if flag else {})
        r = subprocess.run(command or [ROOT / "tools/private-mail", self.assets], env=env, capture_output=True, text=True)
        return r.returncode == 0, r.stderr

    def test_no_folder_and_the_sample_pass(self):
        self.assertTrue(self.passes()[0])
        self.put("day-001.txt", (SAMPLE / "day-001.txt").read_text())
        self.assertTrue(self.passes()[0])

    def test_other_days_need_the_flag(self):
        for name in ["day-001.txt", "day-014.txt", "radio-harbor.txt", "radio-far.txt", "tv-office.txt", "props-town.txt", "props-road.txt"]:
            self.put(name)
            self.assertFalse(self.passes()[0])
            self.assertFalse(self.passes("yes")[0])
            self.assertTrue(self.passes("1")[0])
            (self.assets / "inbox" / name).unlink()

    def test_the_answers_never_pass(self):
        for name in ["questions.tsv", "pieces.tsv", "timeline.tsv", "README.md", "old/day-001.txt"]:
            self.put(name)
            self.assertFalse(self.passes("1")[0], name)
            (self.assets / "inbox" / name).unlink()

    def test_both_builds_ask(self):
        """The page and the apps stop before they build anything."""
        self.put("day-014.txt")
        ok, why = self.passes(command=[sys.executable, ROOT / "apps/web/pack.py", self.assets, self.assets / "out", "code", "sound"])
        self.assertFalse(ok)
        self.assertIn("not one of the sample's", why)
        self.assertFalse((self.assets / "out").exists())
        script = (ROOT / "apps/apple/scripts/build-core.sh").read_text()
        self.assertLess(script.index("../tools/private-mail assets"), script.index("cargo build"))


if __name__ == "__main__":
    unittest.main()
