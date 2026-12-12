"""Rehearse the actual filesystem swap against a local copy of a packaged build."""
from activate_flight import activate
from pathlib import Path
import json
import os
import shutil
import sys
import tempfile


def rehearse(package, broken):
    with tempfile.TemporaryDirectory(dir=package.parent) as tmp:
        live = Path(tmp) / "wwwroot"
        (live / "rc").mkdir(parents=True)
        (live / "rc/index.html").write_text("RC")
        (live / "index.html").write_text("previous")
        stage = Path(tmp) / "flight-candidate"
        shutil.copytree(package, stage, copy_function=os.link)

        def get(path):
            target = live / path
            if target.is_dir():
                target /= "index.html"
            if path == "api/build-info":
                build = json.loads(target.read_bytes())["build"]
                return "application/json", json.dumps({
                    "build": "old" if broken == "stale" else build,
                    "revision": None, "deployment": None,
                }).encode()
            if broken == "wasm" and path.endswith(".wasm"):
                return "text/html", b"missing"
            return ("application/wasm" if path.endswith(".wasm") else "text/javascript"), target.read_bytes()

        try:
            activate(live, stage, get)
        except RuntimeError as exc:
            expected = {"wasm": "unexpected bytes for /_framework/GunsOnly.Web.wasm",
                        "stale": "stale build number"}
            if not broken or expected[broken] != str(exc):
                raise
        else:
            assert not broken
        assert (live / "rc/index.html").read_text() == "RC"
        assert ((live if broken else stage) / "index.html").read_text() == "previous"
        assert ((stage if broken else live) / "index.html").read_bytes() == (package / "index.html").read_bytes()


if __name__ == "__main__":
    for broken in (None, "wasm", "stale"):
        rehearse(Path(sys.argv[1]).resolve(), broken)
    print("Activation, RC preservation and automatic rollback passed")
