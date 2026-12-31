from pathlib import Path
from urllib.request import urlopen
from concurrent.futures import ThreadPoolExecutor
from math import cos, floor, radians
from urllib.error import HTTPError

root = Path("core/target/coast")
places = [(name, *map(float, values)) for name, *values in
          (line.split("\t") for line in Path(__file__).with_name("places.tsv").read_text().splitlines())]

def fetch(tile):
    lat, lon = tile
    key = f"Copernicus_DSM_COG_30_N{lat:02}_00_W{-lon:03}_00_DEM"
    path = root / f"{key}.tif"
    if not path.exists():
        try:
            with urlopen(f"https://copernicus-dem-90m.s3.amazonaws.com/{key}/{path.name}", timeout=45) as source:
                data = source.read()
                if len(data) != int(source.headers["Content-Length"]):
                    raise ValueError(f"Incomplete tile {tile}")
                path.write_bytes(data)
        except HTTPError as error:
            if error.code != 404:
                raise
            return 0  # Nothing but ocean.
    print(tile, path.stat().st_size, flush=True)
    return path.stat().st_size

if __name__ == "__main__":
    # Every tile that a place or its surroundings touch. One left out would read as sea, with a ruler-straight shore.
    tiles = {(46, -123), (46, -122), (46, -121)}
    for _, lat, lon, *_ in places:
        up = 27 / 111.2
        over = up / cos(radians(lat))
        tiles.update((floor(lat + a), floor(lon + b)) for a in (-up, 0, up) for b in (-over, 0, over))
    with ThreadPoolExecutor(5) as pool:
        print(sum(pool.map(fetch, sorted(tiles))))
