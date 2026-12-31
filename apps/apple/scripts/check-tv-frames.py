"""Check report compatibility and separation of solo and shared performance."""
import contextlib
import io
import runpy
import subprocess
from unittest.mock import patch
from pathlib import Path

module = runpy.run_path(str(Path(__file__).with_name("tv-frames.py")))
report = module["report"]
normal = "50.0 pictures a second, longest gap 20.0 ms, work 6.00 ms"
slow = "47.0 pictures a second, longest gap 80.0 ms, work 7.00 ms"
lines = [
    normal,
    normal + " activity=rally panes=1 hz=50 scale=100 late=0 missed=0",
    slow + " activity=mixed panes=2 hz=50 scale=85 late=1 missed=3",
    normal + " activity=mixed panes=2 hz=50 scale=85 late=0 missed=0",
    normal + " activity=mixed panes=2 hz=50 scale=100 late=0 missed=0",
    normal + " activity=drive panes=1 hz=0 scale=100 late=0 missed=0",
    "partial line",
]
out = io.StringIO()
with contextlib.redirect_stdout(out):
    report(lines)
origin, route, summary, *views = out.getvalue().splitlines()
assert origin == "unlabelled / revision unknown"
assert route == "Sampled views  rally(1) -> mixed(2) -> drive(1)"
assert summary.startswith("6 windows, median 50.0 fps, low 47.0")
assert len(views) == 4
assert views[0].endswith("unknown refresh")
assert views[1].startswith("mixed / 2 panes / 100% scale / 1 window")
assert views[2].startswith("mixed / 2 panes / 85% scale / 2 windows, median 48.5 fps")
assert views[2].endswith("1 late frame, 3 estimated missed slots")
assert views[3].startswith("rally / 1 pane / 100% scale")

# No data is not a successful performance measurement. Preserve other failures.
for error, expected in [
    ("Library/Caches/FrameHistory (com.apple.dt.CoreDeviceError error 7005)", "No saved frame history"),
    ("Device unavailable", "Device unavailable"),
]:
    result = subprocess.CompletedProcess([], 1, stdout="", stderr=error)
    with patch("sys.argv", ["tv-frames.py", "--device", "Test TV"]), patch("subprocess.run", return_value=result):
        try:
            module["main"]()
        except SystemExit as failure:
            assert str(failure).startswith(expected)
        else:
            raise AssertionError("device error was reported as a successful measurement")

out = io.StringIO()
with contextlib.redirect_stdout(out):
    report([
        "source=scripted revision=abc " + slow + " activity=resort panes=2 hz=60 scale=50 late=24 missed=36",
        "source=device revision=abc " + normal + " activity=walk_drive panes=2 hz=50 scale=100 late=0 missed=0",
        "source=device revision=abc " + normal + " activity=tow panes=1 hz=50 scale=100 late=0 missed=0",
        "source=device revision=abc " + normal + " activity=walk_drive panes=2 hz=50 scale=100 late=0 missed=0",
        "source=simulator revision=abc-dirty " + slow,
        "source=device revision=def " + normal,
    ])
script, live = out.getvalue().split("device / revision abc")
assert "resort(2)" in script and "fps" not in script and "Excluded" in script
assert "walk_drive(2) -> tow(1) -> walk_drive(2)" in live
assert "3 windows, median 50.0 fps, low 50.0" in live
assert "simulator / revision abc-dirty" in live and "device / revision def" in live

# Never attribute a previous run's frame rate to a launch beneath the idle screen.
out = io.StringIO()
with contextlib.redirect_stdout(out):
    prefix = "source=device_rally revision=cafe "
    report([
        "T " + "A"*36 + " thermal=0 " + prefix + normal,
        "T " + "B"*36 + " thermal=0 " + prefix + "frame event loading",
        "T " + "B"*36 + " thermal=0 " + prefix + "frame event waiting",
    ])
previous, waiting = out.getvalue().rsplit("device_rally / revision cafe", 1)
assert "median 50.0 fps" in previous
assert "loading -> waiting" in waiting and "scene to become active" in waiting
assert "No complete frame samples." in waiting and "fps" not in waiting
for event, status in [("linked", "awaiting first tick"), ("tick", "no frame return"), ("returned", "frame call returned")]:
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        report([prefix + "frame event " + event])
    assert status in out.getvalue() and "fps" not in out.getvalue()


