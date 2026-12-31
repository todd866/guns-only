"""Read recent tvOS performance counters from a paired device or a saved launch log."""
import argparse
import re
import statistics
import subprocess
import tempfile
from pathlib import Path

def report(lines):
    # Keep the game clock out of physical measurements, including when a
    # console export combines a scripted run, live play and an older build.
    groups = {}
    for line in lines:
        if not any(word in line for word in (" pictures a second,", "scene is now drawn at", "display period ", "frame event ", "view change panes=", "rally tick=", "hill shadows frame=")):
            continue
        tag = re.search(r"source=(\w+) revision=([a-zA-Z0-9-]+)", line)
        source, revision = tag.groups() if tag else ("unlabelled", "unknown")
        cache = re.match(r"\S+ ([0-9A-Fa-f-]{36}) thermal=", line)
        session = cache[1] if cache else None
        groups.setdefault((source, revision, session), []).append(line)
    if not groups:
        print("No complete frame samples.")
    for (source, revision, _), samples in groups.items():
        print(f"{source} / revision {revision}")
        events = [match[1] for line in samples if (match := re.search(r"frame event ([a-z]+)$", line))]
        if events:
            print("Frame lifecycle  " + " -> ".join(events))
            if not any(" pictures a second," in line for line in samples):
                stage = {
                    "loading": "Engine creation started",
                    "engine": "Engine created, controller setup pending",
                    "controls": "Controls ready, display link setup pending",
                    "waiting": "Waiting for the TV scene to become active",
                    "inactive": "TV scene inactive",
                    "linked": "Display link enabled, awaiting first tick",
                    "tick": "First tick received, no frame return recorded",
                    "returned": "First frame call returned before a complete sample window",
                }.get(events[-1])
                if stage:
                    print(stage)
        path = []
        for line in samples:
            match = re.search(r"activity=(\w+) panes=(\d+)", line)
            if match:
                view = f"{match[1]}({match[2]})"
                if not path or path[-1] != view:
                    path.append(view)
        if path:
            print("Sampled views  " + " -> ".join(path))
        if source == "scripted":
            print("Scripted game clock. Excluded from performance measurements.")
        else:
            performance(samples, source)


