"""Build a data-only archive locally. Send it in one authenticated SSH session."""
from pathlib import Path
import gzip
import hashlib
import json
import os
import shlex
import subprocess
import sys
import tarfile
import tempfile


def digest(path):
    with path.open('rb') as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def pack(root, archive):
    info = json.loads((root / "flight-build.json").read_bytes())
    if (root / 'rc').exists() or not (root / '_framework/blazor.boot.json').is_file():
        raise ValueError("Expected a published flight-only root")
    print("Packing flight release", info, flush=True)
    with tempfile.TemporaryDirectory(dir=archive.parent) as folder, (Path(folder) / "release").open("wb") as tmp:
        with gzip.GzipFile(filename="", fileobj=tmp, mode='wb', mtime=0, compresslevel=2) as zipped:
            with tarfile.open(fileobj=zipped, mode='w|') as tar:
                for path in sorted(root.rglob('*')):
                    if path.is_symlink():
                        raise ValueError(path)
                    if path.is_file():
                        member = tarfile.TarInfo(path.relative_to(root).as_posix())
                        member.size = path.stat().st_size
                        with path.open('rb') as f:
                            tar.addfile(member, f)
        tmp.flush()
        os.replace(tmp.name, archive)
    print(digest(archive))


def upload(archive, pinned):
    actual = digest(archive)
    if actual != pinned:
        raise ValueError("Archive changed since verification")
    program = Path(__file__).with_name("activate_flight.py").read_text()
    command = shlex.join(["python3", "-I", "-u", "-c", program, actual])
    print("Uploading", archive.stat().st_size // 1048576, "MiB to md3-vps. Keep this window open.", flush=True)
    with archive.open("rb") as f:
        subprocess.run(["ssh", "-T", "-oBatchMode=yes", "-oStrictHostKeyChecking=yes",
                        "-oConnectTimeout=10", "-oServerAliveInterval=20", "md3-vps", command],
                       stdin=f, check=True)


if __name__ == '__main__':
    if sys.argv[1] == 'pack':
        pack(Path(sys.argv[2]), Path(sys.argv[3]))
    elif sys.argv[1] == 'upload':
        upload(Path(sys.argv[2]), sys.argv[3])
    else:
        raise SystemExit("Use pack or upload")
