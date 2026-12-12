"""Installed once on the VPS. Download data only, never run code from a release."""
import fcntl
import json
import os
from pathlib import Path
import re
import shutil
import sys
import urllib.request

sys.path.insert(0, str(Path(__file__).resolve().parent))
from activate_flight import activate, check, unpack

REPO = "todd866/guns-only"
API = "https://api.github.com/repos/" + REPO
PREFIX = "Publish verified flight archive "


def api(path):
    req = urllib.request.Request(API + path, headers={"User-Agent": "guns-only-flight-updater"})
    with urllib.request.urlopen(req, timeout=30) as response:
        return json.load(response)


def release(current, query=api):
    # Anonymous GitHub API quota is shared by the host. Only one call when up to date.
    runs = query("/actions/workflows/verify.yml/runs?branch=main&event=push&per_page=1")["workflow_runs"]
    if not runs:
        return None
    run = runs[0]
    sha = run["head_sha"]
    build = 10000 + int(run["run_number"])
    if run["conclusion"] != "success" or build <= current:
        return None
    check(run["head_branch"] == "main" and run["event"] == "push"
          and run["head_repository"]["full_name"] == REPO
          and run["path"] == ".github/workflows/verify.yml"
          and re.fullmatch("[0-9a-f]{40}", sha), "unexpected release source")
    jobs = query(f"/actions/runs/{int(run['id'])}/jobs?filter=latest")["jobs"]
    hashes = [job["name"][len(PREFIX):] for job in jobs
              if job["name"].startswith(PREFIX) and job["conclusion"] == "success"]
    if not hashes:  # Successful run before deployment was enabled.
        return None
    check(len(hashes) == 1 and re.fullmatch("[0-9a-f]{64}", hashes[0]), "ambiguous archive identity")
    tag = f"flight-{sha}-{int(run['run_attempt'])}"
    return sha, build, hashes[0], f"https://github.com/{REPO}/releases/download/{tag}/flight.tar.gz"


def install(site, incoming, expected, query=api, switch=activate):
    sha, build, digest, _ = expected
    live = site / "wwwroot"
    stage = unpack(incoming, digest, site)
    identity = stage.stat().st_ino
    try:
        info = json.loads((stage / "flight-build.json").read_bytes())
        check(info["revision"] == sha and int(info["build"]) == build, "mixed flight release")
        check((stage / "api/build-info").read_bytes() == (stage / "flight-build.json").read_bytes(),
              "inconsistent metadata")
        check(query("/commits/main")["sha"] == sha, "main advanced during download")
        switch(live, stage)
    except BaseException:
        # Never discard the prior site if the switch or rollback was interrupted.
        if stage.stat().st_ino == identity:
            shutil.rmtree(stage)
        raise
    # Retain the original migration backup and the immediately preceding managed build.
    # Only prune a directory which this updater explicitly marked as a backup.
    if (stage / "flight-build.json").is_file():
        marker = site / ".flight-previous"
        previous = marker.read_text().strip() if marker.is_file() else ""
        tmp = site / ".flight-previous.new"
        tmp.write_text(stage.name)
        tmp.replace(marker)
        if re.fullmatch(r"flight-[a-zA-Z0-9_-]{8}", previous) and previous != stage.name:
            older = site / previous
            if older.is_dir() and not older.is_symlink() and (older / "flight-build.json").is_file():
                shutil.rmtree(older)


def main():
    site = Path("/srv/sites/guns-only")
    live = site / "wwwroot"
    check(os.uname().nodename.split(".")[0] == "md3-sin1", "unexpected host")
    check((live / "rc/index.html").is_file(), "missing RC installation")
    with (site / ".flight-update.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        meta = live / "flight-build.json"
        current = int(json.loads(meta.read_bytes())["build"]) if meta.is_file() else 0
        expected = release(current)
        if expected is None:
            return
        check(shutil.disk_usage(site).free > 4 * 1024**3, "insufficient disk space")
        print("Fetching verified build", expected[1], expected[0], flush=True)
        with urllib.request.urlopen(expected[3], timeout=90) as incoming:
            install(site, incoming, expected)


if __name__ == "__main__":
    main()
