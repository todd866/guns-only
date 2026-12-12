import io
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from pull_flight import REPO, PREFIX, release, install
from upload_flight import pack


class Pipeline(unittest.TestCase):
    def setUp(self):
        self.sha = "c" * 40
        self.run = dict(head_sha=self.sha, head_branch="main", head_repository={"full_name": REPO},
                        event="push", path=".github/workflows/verify.yml", conclusion="success",
                        id=19, run_attempt=2, run_number=91)
        self.job = dict(name=PREFIX + "b" * 64, conclusion="success")

    def query(self, path):
        if path.startswith("/actions/workflows/"):
            return {"workflow_runs": [self.run]}
        self.assertEqual(path, "/actions/runs/19/jobs?filter=latest")
        return {"jobs": [self.job]}

    def test_promotion(self):
        sha, build, digest, url = release(448, self.query)
        self.assertEqual((sha, build, digest), (self.sha, 10091, "b" * 64))
        self.assertTrue(url.endswith("/flight-" + sha + "-2/flight.tar.gz"))
        self.assertIsNone(release(build, self.query))
        self.assertIsNone(release(build + 1, self.query))

    def test_failed_or_unpublished(self):
        self.job["conclusion"] = "failure"
        self.assertIsNone(release(0, self.query))
        self.job["conclusion"] = "success"
        for conclusion in ("cancelled", None, "failure"):
            self.run["conclusion"] = conclusion
            self.assertIsNone(release(0, self.query))

    def test_untrusted(self):
        for field, value in [("event", "pull_request"), ("head_branch", "other"),
                             ("head_repository", {"full_name": "fork/repo"}), ("head_sha", "short")]:
            old = self.run[field]
            self.run[field] = value
            with self.assertRaises(RuntimeError):
                release(0, self.query)
            self.run[field] = old
        self.job["name"] = PREFIX + "bad"
        with self.assertRaises(RuntimeError):
            release(0, self.query)

    def test_switch_and_cleanup(self):
        with tempfile.TemporaryDirectory() as folder:
            site = Path(folder)
            root = site / "package"
            for name in ("api", "_framework"):
                (root / name).mkdir(parents=True)
            (root / "_framework/blazor.boot.json").write_text("{}")
            meta = json.dumps(dict(build="10091", revision=self.sha))
            for name in ("api/build-info", "flight-build.json"):
                (root / name).write_text(meta)
            archive = site / "release.gz"
            pack(root, archive)
            data = archive.read_bytes()
            expected = (self.sha, 10091, hashlib.sha256(data).hexdigest(), "")
            switches = []
            def switch(live, stage):
                switches.append((live, stage))
            for raw, head, version in [(data[:-5], self.sha, 10091), (data, "new", 10091),
                                       (data, self.sha, 10090)]:
                with self.assertRaises(RuntimeError):
                    install(site, io.BytesIO(raw), (self.sha, version, expected[2], ""),
                            lambda _: {"sha": head}, switch)
                self.assertEqual(list(site.glob("flight-*")), [])
            self.assertEqual(switches, [])
            install(site, io.BytesIO(data), expected, lambda _: {"sha": self.sha}, switch)
            self.assertEqual(len(switches), 1)


if __name__ == "__main__":
    unittest.main()
