#!/usr/bin/env python3
"""Prepare a native-size Markdown review from the standard guns winter captures."""

import argparse
from hashlib import sha256
from pathlib import Path
import os
import struct
from urllib.parse import quote


VIEWS = (
    ("park", "Indy grab", "Can you read the board, hand and landing against the valley?"),
    ("visor-tip", "Ski tip grab", "Check the knuckles, cuff, sleeve folds and ski edge at native size."),
    ("heel-edge", "Heel edge", "Can you follow both legs onto one long board and see the rider balance into the turn?"),
    ("outside-ski", "Outside ski", "Look for the contact shadow, the track lip and pole baskets."),
    ("edge-view", "Looking into the turn", "Look for repeated stripes or patterns that obscure the pitch."),
    ("glide", "Across the valley", "Separate trees, inlet and successive ridges by depth and light."),
    ("chair-view", "Chair ride", "Inspect cable edges, steel, snow-loaded branches and the slope below."),
    ("arch", "Speed wing", "Can you read the inflated cells and see the next hoop through the lines?"),
    ("pair", "Two riders", "Check each rider against the trail and both sets of instructions."),
    ("two-helmets", "Two helmets", "Check grip contact and legibility in the narrower lenses."),
    ("dual-tow", "Tow span", "Look for disappearing cables and covered landing cues in either pane."),
)


def picture(directory, name, output):
    path = directory / (name + ".png")
    data = path.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n" or data[12:16] != b"IHDR" or data[-8:-4] != b"IEND":
        raise ValueError(f"Incomplete PNG in {path}")
    size = struct.unpack(">II", data[16:24])
    if size != (1920, 1080):
        raise ValueError(f"{path} is {size}, expected 1920 by 1080")
    return quote(os.path.relpath(path, output.parent)), sha256(data).hexdigest()


def review(args):
    # Only show the current game here. Putting a worse picture beside
    # it can make an awkward pose look like a successful improvement.
    first, _ = picture(args.after or args.before, "heel-edge", args.output)
    lines = ["# Alyeska at 1080p", "", "## First look", "",
             "Look at the whole frame at playing size. What is the rider doing? Where are they going?",
             "Would the pose make sense if the numbers and labels disappeared?", "",
             f"![Current run]({first})", "",
             "Watch the entry, change of edge and exit at normal speed. Check the rider’s weight, the line to the lip",
             "and anything that distracts from them. Record what you see before comparing versions.",
             "If the action looks implausible, keep working even if the fit and timing tests pass.", "",
             "## Detail comparisons", ""]
    for name, title, question in VIEWS:
        lines += [f"## {title}", "", question, ""]
        path, digest = picture(args.before, name, args.output)
        lines += [f"[{args.revision} · original frame]({path})", "", f"![{title}]({path})", ""]
        if args.after:
            path, other = picture(args.after, name, args.output)
            status = "identical file" if other == digest else "changed file"
            lines += [f"[{args.candidate} · {status}]({path})", "", f"![{title} after]({path})", ""]
    with args.output.open("x", encoding="utf-8") as output:
        output.write("\n".join(lines))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("revision")
    parser.add_argument("output", type=Path)
    parser.add_argument("--after", type=Path)
    parser.add_argument("--candidate")
    args = parser.parse_args()
    if bool(args.after) != bool(args.candidate):
        parser.error("supply --after and --candidate together")
    try:
        review(args)
    except (ValueError, OSError) as error:
        parser.error(str(error))
