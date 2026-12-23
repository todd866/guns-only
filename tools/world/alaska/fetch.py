"""Get the sources, and check that they are what they were when the map was made.

    fetch.py SOURCES.tsv          get what is missing into dl/, and check all of it
    fetch.py --list > NEW.tsv     the pictures and heights that the place in place.py needs, for another place

A line of the list is: where from, name under dl/, bytes, SHA-256. The last two may be left out, and then nothing is
checked. An OpenStreetMap extract is not in what --list makes: add a line for one.
"""
import hashlib
import math
import sys
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

DEM = "https://copernicus-dem-{size}m.s3.amazonaws.com/Copernicus_DSM_COG_{code}_{tile}_DEM"
COVER = "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_{tile}_Map.tif"
PHOTO = "https://esa-worldcover-s2.s3.eu-central-1.amazonaws.com/rgbnir/2021/{row}/ESA_WorldCover_10m_2021_v200_{tile}_S2RGBNIR.tif"


def names():
    """Every tile that touches the map or its horizon, whether there is one or not: there is none of open sea."""
    from frame import FAR_HALF, HALF, bounds

    def tiles(half, degrees):
        west, south, east, north = (math.floor(v / degrees) * degrees for v in bounds(half))
        for latitude in range(south, north + 1, degrees):
            for longitude in range(west, east + 1, degrees):
                yield f"{'NS'[latitude < 0]}{abs(latitude):02}", f"{'EW'[longitude < 0]}{abs(longitude):03}"

    for row, column in tiles(HALF + 3000, 1):
        tile = f"{row}_00_{column}_00"
        folder = DEM.format(size=30, code=10, tile=tile)
        yield f"{folder}/Copernicus_DSM_COG_10_{tile}_DEM.tif", f"dem30/Copernicus_DSM_COG_10_{tile}_DEM.tif"
        yield f"{folder}/AUXFILES/Copernicus_DSM_COG_10_{tile}_WBM.tif", f"dem30/Copernicus_DSM_COG_10_{tile}_WBM.tif"
    for row, column in tiles(FAR_HALF + 6000, 1):
        tile = f"{row}_00_{column}_00"
        yield f"{DEM.format(size=90, code=30, tile=tile)}/Copernicus_DSM_COG_30_{tile}_DEM.tif", f"dem90/Copernicus_DSM_COG_30_{tile}_DEM.tif"
    for row, column in tiles(FAR_HALF, 3):
        yield COVER.format(tile=row + column), f"wc/ESA_WorldCover_10m_2021_v200_{row}{column}_Map.tif"
    for row, column in tiles(HALF, 1):
        yield PHOTO.format(row=row, tile=row + column), f"s2/{row}{column}.tif"


def there(url):
    try:
        with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=60) as answer:
            return answer.headers["Content-Length"]
    except urllib.error.HTTPError as e:
        if e.code in (403, 404):
            return None
        raise


def get(line):
    """What is wrong with one source, if anything."""
    url, name, *lock = line.split("\t")
    file = Path("dl") / name
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        part = file.with_name(file.name + ".part")
        for turn in range(4):
            try:
                with urllib.request.urlopen(url, timeout=120) as answer, part.open("wb") as f:
                    while block := answer.read(1 << 20):
                        f.write(block)
                part.rename(file)
                break
            except OSError as e:
                if turn == 3:
                    return f"{name}: {e}"
    if lock:
        digest = hashlib.sha256()
        with file.open("rb") as f:
            while block := f.read(1 << 20):
                digest.update(block)
        if [str(file.stat().st_size), digest.hexdigest()] != lock:
            return f"{name} is not the file that the map was made from. It may be damaged, or its publisher has changed it."
    return None


if len(sys.argv) != 2:
    sys.exit(__doc__)
with ThreadPoolExecutor(12) as pool:
    if sys.argv[1] == "--list":
        wanted = list(names())
        for (url, name), size in zip(wanted, pool.map(there, [url for url, _ in wanted])):
            if size:
                print(url, name, sep="\t")
    else:
        lines = [line for line in Path(sys.argv[1]).read_text().splitlines() if line and not line.startswith("#")]
        wrong = [w for w in pool.map(get, lines) if w]
        print(len(lines) - len(wrong), "of", len(lines), "sources are right")
        if wrong:
            sys.exit("\n".join(wrong))
