#!/usr/bin/env python3
"""Reference for the game's green HUD. Standard Python, including a fresh Colab runtime.

Run with --write to rebuild the tiny shader include, --check to check a checkout,
or without either to print the fit. Only the two public CIE tables are fetched.
The game's optical assumptions and the source of each table are in docs/game/hud-optics.md.
"""
import argparse
import csv
from hashlib import sha256
from math import cos, erf, exp, log, pi, sin, sqrt
from pathlib import Path
from urllib.request import urlopen

TABLES = {
    'CIE_xyz_1931_2deg.csv': 'fa663e3535a7e0763a745993a1f0a192eb0275ac46ad2d1befd7626841e713c1',
    'CIE_std_illum_D65.csv': 'e76f210bffff3d552ef7113025da5f325d5dfec200dd4b878b1a2f3a507032cb',
}
BAND = range(380, 781)


def table(folder, name):
    path = folder / name
    if path.exists():
        data = path.read_bytes()
    else:
        with urlopen('https://files.cie.co.at/Publications-datasets/' + name, timeout=20) as response:
            data = response.read()
    if sha256(data).hexdigest() != TABLES[name]:
        raise ValueError('unexpected CIE data in ' + name)
    if not path.exists():
        folder.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return {int(w): tuple(map(float, values)) for w, *values in csv.reader(data.decode().splitlines())}


def primaries(x, y, z):
    return (3.24097*x - 1.53738*y - 0.49861*z, -0.96924*x + 1.87597*y + 0.04156*z,
            0.05563*x - 0.20398*y + 1.05697*z)


def optics(observer, day, peak=545.0, width=6.0, coating=545.0):
    def line(w, centre, fwhm):
        return exp(-4.0 * log(2.0) * ((w - centre) / fwhm) ** 2)

    def reflect(w):
        return 0.83 * line(w, coating, 18.0)

    def source(w):
        return line(w, peak, width)

    def transmit(w):
        return 0.92 - reflect(w)

    def xyz(light):
        return tuple(sum(light(w) * observer[w][i] for w in BAND) for i in range(3))

    # The glass pass filters the outside scene once. A diagonal RGB filter
    # can match the reference white exactly, but only approximates other spectra.
    before = xyz(lambda w: day[w][0])
    after = xyz(lambda w: day[w][0] * transmit(w))
    pane = tuple(a / b for a, b in zip(primaries(*after), primaries(*before)))
    through = after[1] / before[1]
    x, y, z = xyz(lambda w: source(w) * reflect(w))
    efficiency = y / xyz(source)[1]
    # XYZ to D65 linear sRGB. Move an out-of-gamut spectral colour toward
    # equal-luminance neutral only until every primary can be emitted.
    rgb = [v / y for v in primaries(x, y, z)]
    neutral = max(0.0, -min(rgb))
    return [(channel + neutral) / (1.0 + neutral) for channel in rgb], efficiency, through, pane


def fit_edge():
    # A unit detector integrates the Gaussian line spread over its pixel.
    # Fit one smoothstep on subpixel offsets, verify halfway between samples.
    sigma = 0.34
    def integral(x):
        return x * 0.5 * (1 + erf(x / (sqrt(2)*sigma))) + sigma / sqrt(2*pi) * exp(-0.5*(x/sigma)**2)
    def exact(x):
        return integral(x + 0.5) - integral(x - 0.5)
    def fast(x, width):
        t = min(1.0, max(0.0, 0.5 + 0.5*x/width))
        return t*t*(3.0-2.0*t)
    edges = [(i/128, exact(i/128)) for i in range(-192, 193)]
    width = min((i/1000 for i in range(500, 1001)), key=lambda w: sum((fast(x,w)-v)**2 for x,v in edges))
    errors = [abs(fast(x, width) - exact(x)) for x in ((i+0.5)/128 for i in range(-192, 192))]
    return width, max(errors)


def survey(observer, day, radius):
    # Independent spatial check. Integrate the projected footprint of a square
    # pixel directly at oblique edges rather than using the fitted antiderivative.
    offsets = [(i + 0.5)/40 - 0.5 for i in range(40)]
    worst = squared = samples = 0
    for angle in range(46):
        a = angle*pi/180.0
        grid = [u*cos(a) + v*sin(a) for u in offsets for v in offsets]
        for i in range(193):
            x = i/128
            ref = 0.5 + 0.5*sum(erf((x+d) / (sqrt(2)*0.34)) for d in grid) / len(grid)
            t = min(1.0, 0.5 + 0.5*x/radius)
            diff = abs(t*t*(3-2*t) - ref)
            worst = max(worst, diff)
            squared += diff**2
            samples += 1
    print(f'{samples} oblique edge samples, peak {worst:.6f}, RMS {sqrt(squared/samples):.6f}')
    if worst > 0.03:
        raise ValueError('check oblique line spread')
    # Manufacturing tolerance experiment, in nm. A sensitivity check, not an
    # assertion about any real projector, filter or installed aircraft.
    gains = []
    for centre in range(540, 551):
        for width in range(2, 13):
            for coating in range(537, 554):
                _, reflected, through, _ = optics(observer, day, centre, width, coating)
                gains.append(reflected / through)
    print(f'{len(gains)} source and filter combinations, relative gain {min(gains):.4f} to {max(gains):.4f}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cache', type=Path, default=Path('hud-ref'))
    parser.add_argument('--survey', action='store_true', help='test oblique strokes and mismatched optical components')
    group = parser.add_mutually_exclusive_group()
    group.add_argument('--write', action='store_true')
    group.add_argument('--check', action='store_true')
    args = parser.parse_args()
    observer, day = (table(args.cache, name) for name in TABLES)
    rgb, efficiency, through, pane = optics(observer, day)
    width, error = fit_edge()
    print(f'Daylight transmission {through:.4f}, reflected source {efficiency:.4f}, maximum edge error {error:.5f}')
    if error > 0.03 or not (0 < efficiency <= 1 and 0 < through <= 1 and max(rgb) == rgb[1]):
        raise ValueError('optics outside the fitted range')
    # A filter tuned to green must remove more of it than of the adjacent bands.
    if not (0 < pane[1] < min(pane[0], pane[2]) and max(pane) <= 1):
        raise ValueError('invalid transmission through the combiner')
    if abs(sum(c*k for c,k in zip(pane, (0.2126, 0.7152, 0.0722))) - through) > 0.0001:
        raise ValueError('colour filter and transmitted daylight disagree')
    # Full output is three times the unfiltered daylight reference before the plate.
    source = ', '.join(f'{x:.7f}' for x in rgb)
    # Match transmitted white to the display's daylight white point. Preserve
    # the modelled luminance and a small residual of the coating colour.
    transmission = ', '.join(f'{through + 0.125 * (x - through):.7f}' for x in pane)
    code = f"""// Generated by tools/hud-optics.py. Linear RGB per unit of reflected luminance.
const PHOSPHOR = vec3f({source});
const COMBINER_PASS = vec3f({transmission});
const FULL_LIGHT = {3.0 * efficiency / through:.7f};
const EDGE_RADIUS = {width:.4f};
"""
    print(code, end='')
    if args.survey:
        survey(observer, day, width)
    if args.write or args.check:
        output = Path(__file__).resolve().parents[1] / 'core/crates/guns-render/src/shaders/hud-optics.wgsl'
        if args.write:
            output.write_text(code)
        elif code != output.read_text():
            raise SystemExit('HUD optics coefficients have changed')


if __name__ == '__main__':
    main()
