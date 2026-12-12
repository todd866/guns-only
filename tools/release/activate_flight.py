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
import tarfile
import tempfile
import signal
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
    req = urllib.request.Request("https://guns-only.cohort.md/" + path,
                                 headers={"Cache-Control": "no-cache", "Accept-Encoding": "identity"})
    with urllib.request.urlopen(req, timeout=15) as r:
        check(r.status == 200, path)
        return r.headers.get_content_type(), r.read()


def verify(root, get):
    for path in ("", "cobra-lab/", "okanagan/", "_framework/blazor.boot.json",
                 "_framework/blazor.webassembly.js", "_framework/GunsOnly.Web.wasm",
                 "render/cobra/flight_core.js", "render/release/release_identity.js",
                 "service-worker.js", "flight-build.json"):
        mime, data = get(path)
        # /api/build-info is independent of the flight release on this host.
        if path == "flight-build.json":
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
    # Keep the independent lab routes observed on md3-sin1.
    for name in ("asset-lab", "effects-lab", "environment-lab", "shader-gate", "lib", "present"):
        source = live / name
        if source.is_dir() and not (candidate / name).exists():
            check(not source.is_symlink() and not source.is_mount(), str(source))
            shutil.copytree(source, candidate / name, symlinks=True)
    rc = live / "rc"
    if rc.is_symlink():
        (candidate / "rc").symlink_to(os.readlink(rc))
    elif rc.is_dir():
        check(not rc.is_mount(), "RC is a mount point, inspect before cutover")
        shutil.copytree(rc, candidate / "rc", symlinks=True)
    old_rc = get("rc/")[1] if rc.is_dir() else None
    print("Checking the published game. Rollback directory:", candidate, flush=True)
    exchange(live, candidate)
    try:
        verify(live, get)
        if old_rc is not None:
            check(get("rc/")[1] == old_rc, "RC changed during cutover")
    except BaseException:
        exchange(live, candidate)
        print("Previous root restored.", flush=True)
        raise
    print("Live", info, "previous root retained at", candidate)


def unpack(stream, expected, site):
    # Verify the entire transfer before extraction. Never accept links or devices.
    with tempfile.TemporaryFile(dir=site) as archive:
        while chunk := stream.read(1024 * 1024):
            check(archive.tell() + len(chunk) <= 768 * 1024**2, "oversized flight archive")
            archive.write(chunk)
        archive.seek(0)
        check(hashlib.file_digest(archive, "sha256").hexdigest() == expected, "incomplete upload")
        archive.seek(0)
        stage = Path(tempfile.mkdtemp(prefix="flight-", dir=site))
        try:
            with tarfile.open(fileobj=archive, mode="r:gz") as tar:
                total = 0
                for count, entry in enumerate(tar):
                    total += entry.size
                    check(count < 10000 and total <= 1536 * 1024**2, "archive limits exceeded")
                    check(entry.isfile() and not Path(entry.name).is_absolute()
                          and ".." not in Path(entry.name).parts, "invalid archive entry")
                    dest = stage / entry.name
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    with tar.extractfile(entry) as src, dest.open("xb") as out:
                        shutil.copyfileobj(src, out)
            stage.chmod(0o755)
            return stage
        except BaseException:
            shutil.rmtree(stage)
            raise


if __name__ == "__main__":
    site = Path("/srv/sites/guns-only")
    live = site / "wwwroot"
    os.umask(0o022)
    check(os.uname().nodename.split(".")[0] == "md3-sin1", "unexpected host")
    check((live / "rc/index.html").is_file(), "expected RC site")
    check(shutil.disk_usage(site).free > 3 * 1024**3, "insufficient disk space")
    with open("/run/lock/guns-only-flight.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        for unit in ("guns-only-web", "caddy"):
            subprocess.run(["systemctl", "is-active", unit], check=True)
        stage = unpack(sys.stdin.buffer, sys.argv[1], site)
        print("Upload verified. Checking manifest and preserving RC.")
        signal.signal(signal.SIGHUP, signal.SIG_IGN)
        activate(live, stage)
