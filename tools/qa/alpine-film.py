#!/usr/bin/env python3
"""Turn a 720p guns winter 'tips film' capture into four silent replays and contact sheets."""

import argparse
import json
from pathlib import Path
import struct
import subprocess
import tempfile

SEQUENCES = ("left-chase", "left-helmet", "double-chase", "double-helmet")
COUNT = 138
# Approach, takeoff, reach, three holds, opening, touchdown and ride out.
MOMENTS = (40, 60, 64, 74, 86, 98, 103, 107, 120)


def validate(source, name):
    frames = [source / f"{name}-{i:04d}.png" for i in range(COUNT)]
    found = set(source.glob(f"{name}-*.png"))
    for problem, paths in (("missing", set(frames) - found), ("extra", found - set(frames))):
        if paths:
            raise ValueError(f"{problem} frame {min(paths)}")
    for frame in frames:
        with frame.open("rb") as file:
            header = file.read(24)
        if (len(header) != 24 or header[:8] != b"\x89PNG\r\n\x1a\n" or header[12:16] != b"IHDR"
                or struct.unpack(">II", header[16:24]) != (1280, 720)):
            raise ValueError(f"expected a 1280 by 720 PNG in {frame}")


def render(source, stage, name):
    clip = stage / f"{name}.mp4"
    sheet = stage / f"{name}.png"
    select = "+".join(f"eq(n,{i})" for i in MOMENTS)
    # Decode once. Check for frozen source frames before lossy compression.
    result = subprocess.run([
        "ffmpeg", "-nostdin", "-v", "error", "-xerror", "-filter_threads", "2",
        "-err_detect", "crccheck+explode", "-threads", "2", "-framerate", "30",
        "-start_number", "0", "-i", f"{name}-%04d.png",
        "-map", "0:v:0", "-an", "-c:v", "libx264", "-preset", "veryfast", "-crf", "14",
        "-pix_fmt", "yuv420p", "-threads", "2", "-movflags", "+faststart", clip,
        "-map", "0:v:0", "-vf", f"select='{select}',scale=512:288:flags=lanczos,tile=3x3",
        "-frames:v", "1", "-update", "1", "-threads", "2", sheet,
        "-map", "0:v:0", "-threads", "2", "-f", "framehash", "-",
    ], cwd=source, check=True, stdout=subprocess.PIPE, text=True)
    hashes = [line.rsplit(",", 1)[-1] for line in result.stdout.splitlines() if not line.startswith("#")]
    if len(hashes) != COUNT:
        raise ValueError(f"{name} decoded {len(hashes)} frames, expected {COUNT}")
    for i, (a, b) in enumerate(zip(hashes, hashes[1:])):
        if a == b:
            raise ValueError(f"{name} froze between frames {i} and {i + 1}")
    probe = subprocess.check_output([
        "ffprobe", "-v", "error", "-threads", "2", "-count_frames", "-show_streams", "-of", "json", clip,
    ])
    streams = json.loads(probe).get("streams", [])
    if len(streams) != 1:
        raise ValueError(f"expected one silent video stream in {clip}")
    video = streams[0]
    fields = ("codec_name", "width", "height", "avg_frame_rate", "nb_read_frames")
    if tuple(video.get(key) for key in fields) != ("h264", 1280, 720, "30/1", str(COUNT)):
        raise ValueError(f"unexpected video stream in {clip}")
    if not sheet.is_file():
        raise ValueError(f"no contact sheet for {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path, help="new directory for the finished review")
    args = parser.parse_args()
    output = args.output.resolve()
    if output.exists():
        parser.error(f"output already exists at {output}")
    try:
        for name in SEQUENCES:
            validate(args.source, name)
        output.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=output.parent) as scratch:
            stage = Path(scratch) / "review"
            stage.mkdir()
            for name in SEQUENCES:
                render(args.source, stage, name)
            stage.rename(output)
        print(f"Verified four silent 30 fps replays in {output}")
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