def performance(lines, source):
    physical = source in ("device", "device_rally", "device_city", "device_woods", "device_pass")
    shared = {}
    rows = []
    groups = {}
    for line in lines:
        if physical and "hill shadows frame=" in line:
            swap = re.search(r"hill shadows frame=(\d+) panes=(\d+) draw=(\d+\.\d+) wait=(\d+\.\d+) ms$", line)
            if swap:
                print(f"Hill shadow swap at frame {swap[1]}, views {swap[2]}, draw {swap[3]} ms, drawable wait {swap[4]} ms")
        if source == "device_rally" and "rally tick=" in line:
            trace = re.search(r"rally tick=(\d+) gap=([\d.]+) previous_callback=([\d.]+) outside_callback=([\d.]+) ms", line)
            if trace:
                print(f"Rally tick {trace[1]}, target gap {trace[2]} ms, previous callback {trace[3]} ms, outside callback {trace[4]} ms")
        # A gap ends at this frame. Its draw cost cannot explain the preceding interval.
        if physical and "view change panes=2 " in line:
            start = re.search(r"view change panes=2 share=(\d+) before_draw=(\d+\.\d+) wait=(\d+\.\d+) draw=(\d+\.\d+) ms Shown", line)
            late = re.search(r"view change panes=2 frame=(\d+) gap=(\d+\.\d+) ", line)
            if start:
                print(f"Split start at {start[1]}% scale, setup {start[2]} ms, drawable wait {start[3]} ms, draw {start[4]} ms")
            elif late:
                print(f"Split frame +{late[1]} followed a {late[2]} ms gap")
        match = re.search(r"([\d.]+) pictures a second, longest gap ([\d.]+) ms, work ([\d.]+) ms", line)
        if match:
            try:
                sample = tuple(map(float, match.groups()))
                rows.append(sample)
                context = re.search(r"activity=(\w+) panes=(\d+) hz=(\d+) scale=(\d+) late=(\d+) missed=(\d+)", line)
                if context:
                    activity, panes, hz, scale, late, missed = context.groups()
                    prior = re.search(r"before_gap_think=([\d.]+) before_gap_draw=([\d.]+) before_gap_wait=([\d.]+)", line)
                    if int(late) and prior:
                        print(f"Window {len(rows)}, before longest gap ({sample[1]:.1f} ms), "
                              f"think {prior[1]} ms, draw {prior[2]} ms, drawable wait {prior[3]} ms")
                    heat = re.search(r"\bthermal=([0-3])\b", line)
                    state = ("nominal", "fair", "serious", "critical")[int(heat[1])] if heat else ""
                    key = activity, panes, hz, scale, state
                    groups.setdefault(key, []).append((*sample, int(late), int(missed)))
                    if physical and activity in ("drive", "rally") and (panes, hz) == ("2", "50"):
                        shared.setdefault(activity, []).append((len(rows), sample[0], int(late), int(missed)))
            except ValueError:
                continue
        if "scene is now drawn at" in line or "display period " in line:
            print(line)
    if not rows:
        print("No complete frame samples.")
        return
    fps, gaps, work = zip(*rows)
    print(f"{len(rows)} windows, median {statistics.median(fps):.1f} fps, "
          f"low {min(fps):.1f}, longest gap {max(gaps):.1f} ms, "
          f"median work {statistics.median(work):.2f} ms")

    def amount(n, noun):
        return f"{n} {noun}" + ("" if int(n) == 1 else "s")

    for (activity, panes, hz, scale, state), samples in sorted(groups.items()):
        fps, gaps, work, late, missed = zip(*samples)
        cadence = (f"{hz} Hz, {amount(sum(late), 'late frame')}, {amount(sum(missed), 'estimated missed slot')}"
                   if hz != "0" else "unknown refresh")
        if state:
            cadence += f", thermal {state}"
        print(f"{activity} / {amount(panes, 'pane')} / {scale}% scale / {amount(len(samples), 'window')}, "
              f"median {statistics.median(fps):.1f} fps, longest gap {max(gaps):.1f} ms, "
              f"median work {statistics.median(work):.2f} ms, {cadence}")

    # Count across scale changes. Number windows within the session so a
    # return to the race after a menu or a solo drive stays distinguishable.
    for activity, windows in shared.items():
        dips = [i for i, rate, late, missed in windows if rate < 50 or late or missed]
        positions = ", ".join(map(str, dips)) or "none"
        lost = sum(missed for _, _, _, missed in windows)
        print(f"Split {activity} at 50 Hz / {len(windows)-len(dips)}/{len(windows)} windows at 50 fps without late frames, "
              f"{amount(lost, 'estimated missed slot')}. Slow or late session windows: {positions}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--device")
    source.add_argument("--log", type=Path)
    args = parser.parse_args()
    if args.log:
        report(args.log.read_text(errors="replace").splitlines())
        return
    with tempfile.TemporaryDirectory() as directory:
        dest = Path(directory) / "FrameHistory"
        result = subprocess.run(["xcrun", "devicectl", "device", "copy", "from", "--device", args.device,
                        "--domain-type", "appDataContainer", "--domain-identifier", "com.gunsonly.tv",
                        "--source", "Library/Caches/FrameHistory", "--destination", str(dest)],
                        capture_output=True, text=True)
        if result.returncode:
            detail = (result.stderr + result.stdout).strip()
            if "CoreDeviceError error 7005" in detail and "Library/Caches/FrameHistory" in detail:
                raise SystemExit("No saved frame history on this Apple TV. The installed build may predate recording or tvOS may have cleared the cache.")
            raise SystemExit(detail or f"devicectl failed with status {result.returncode}")
        sessions = {}
        for name in ("previous.log", "current.log"):
            for path in dest.rglob(name):
                for line in path.read_text(errors="replace").splitlines():
                    fields = line.split(maxsplit=2)
                    if len(fields) == 3:
                        sessions.setdefault(fields[1], []).append(line)
        if not sessions:
            print("No session history in the cache.")
        for lines in sessions.values():
            print(lines[0].split()[0], "through", lines[-1].split()[0])
            report(lines)

if __name__ == "__main__":
    main()
