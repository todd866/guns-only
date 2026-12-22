#!/usr/bin/env python3
"""Cuts the test data out of the full recordings of the browser game's flight model.

    extract.py ORACLE_FOLDER

ORACLE_FOLDER holds cases.json, checkpoints.csv and tables/derivatives.csv, written by the browser
game's own simulation (commit 090ff097). Kept here: the F-22 flights, four times a second, and its
single evaluations. Left out: other aircraft, the keyboard's tap rules, and an old automatic aileron
input, none of which this crate has.
"""

import csv
import gzip
import io
import json
import sys
from pathlib import Path

oracle, here = Path(sys.argv[1]), Path(__file__).resolve().parent


def save(name, text):
    with open(here / name, "wb") as raw, gzip.GzipFile("", "wb", 9, raw, mtime=0) as out:
        out.write(text.encode())


def table(rows, columns):
    out = io.StringIO()
    writer = csv.DictWriter(out, columns, extrasaction="ignore", lineterminator="\n")
    writer.writeheader()
    writer.writerows(rows)
    return out.getvalue()


cases = json.loads((oracle / "cases.json").read_text())
cases = [c for c in cases if c["aircraft"] == "f22a" and c["id"] != "f22_keyboard"]
save("cases.json.gz", json.dumps(cases, separators=(",", ":")))

names = {c["id"] for c in cases}
rows = [r for r in csv.DictReader(open(oracle / "checkpoints.csv")) if r["case"] in names]
state = "case tick x y z speed gamma chi bank mass qw qx qy qz p q r spool nozzle speed_brake lef gust_x gust_y gust_z"
state += " fuel_lb gear gear_door cmd_g cmd_bank cmd_alpha nz_lift nz_pilot thrust_n kcas mach alpha beta buffet"
save("flights.csv.gz", table(rows, state.split()))

rows = list(csv.DictReader(open(oracle / "tables" / "derivatives.csv")))
keep = [
    r for r in rows
    if r["aircraft"] == "f22a" and float(r["cmd_sas"]) == 0 and (r["cmd_direct"] == "1" or float(r["cmd_roll"]) == 0)
]
save("moments.csv.gz", table(keep, [c for c in rows[0] if c != "aircraft"]))
print(len(cases), "flights,", len(keep), "of", sum(r["aircraft"] == "f22a" for r in rows), "single evaluations")
