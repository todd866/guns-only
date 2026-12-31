#!/usr/bin/env python3
"""Build core/assets/sky/bsc5.bin from the Yale Bright Star Catalogue (VizieR V/50).

Reads the raw TSV fetched from VizieR (kept outside git under ~/.local/state/guns-only/sky/)
and writes a compact 8-byte-per-star binary table sorted brightest-first:

  Header (8 bytes, little-endian):
    magic: [u8; 4] = b"BSC5"
    count: u32     = number of star records

  Record (8 bytes each, little-endian):
    ra_u16:    u16 = round(ra_deg / 360.0 * 65536) & 0xffff   (J2000 RA, ~10 arcsec)
    dec_i16:   i16 = round(dec_deg / 90.0 * 32767)            (J2000 Dec, ~5 arcsec)
    vmag_cmag: i16 = round(Vmag * 100.0)                      (centi-magnitudes, exact)
    bv_cmag:   i16 = round((B-V) * 100.0)                     (centi-magnitudes, exact)

For the ~3.4% of V/50 stars lacking a measured B-V index, B-V is estimated from their
catalogued spectral type (SpType) using standard main-sequence / giant colours.
"""
import argparse
import re
import struct
from pathlib import Path

# Standard Johnson B-V colour index by spectral class and subtype (0..9),
# after Pecaut & Mamajek (2013) / FitzGerald (1970).
SPECTRAL_BV = {
    "O": (-0.33, -0.30),
    "B": (-0.30, -0.07),
    "A": (-0.02,  0.27),
    "F": ( 0.30,  0.55),
    "G": ( 0.58,  0.80),
    "K": ( 0.81,  1.40),
    "M": ( 1.40,  1.95),
    "C": ( 2.00,  2.40),
    "S": ( 1.70,  2.10),
    "W": (-0.25, -0.15),
}

SP_RE = re.compile(r"([OBAFGKMCSW])\s*(\d(?:\.\d+)?)?")


def bv_from_spectral(sp: str) -> float:
    m = SP_RE.search(sp.upper())
    if not m:
        return 0.30  # neutral white fallback if spectral type is unreadable
    cls = m.group(1)
    lo, hi = SPECTRAL_BV[cls]
    sub = float(m.group(2)) if m.group(2) else 5.0
    t = max(0.0, min(9.5, sub)) / 9.5
    bv = lo + (hi - lo) * t
    # Giants (III) and supergiants (I/II) in G/K classes are slightly redder than dwarfs.
    if cls in ("G", "K") and ("III" in sp or "II" in sp or "I" in sp):
        bv += 0.14
    return bv


def parse_vizier_tsv(path: Path):
    stars = []
    derived_bv = 0
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        if not line.strip() or line.startswith("#") or line.startswith("HR") or line.startswith("----") or "h:m:s" in line:
            continue
        parts = line.split("\t")
        if len(parts) < 5:
            continue
        hr_s = parts[0].strip()
        if not hr_s.isdigit():
            continue
        ra_s = parts[2].strip()
        de_s = parts[3].strip()
        vm_s = parts[4].strip()
        bv_s = parts[5].strip() if len(parts) > 5 else ""
        sp_s = parts[6].strip() if len(parts) > 6 else ""
        if not ra_s or not de_s or not vm_s:
            continue
        rh, rm, rs = ra_s.split()
        ra_deg = (float(rh) + float(rm) / 60.0 + float(rs) / 3600.0) * 15.0
        sign = -1.0 if de_s.startswith("-") else 1.0
        dd, dm, ds = de_s.lstrip("+-").split()
        de_deg = sign * (float(dd) + float(dm) / 60.0 + float(ds) / 3600.0)
        vmag = float(vm_s)
        if bv_s:
            bv = float(bv_s)
        else:
            bv = bv_from_spectral(sp_s)
            derived_bv += 1
        stars.append((vmag, ra_deg, de_deg, bv))
    stars.sort(key=lambda s: s[0])
    return stars, derived_bv


def write_bin(stars, out: Path):
    out.parent.mkdir(parents=True, exist_ok=True)
    buf = bytearray(struct.pack("<4sI", b"BSC5", len(stars)))
    for vmag, ra_deg, de_deg, bv in stars:
        ra_u16 = int(round((ra_deg % 360.0) / 360.0 * 65536.0)) & 0xFFFF
        dec_i16 = max(-32767, min(32767, int(round(de_deg / 90.0 * 32767.0))))
        vm_i16 = max(-32768, min(32767, int(round(vmag * 100.0))))
        bv_i16 = max(-40, min(250, int(round(bv * 100.0))))
        buf.extend(struct.pack("<Hhhh", ra_u16, dec_i16, vm_i16, bv_i16))
    out.write_bytes(buf)


def main():
    default_src = Path.home() / ".local/state/guns-only/sky/bsc5_cfa.tsv"
    default_out = Path(__file__).resolve().parent / "bsc5.bin"
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--src", type=Path, default=default_src)
    p.add_argument("--out", type=Path, default=default_out)
    args = p.parse_args()
    stars, derived_bv = parse_vizier_tsv(args.src)
    write_bin(stars, args.out)
    le65 = sum(1 for s in stars if s[0] <= 6.50)
    print(f"wrote {args.out} ({args.out.stat().st_size} bytes): {len(stars)} stars ({le65} with Vmag <= 6.50, {derived_bv} B-V from SpType)")


if __name__ == "__main__":
    main()
