"""Run with numpy, Pillow and scipy. Supply the original three-view as argument."""
from pathlib import Path
import sys
import numpy as np
from PIL import Image, ImageDraw
from scipy import ndimage as nd
import f15

def airframe(level):
    f15.level = level
    f15.nodes, f15.groups = [], []
    f15.sides = [18,9,5][level]
    f15.body()
    for sign in (-1,1):
        f15.side(sign)
    for node,group in zip(f15.nodes,f15.groups):
        if node['name'].startswith(('gear','door','parked','seat','rear','front','cockpit')):
            continue
        for items in group.values():
            for pos,_,_,faces in items:
                yield (pos*f15.MIRROR+node['translation'])[faces]

def check(path):
    drawing = np.array(Image.open(path).convert('L')) < 128
    triangles = np.concatenate(list(airframe(0)))
    output_dir = Path('core/f15-pictures')
    output_dir.mkdir(exist_ok=True)
    for view,box,origin,scale,axes in [
        ('plan',(0,0,1510,2197),(755,32),109.44,(0,2)),
        ('side',(1650,1500,3840,2180),(1733,1984),107.4,(2,1)),
        ('front',(1900,400,3450,1050),(2675,881),107.7,(0,1))]:
        x,y,r,b = box
        ink = drawing[y:b,x:r].copy()
        if view=='side':
            # Remove the two store outlines below the fuselage.
            ink[2065-y:,2570-x:3413-x] = False
            ink[2059-y:2065-y,2570-x:3413-x] = True
        if view=='plan':
            ink[1100:1180,416:427] = False
            ink[1100:1180,1083:1094] = False
        reference = nd.binary_fill_holes(nd.binary_closing(ink,iterations=2))
        reference = nd.binary_opening(reference,iterations=2)
        image = Image.new('1',(r-x,b-y))
        draw = ImageDraw.Draw(image)
        points = triangles[:,:,axes]*scale
        points[:,:,1] *= -1
        if view=='side':
            points[:,:,0] = 10.45*scale-points[:,:,0]
        if view=='plan':
            points[:,:,1] += 10.45*scale
        points += np.array(origin)-[x,y]
        for triangle in np.rint(points).astype(int):
            draw.polygon(triangle.flatten().tolist(),fill=1)
        model = np.array(image)
        overlap = (model & reference).sum() / (model | reference).sum()
        error = max(nd.distance_transform_edt(~a)[c].max() for a,c in
                    [(model,reference),(reference,model)])/scale
        print(f'{view} IoU {overlap:.4f}, maximum error {error:.3f} m')
        result = np.stack([reference,model,model & reference],axis=2).astype('uint8')*255
        output = Image.fromarray(result)
        output.thumbnail((1600,2200))
        output.save(output_dir/f'{view}-1.png')

if __name__=='__main__':
    check(Path(sys.argv[1]))
