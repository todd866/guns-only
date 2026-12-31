"""Pack pinned MediaPipe Tasks Vision and Face Landmarker for same-origin, on-demand use."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
from tempfile import NamedTemporaryFile
import sys
import tarfile
from urllib.request import urlopen


def fetch(url, digest):
    cache = Path(__file__).resolve().parents[2] / "core" / "target" / "vision"
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / digest
    if path.is_file():
        existing = path.read_bytes()
        if sha256(existing).hexdigest() == digest:
            return existing
    with urlopen(url, timeout=60) as response:
        data = response.read()
    if sha256(data).hexdigest() != digest:
        raise ValueError(f"Unexpected digest for {url}")
    with NamedTemporaryFile(dir=cache, delete=False) as temp:
        temp.write(data)
    Path(temp.name).replace(path)
    return data


def pack(out):
    out.mkdir(parents=True, exist_ok=True)
    bundle = fetch("https://registry.npmjs.org/@mediapipe/tasks-vision/-/tasks-vision-0.10.22-rc.20250304.tgz",
                   "22394f64b4ad92d1e97a586ea08002d73735a390b726af40beac9bb3b0cc6563")
    model = fetch("https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task",
                  "64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff")
    (out / "face.task").write_bytes(model)
    with tarfile.open(fileobj=BytesIO(bundle), mode="r:gz") as archive:
        for name in archive.getnames():
            if name.startswith("package/wasm/") or name == "package/vision_bundle.mjs":
                (out / Path(name).name.replace(".mjs", ".js")).write_bytes(archive.extractfile(name).read())
    (out / "LICENSE-APACHE.txt").write_bytes(Path(__file__).with_name("vision-license.txt").read_bytes())
    (out / "NOTICE.txt").write_text("MediaPipe Tasks Vision and Face Landmarker, Google. https://ai.google.dev/edge/mediapipe/solutions/vision/face_landmarker\n")


if __name__ == "__main__":
    pack(Path(sys.argv[1]))