# A short hitch can hide under a 50 fps median or across two render scales.
out = io.StringIO()
with contextlib.redirect_stdout(out):
    fast = normal + " activity=rally panes=2 hz=50 scale=75 late=0 missed=0"
    report([
        prefix + fast,
        prefix + normal + " activity=drive panes=1 hz=50 scale=75 late=0 missed=0",
        prefix + slow + " activity=rally panes=2 hz=50 scale=70 late=1 missed=3",
        prefix + fast.replace("late=0", "late=1"),
        prefix + fast.replace("50.0 pictures", "49.9 pictures"),
        prefix + fast.replace("hz=50", "hz=0"),
        prefix + fast.replace("hz=50", "hz=60"),
        "source=simulator revision=cafe " + fast,
        "source=scripted revision=cafe " + fast,
        "source=device revision=next " + fast,
    ])
summaries = [line for line in out.getvalue().splitlines() if line.startswith("Split rally")]
assert len(summaries) == 2
assert "1/4 windows" in summaries[0] and "3 estimated missed slots" in summaries[0]
assert summaries[0].endswith("windows: 3, 4, 5")
assert "1/1 windows" in summaries[1] and summaries[1].endswith("windows: none")

# Transition records also survive interrupted launches without a full FPS window.
start = "view change panes=2 share=75 before_draw=0.37 wait=38.09 draw=2.88 ms Shown"
gap = "view change panes=2 frame=7 gap=75.07 think=3.39 wait=0.01 draw=18.04 ms"
out = io.StringIO()
with contextlib.redirect_stdout(out):
    report([prefix + start, prefix + gap, prefix + start.replace("Shown", "Skipped"),
            prefix + gap.replace("panes=2", "panes=1"), "source=scripted revision=cafe " + start,
            "source=simulator revision=cafe " + gap])
summary = out.getvalue()
assert summary.count("Split start") == summary.count("Split frame") == 1
assert "drawable wait 38.09 ms" in summary and "+7 followed a 75.07 ms gap" in summary
assert "No complete frame samples." in summary and "fps" not in summary

out = io.StringIO()
with contextlib.redirect_stdout(out):
    trace = "rally tick=10 gap=75.00 previous_callback=61.00 outside_callback=14.00 ms"
    report([prefix + trace, "source=simulator revision=cafe " + trace, prefix + "rally tick=bad"])
assert out.getvalue().count("Rally tick 10, target gap 75.00 ms, previous callback 61.00 ms, outside callback 14.00 ms") == 1

out = io.StringIO()
with contextlib.redirect_stdout(out):
    costs = " before_gap_think=0.21 before_gap_draw=6.34 before_gap_wait=35.46"
    report([prefix + normal + " activity=rally panes=2 hz=50 scale=70 late=0 missed=0" + costs,
            prefix + slow + " activity=rally panes=2 hz=50 scale=70 late=1 missed=3" + costs])
assert out.getvalue().count("before longest gap") == 1
assert "Window 2, before longest gap (80.0 ms), think 0.21 ms, draw 6.34 ms, drawable wait 35.46 ms" in out.getvalue()


# A hot pass can miss frames after the upward scale trial. Keep its
# transition trace, separate thermal states, and count only shared driving.
for source in ("device_pass", "device_city", "device_woods", "device"):
    tag = f"source={source} revision=abc "
    drive = " activity=drive panes=2 hz=50 scale=70 late=0 missed=0"
    dip = slow + " activity=drive panes=2 hz=50 scale=75 late=1 missed=3"
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        report([tag + start, tag + gap, tag + normal + drive.replace("panes=2", "panes=1"),
                "thermal=0 " + tag + normal + drive,
                "thermal=2 " + tag + normal + drive,
                "thermal=2 " + tag + dip,
                tag + normal + drive.replace("drive", "rally"),
                "source=simulator revision=abc " + dip])
    text = out.getvalue()
    assert text.count("Split start") == text.count("Split frame") == 1
    assert text.count("70% scale / 1 window, median 50.0 fps") >= 2
    assert text.count("thermal serious") == 2 and text.count("thermal nominal") == 1
    assert text.count("Split drive at 50 Hz") == 1
    assert "Split drive at 50 Hz / 2/3 windows" in text and "session windows: 4" in text
    assert "Split rally at 50 Hz / 1/1 windows" in text

# A shadow swap is a diagnostic event, never a complete frame window.
out = io.StringIO()
with contextlib.redirect_stdout(out):
    swap = "hill shadows frame=481 panes=2 draw=5.71 wait=13.04 ms"
    report(["source=device_woods revision=cafe " + swap, "source=simulator revision=cafe " + swap,
            "source=device revision=cafe " + swap + " extra"])
assert out.getvalue().count("Hill shadow swap at frame 481, views 2, draw 5.71 ms, drawable wait 13.04 ms") == 1
assert "fps" not in out.getvalue()
