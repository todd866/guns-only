"""Activate a verified sibling release without modifying Caddy, DNS or systemd."""
import ctypes
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import urllib.request


def exchange(a, b):
    libc = ctypes.CDLL(None, use_errno=True)
    if sys.platform == "darwin":  # local rehearsal
        result = libc.renamex_np(bytes(a), bytes(b), 2)
    else:
        result = libc.renameat2(-100, bytes(a), -100, bytes(b), 2)
    if result:
        raise OSError(ctypes.get_errno(), "atomic directory exchange failed")


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def fetch(path):
    with urllib.request.urlopen("https://guns-only.cohort.md/" + path, timeout=12) as r:
        check(r.status == 200, path)
        return r.headers.get_content_type(), r.read()


def verify(root, get):
    for path in ("", "cobra-lab/", "okanagan/", "_framework/blazor.boot.json",
                 "_framework/blazor.webassembly.js", "_framework/GunsOnly.Web.wasm",
                 "render/cobra/flight_core.js", "service-worker.js", "api/build-info"):
        mime, data = get(path)
        # The VPS may synthesize this JSON. Compare identity, ignoring whitespace
        # and allowing omitted provenance, just as the client does.
        if path == "api/build-info":
            expected = json.loads((root / path).read_bytes())
            actual = json.loads(data)
            check(str(actual.get("build")) == expected["build"], "stale build number")
            for field in ("revision", "deployment"):
                if actual.get(field) and expected.get(field):
                    check(actual[field] == expected[field], "wrong " + field)
            continue
        check(data == (root / (path if path and not path.endswith("/") else path + "index.html")).read_bytes(),
              "unexpected bytes for /" + path)
        if path.endswith(".wasm"):
            check(mime == "application/wasm", mime)
        if path.endswith(".js"):
            check("javascript" in mime, mime)


def activate(live, candidate, get=fetch):
    for folder in (live, candidate):
        check(folder.is_dir() and not folder.is_symlink() and not folder.is_mount(), str(folder))
    check(live.parent == candidate.parent and live != candidate, "expected separate sibling directories")
    check(not (candidate / "rc").exists(), "RC must be released independently")
    check((live / "index.html").is_file(), "unrecognised live tree")
    info = json.loads((candidate / "api/build-info").read_bytes())
    manifest = (candidate / "offline-manifest.json").read_bytes()
    check(info["deployment"] == hashlib.sha256(manifest).hexdigest()[:20], "manifest mismatch")
    for item in json.loads(manifest)["assets"]:
        path = candidate / item["url"].split("?")[0].lstrip("/")
        check(path.resolve().is_relative_to(candidate.resolve()), "unexpected asset path")
        check(hashlib.sha256(path.read_bytes()).hexdigest() == item["sha256"], str(path))
    rc = live / "rc"
    if rc.is_symlink():
        (candidate / "rc").symlink_to(os.readlink(rc))
    elif rc.is_dir():
        check(not rc.is_mount(), "RC is a mount point, inspect before cutover")
        shutil.copytree(rc, candidate / "rc", symlinks=True)
    old_rc = get("rc/")[1] if rc.is_dir() else None
    exchange(live, candidate)
    try:
        verify(live, get)
        if old_rc is not None:
            check(get("rc/")[1] == old_rc, "RC changed during cutover")
    except BaseException:
        exchange(live, candidate)
        raise
    print("Live", info, "previous root retained at", candidate)


if __name__ == "__main__":
    site = Path("/srv/sites/guns-only")
    stage = sys.argv[1]
    check(stage.startswith("flight-") and Path(stage).name == stage, "invalid stage")
    with (site / ".flight.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for unit in ("guns-only-web", "caddy"):
            subprocess.run(["systemctl", "is-active", unit], check=True)
        activate(site / "wwwroot", site / stage)
