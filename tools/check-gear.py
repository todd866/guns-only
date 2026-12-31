"""Check the fighter's left console in the five check-deck pictures."""
from pathlib import Path
from statistics import mean
import sys
from PIL import Image


def islands(points):
    while points:
        blob = [points.pop()]
        for x,y in blob:
            for p in ((x+1,y),(x-1,y),(x,y+1),(x,y-1)):
                if p in points:
                    points.remove(p)
                    blob.append(p)
        yield blob


def check(folder):
    heights = []
    for phase in ("up","select-down","locked","select-up","stowed"):
        with Image.open(folder / f"gear-{phase}.png") as image:
            w,h = image.size
            pixels = image.convert("RGB").load()
        # The design eye uses vertical FOV. Crop around the auxiliary
        # panel in image heights, so the same test runs on a wide phone.
        green,red = set(),set()
        for x in range(int(w/2-h*.58),int(w/2-h*.32)):
            for y in range(int(.59*h),int(.88*h)):
                r,g,b = pixels[x,y]
                if g>140 and g>r*1.8 and g>b*1.4: green.add((x,y))
                if r>165 and r>g*2 and r>b*2: red.add((x,y))
        lights = [blob for blob in islands(green) if len(blob)>h*h*.000035]
        print(folder.name,phase,"green",[len(blob) for blob in lights],"red",len(red))
        assert len(lights)==(3 if phase=="locked" else 0),phase
        if phase.startswith("select"):
            assert len(red)>h*h*.00045, (phase,"grip obscured")
            heights.append(mean(y for _,y in red))
        else:
            assert len(red)<h*h*.0001, (phase,"handle still lit")
    assert heights[0]-heights[1]>.055*h, "selector did not travel down the gate"


if __name__=="__main__":
    for name in sys.argv[1:]:
        check(Path(name))
