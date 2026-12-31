"""Build the fighter's front panel from the original cockpit assets.

python tools/viper-panel.py SOURCE DEST BOLD_FONT
SOURCE contains the cockpit files from e76207959. Requires Pillow.
Coordinates in millimetres, pilot right, down and forward. Dimensions are
fits to the game's eye and tub, not measurements of a production aircraft.
"""
from copy import deepcopy
import json
import math
from pathlib import Path
import random
import runpy
import struct
import sys
from PIL import Image, ImageDraw, ImageFont

src, dest, font = map(Path,sys.argv[1:])
data = (src/'cockpit.glb').read_bytes()
length = struct.unpack_from('<I',data,12)[0]
scene = json.loads(data[20:20+length])
body = data[28+length:]
colour, detail = [Image.open(src/f'cockpit_{k}.webp').convert('RGBA') for k in ('color','detail')]
ink = ImageDraw.Draw(colour)
# These islands belonged to the retired centre console.
slots = [(x,y) for x in (12,76,140,232,296) for y in range(1560,1990,64)]
slots += [(x,y) for x in range(405,830,64) for y in range(1700,1960,64)]
swatches = {}
black = (24,27,30)
rubber = (14,16,18)
panel = (57,62,65)
rim = (92,98,100)
alloy = (154,151,139)
ivory = (223,220,199)
dark = (42,45,46)

def patch(base, text=''):
    key = (base,text)
    if key not in swatches:
        x,y = slots.pop(0)
        colour.paste((*base,185),(x,y,x+64,y+64))
        detail.paste((128,128,238,95 if base in (rim,alloy) else 5),(x,y,x+64,y+64))
        # Glass-bead paint and moulded rubber scatter the grazing sunlight.
        # Local seeds keep the maps independent of geometry generation order.
        if not text and base in (black,rubber,panel,dark,rim):
            rng=random.Random(bytes(base))
            for row in range(y,y+64):
                for col in range(x,x+64):
                    tone=rng.randint(-3,3)
                    rough=(224 if base==rubber else 193)+rng.randint(-12,12)
                    colour.putpixel((col,row),tuple(k+tone for k in base)+(rough,))
                    detail.putpixel((col,row),(128+rng.randint(-5,5),128+rng.randint(-5,5),
                                               234,95 if base==rim else 5))
        if text:
            lines = text.split('/')
            for i,line in enumerate(lines):
                size = min(35 if len(lines)==1 else (21 if i==0 else 29), 76//len(line))
                face = ImageFont.truetype(str(font),size)
                ink.text((x+32,y+32+(i-(len(lines)-1)*.5)*24),line,font=face,anchor='mm',
                         fill=(*(black if base==ivory else ivory),188))
        swatches[key]=(x+32,y+32)
    return swatches[key]

class Part:
    def __init__(self):
        self.points=[]
        self.indices=[]

    def face(self,points,base,text='',uv=None):
        a,b,c=points[:3]
        u,v,w=(j-i for i,j in zip(a,b))
        l,m,n=(j-i for i,j in zip(a,c))
        normal=(v*n-w*m,w*l-u*n,u*m-v*l)
        length=math.hypot(*normal)
        normal=tuple(d/length for d in normal)
        if uv is None:
            x,y=patch(base,text)
            axes=list(zip(*points))
            axes.pop(max(range(3),key=lambda i:abs(normal[i])))
            def scale(axis):
                return [(q-min(axis))/(max(axis)-min(axis))-.5 for q in axis]
            uv=[((x+i*55)/2048,(y+j*55)/2048) for i,j in zip(*map(scale,axes))]
        start=len(self.points)
        for (x,y,z),(s,t) in zip(points,uv):
            self.points.append(((-x*.001,-y*.001,z*.001),(-normal[0],-normal[1],normal[2]),(s,t)))
        for i in range(1,len(points)-1):
            self.indices.extend((start,start+i,start+i+1))

    def plate(self,path,z,depth,base,edge=None,text=''):
        top=[(x,y,z) for x,y in path]
        self.face(top[::-1],base,text)
        for i,p in enumerate(top):
            q=top[i-1]
            self.face([q,p,(*p[:2],z+depth),(*q[:2],z+depth)],edge or black)

    def box(self,x,y,w,h,z,depth,base,edge=None,text='',cut=0):
        a,b=x-w/2,y-h/2
        c,d=a+w,b+h
        path=[(a,b),(c,b),(c,d),(a,d)] if not cut else [
            (a+cut,b),(c-cut,b),(c,b+cut),(c,d-cut),(c-cut,d),(a+cut,d),(a,d-cut),(a,b+cut)]
        self.plate(path,z,depth,base,edge,text)

    def disc(self,x,y,r,z,base,steps=16,text='',depth=3):
        self.plate([(x+r*math.cos(i*math.tau/steps),y+r*math.sin(i*math.tau/steps))
                    for i in range(steps)],z,depth,base,black,text)

    def screw(self,x,y,z):
        self.disc(x,y,3.2,z,rim,8)
        self.box(x,y,4,1,z-.3,1,rubber)

    def ring(self,x,y,r,z):
        for i in range(32):
            def at(k,d,dz):
                a=k*math.tau/32
                return (x+d*math.cos(a),y+d*math.sin(a),z+dz)
            for d,e,f,g,base in [(r+6,r+4,6,0,panel),(r+4,r,0,0,rim),(r,r-1,0,6,rubber)]:
                self.face([at(i,d,f),at(i,e,g),at(i+1,e,g),at(i+1,d,f)],base)

    def arrays(self):
        table={}
        ids=[table.setdefault(p,len(table)) for p in self.points]
        p,n,uv=zip(*table)
        return dict(POSITION=p,NORMAL=n,TEXCOORD_0=uv,indices=[(ids[i],) for i in self.indices])

parts={}
def part(name):
    parts[name]=Part()
    return parts[name]

def screen(name,x,y,w,h,z):
    p=part('screen_'+name)
    p.face([(x-w/2,y+h/2,z),(x+w/2,y+h/2,z),(x+w/2,y-h/2,z),(x-w/2,y-h/2,z)],
           black,uv=[(0,1),(1,1),(1,0),(0,0)])

# Raised centre stack. Separate cast lip, recessed key wells and switch bodies.
p=part('icp')
p.box(0,224,218,166,462,108,black,rubber,cut=14)
p.box(0,222,211,156,457,6,rim,black,cut=10)
p.box(0,222,207,152,453,5,dark,black,cut=9)
for x in (-94,94):
    for y in (155,290): p.screw(x,y,450)
for i,name in enumerate(('COM/1','COM/2','IFF','LIST','A-A','A-G')):
    x=27*(i-2.5)
    p.disc(x,169,12,449,rubber)
    p.disc(x,169,9.6,443,ivory,16,name,7)
for row,labels in enumerate([('T-ILS/1','ALOW/2','3','RCL'),('STPT/4','CRUS/5','TIME/6','ENTR'),
                             ('MARK/7','FIX/8','A-CAL/9',''),('','M-SEL/0','','')]):
    for col,name in enumerate(labels):
        if not name: continue
        x,y=31*(col-1.5),197+row*26
        p.box(x,y,30,26,450,4,rubber,cut=3)
        p.box(x,y,25,22,444,7,ivory,rim,name,2)
for sign,labels in [(-1,('SYM','BRT')),(1,('RET','CONT'))]:
    for i,tag in enumerate(labels):
        x,y=sign*86,197+i*56
        p.box(x,y,21,44,449,5,rubber,cut=3)
        p.box(x,y,14,34,441,9,rim)
        for j in range(-4,5): p.box(x,y+j*3.5,15,1.5,440,2,alloy if not j else dark)
        p.box(x,y+26,22,10,451,3,panel,text=tag)
for x,tag in [(-47,'DRIFT'),(16,'RTN'),(47,'SEQ')]:
    p.box(x,288,26,10,450,4,dark,text=tag)
    p.disc(x,271,8,449,rubber)
    p.disc(x,271,4,435,alloy,10,depth=15)
for x in (-118,118):
    p.box(x,224,20,160,479,96,rubber,cut=6)
    p.box(x,228,14,143,474,6,rim,cut=4)
    for y in (183,216,249,282): p.box(x,y,14,19,469,5,ivory,panel,cut=2)

# Faceted glareshield, padding and the two indexer housings.
p=part('coaming')
for sign in (-1,1):
    def mirror(points):
        return [(x*sign,y) for x,y in (points if sign>0 else points[::-1])]
    p.plate(mirror([(96,181),(289,181),(421,363),(421,488),(96,488)]),601,110,black)
    for a,b in [((102,176),(283,176)),((283,176),(412,348)),((412,348),(412,471))]:
        dx,dy=b[0]-a[0],b[1]-a[1]
        length=math.hypot(dx,dy)
        def at(t,d):
            return (a[0]+dx*t-dy*d/length,a[1]+dy*t+dx*d/length)
        for left,right,z,colour0 in [(-10,10,517,rubber),(-8,6,513,dark),(-6,-3,512,rim)]:
            p.plate(mirror([at(0,left),at(1,left),at(1,right),at(0,right)]),z,602-z,colour0,black)
        for t in (.15,.85):
            x,y=at(t,2)
            p.screw(sign*x,y,509)
    # Recessed eyebrow annunciators mounted along the sloping hood.
    # No emissive paint here. These are the unlit filter caps.
    for i in range(5):
        def lens(w,h,z,finish):
            # Unit tangent and normal of the 129 by 172 mm shoulder.
            def corner(u,v):
                t=23+i*42+u
                return 283+.6*t-.8*v,176+.8*t+.6*v
            points=[corner(-w,-h),corner(w,-h),corner(w,h),corner(-w,h)]
            p.plate(mirror(points),z,4,finish,black)
        lens(20,11,508,black)
        lens(18,9,506,panel)
        lens(16,7,504,(63,35,28) if sign>0 else (65,52,31))
        lens(.65,7,503,rubber)
    q=part('warning_light_'+('r' if sign>0 else 'l'))
    x=sign*225
    q.box(x,168,19,26,571,37,black,cut=3)
    q.box(x,167,36,7,561,38,panel,cut=2)
    q.box(x,118,29,83,565,40,black,rubber,cut=6)
    q.box(x,118,24,77,562,4,dark,black,cut=4)
    for i in range(3):
        y=95+i*23
        q.disc(x,y,10,557,rubber)
        q.disc(x,y,7,556,[(65,28,22),(14,50,31),(66,43,18)][i] if sign<0 else black,16,
               '' if sign<0 else ['RDY','AR','DISC'][i])
        q.box(x,y-9,20,3,549,10,black)
    p.box(sign*89,177,180,14,539,66,black)
    # Recess the demister slots into separate upper covers. Rounded
    # lips catch the sun, while the channel under each lip stays dark.
    x=sign*242
    p.box(x,169,78,7,520,73,black,rubber,cut=2)
    p.box(x,169,74,4,518,3,dark,black,cut=1)
    for i in range(7):
        u=sign*(215+i*9)
        p.box(u,165.5,6,1.5,530,22,rubber)
        p.box(u,164.5,1,1.6,530,22,panel)
    for dx in (-31,31):
        p.screw(x+dx,171,515)
    # Bolted flange along each side of the projector housing.
    x=sign*126
    p.box(x,160,27,13,475,100,dark,black,cut=3)
    p.box(x,159,21,9,473,3,black,rubber,cut=2)
    for z in (487,524,559):
        for r,y,finish in [(5,153.2,rubber),(3.9,152.9,alloy),(2,152.6,black)]:
            p.face([(x+r*math.cos(i*math.tau/12),y,z+r*math.sin(i*math.tau/12))
                    for i in range(12)],finish)
    p.box(sign*224,185,100,14,527,65,dark)
p.box(0,222,558,45,621,48,rubber)
p.box(0,172,243,31,474,94,black,cut=4)
# The combiner sits over the keypad. Reuse its surveyed clear aperture.
glass=runpy.run_path(str(Path(__file__).with_name('raptor-glass.py')))
mount=glass['build']()['hud_frame']
parts['hud_frame']=mount
# Recessed projector. The top face is visible in the neutral flying view.
for radius,y,paint in [(86,150,black),(82,149,rim),(80,148,rubber),(73,147,(26,45,48)),(67,146,(27,52,54))]:
    p.face([(radius*math.cos(i*math.tau/40),y,527+radius*.75*math.sin(i*math.tau/40))
            for i in range(40)],paint)
# Rounded combiner cradle, raised rails and an azimuth reference at the centre.
for i in range(32):
    def at(j,r,z):
        a=(j-16)*.049
        return (r*math.sin(a),282-r*math.cos(a),z)
    for r,s,z,w,paint in [(141,142,443,440,rim),(142,149,440,440,dark),
                          (149,152,440,444,panel),(152,152,444,463,black),(152,150,463,468,dark)]:
        p.face([at(i,r,z),at(i+1,r,z),at(i+1,s,w),at(i,s,w)],paint)
p.box(0,153,206,15,435,64,black,cut=5)
p.box(0,151,201,5,433,5,panel)
p.disc(0,151,14,429,black,28)
p.disc(0,151,12,427,alloy,28)
p.disc(0,151,9,426,(32,71,86),28)
p.box(0,145,1.8,7,425,2,ivory)
for side in (-1,1):
    for i in range(4):
        p.screw(side*(25+i*21),153,431)
    p.box(side*113,173,15,34,461,35,dark,cut=4)
# Close the footwells, leaving a recess ahead of the rudder pedals.
p.box(0,621,879,397,740,80,rubber)
p.box(0,590,378,220,531,90,rubber)
p.box(0,564,839,183,596,134,black)
for side in (-1,1):
    p.box(side*360,565,157,199,586,195,black)
    p.box(side*322,475,69,51,555,39,dark,cut=7)

# Two five-key-per-edge displays, warning scope, data window and side panels.
p=part('panel')
for side in (-1,1):
    x=side*220
    p.box(x,380,193,196,563,44,panel,cut=9)
    p.box(x,380,184,185,551,13,black,cut=7)
    # Four sloped walls meet the sunken glass. Keep the opening clear
    # at the design eye, even when looking across the opposite display.
    def frame_point(i,r,z):
        u,v=[(-1,-1),(1,-1),(1,1),(-1,1)][i%4]
        return (x+u*r,380+v*r,z)
    for outer,inner,front,back,finish in [
            (92,90,550,540,dark),(90,74,540,540,black),(74,73,540,539,rim),
            (73,72,539,539,panel),(72,68,539,546,rubber)]:
        for i in range(4):
            p.face([frame_point(i,outer,front),frame_point(i,inner,back),
                    frame_point(i+1,inner,back),frame_point(i+1,outer,front)],finish)
    screen('left' if side<0 else 'right',x,380,137,137,546)
    for k in range(-2,3):
        for s in (-1,1):
            for u,v in ((k*25,s*81),(s*81,k*25)):
                p.box(x+u,380+v,16,16,538,4,rubber,cut=2)
                p.box(x+u,380+v,13,13,536,3,rim,black,cut=2)
                p.box(x+u,380+v,11,11,534,2,ivory,alloy,cut=1)
    for u in (-80,80):
        for v in (-80,80): p.screw(x+u,380+v,538)
    p.box(side*361,415,78,230,568,45,panel,cut=10)
    for i in range(3):
        y=352+i*68
        if side>0:
            p.ring(361,y,26,554)
            engines=parts['screen_right']
            if i==0:
                engines.points=[(pos,n,(u,.33+.67*v)) for pos,n,(u,v) in engines.points]
            u=i/3
            engines.face([(335,y+26,560),(387,y+26,560),(387,y-26,560),(335,y-26,560)],black,
                         uv=[(u,.32),(u+.32,.32),(u+.32,0),(u,0)])
        else:
            p.box(-361,y,60,61,562,7,dark,cut=3)
            p.box(-361,y-16,46,14,560,3,black,text=['MASTER/ARM','LASER/ARM','ALT/FLAPS'][i])
            p.disc(-361,y+8,10,555,rubber)
            p.disc(-361,y+8,5,535,alloy,10,depth=22)
p.box(-207,236,150,94,571,36,dark,cut=6)
p.ring(-178,235,38,548)
p.disc(-178,235,38,556,(9,21,19),40)
for r in (14,26,34):
    for i in range(32):
        a=math.tau*i/32
        p.box(-178+r*math.sin(a),235+r*math.cos(a),1.2,1.2,555,1,(81,115,97))
for i in range(4):
    p.box(-254,206+i*20,35,17,564,8,black,text=['HAND/OFF','MODE','TGT/SEP','SYS/TEST'][i])
p.box(216,227,158,65,544,58,dark,cut=6)
p.box(216,227,150,57,540,5,black,cut=4)
p.box(216,198,155,5,521,24,black,rubber,cut=2)
for x in (143,289):
    for y in (204,250):
        p.screw(x,y,537)
p.box(216,227,138,47,541,4,(12,22,15))
# The upper strip of the left display texture feeds the separate data window.
display=parts['screen_left']
display.points=[(pos,n,(u,.26+.74*v)) for pos,n,(u,v) in display.points]
display.face([(148,248,539),(284,248,539),(284,206,539),(148,206,539)],black,
             uv=[(0,.24),(1,.24),(1,0),(0,0)])
p.box(206,272,144,30,549,55,dark)
for i in range(3):
    p.disc(156+i*49,272,14,545,rubber)
    p.disc(156+i*49,272,10,537,rim,12,depth=9)
    p.box(156+i*49,267,2,9,536,2,ivory)

p=part('pedestal')
p.box(0,486,242,384,538,130,black,cut=12)
for x,y,r,key in [(-55,360,45,'upfront_l'),(55,360,45,'upfront_r'),(0,473,52,'main'),(0,596,51,'lower')]:
    p.box(x,y,2*r+18,2*r+18,527,12,panel,cut=7)
    for a in (-1,1):
        for b in (-1,1): p.screw(x+a*(r+1),y+b*(r+1),522)
    p.ring(x,y,r,512)
    screen(key,x,y,2*r,2*r,520)
for side in (-1,1):
    for i in range(2):
        x,y=side*88,471+i*121
        p.box(x,y,46,112,529,10,dark,cut=4)
        if i==0:
            p.box(x,y,42,87,525,5,rim,cut=3)
            p.box(x,y,40,85,523,3,rubber,cut=3)
            for dy in (-48,48): p.screw(x,y+dy,525)
            continue
        for j in range(3):
            p.box(x,y+30*(j-1),35,23,525,5,black,cut=3)
            p.disc(x,y+30*(j-1),7,514,rim,12,depth=12)

# Left auxiliary console under the display. Drop the front edge towards
# the seat, independently of the steeper centre instrument pedestal.
p=parts['panel']
base=len(p.points)
# Clear the left ejection grip in both handle positions at the design eye.
outboard=14
gear_lamps=[(-336,501),(-351,518),(-321,518)]
p.box(-312,556,156,158,548,63,black,cut=10)
p.box(-312,556,150,151,545,5,rim,cut=7)
p.box(-312,556,147,148,543,3,dark,cut=6)
for x in (-378,-246):
    for y in (492,618): p.screw(x,y,540)
# Wheel-shaped gear handle in a slotted gate with a striped release.
p.box(-284,547,49,116,540,4,black,cut=4)
p.box(-283,544,17,91,537,4,rubber,cut=6)
for x in (-294,-272): p.box(x,544,2,85,535,4,rim)
lever=part("undercarriage_handle")
lever.box(-283,503,9,12,511,27,alloy,cut=2)
lever.box(-283,503,25,26,505,17,ivory,rim,cut=5)
for x in (-292,-289,-277,-274): lever.box(x,503,1,22,504,2,rim)
p.box(-284,606,29,13,530,14,black,cut=2)
for j in range(4):
    x=-298+7*j
    p.plate([(x,611),(x+4,601),(x+7,601),(x+3,611)],529,2,(66,43,18))
# Recessed indicators, guarded switch and knurled controls.
for x,y in gear_lamps:
    p.disc(x,y,9,539,black)
for x in (-363,-325):
    for y in (551,597):
        p.box(x,y,35,42,540,4,black,cut=3)
        p.disc(x,y,12,537,rim,8)
        p.disc(x,y,9,534,rubber)
        if y==551:
            p.disc(x,y,4,516,alloy,10,depth=19)
            p.disc(x,y,5,510,ivory,10,depth=7)
        else:
            p.disc(x,y,10,520,dark,12,depth=16)
            p.box(x,y-4,2,10,519,2,ivory)
for x in (-378,-348): p.box(x,551,3,38,514,28,rim)
# The handle shares the console slope, but travels independently.
# Allocate its own attributes before repacking all mesh buffers.
panel_node=next(n for n in scene['nodes'] if n['name']=='panel')
lever_mesh=deepcopy(scene['meshes'][panel_node['mesh']])
lever_mesh['name']='undercarriage_handle'
primitive=lever_mesh['primitives'][0]
for fields,key in [(primitive,'indices')]+[(primitive['attributes'],key) for key in ('POSITION','NORMAL','TEXCOORD_0')]:
    accessor=scene['accessors'][fields[key]].copy()
    view=scene['bufferViews'][accessor['bufferView']].copy()
    accessor['bufferView']=len(scene['bufferViews'])
    scene['bufferViews'].append(view)
    fields[key]=len(scene['accessors'])
    scene['accessors'].append(accessor)
scene['scenes'][0]['nodes'].append(len(scene['nodes']))
scene['nodes'].append(dict(mesh=len(scene['meshes']),name='undercarriage_handle'))
scene['meshes'].append(lever_mesh)
for p,start in [(p,base),(lever,0)]:
    for i in range(start,len(p.points)):
        (x,y,z),n,uv=p.points[i]
        a,b,c=n
        normal=(a,b-.28*c,c)
        p.points[i]=((x+outboard*.001,y,z+.28*(y+.48)),tuple(v/math.hypot(*normal) for v in normal),uv)

# Separate lenses take their light from the top edge of the attitude tile.
display=parts['screen_main']
display.points=[(pos,n,(u,.14+.86*v)) for pos,n,(u,v) in display.points]
for i in range(3):
    x,y,z=-225,95+i*23,554
    u=i/3
    display.face([(x-7,y+7,z),(x+7,y+7,z),(x+7,y-7,z),(x-7,y-7,z)],black,
                 uv=[(u,.13),(u+.13,.13),(u+.13,0),(u,0)])
for x,y in gear_lamps:
    # Three inset lenses share a patch beside the last indexer lamp.
    # Pre-tilt their vertices to the auxiliary console before fitting the panel.
    lens=parts['screen_main']
    circle=[(math.cos(-j*math.tau/16),math.sin(-j*math.tau/16)) for j in range(16)]
    lens.face([(x-outboard+6*u,y+6*v,538-.28*(y+6*v-480)) for u,v in circle],black,
              uv=[(.90+.058*u,.065+.058*v) for u,v in circle])
# Use the two vacant strips beside the first two lamps. Rotate each
# strip in the texture so the long axis has 95 independent samples.
for i,x in enumerate((-88,88)):
    u=i/3+.233
    display.face([(x-19,512,522),(x+19,512,522),(x+19,430,522),(x-19,430,522)],black,
                 uv=[(u+.093,.022),(u+.093,.108),(u-.093,.108),(u-.093,.022)])
# Replace only the fixed front panel. Keep the existing animated hands, seat,
# optical path, switches on the consoles, pilot and exterior attachment points.
changes={}
for node in scene['nodes']:
    if node['name'] not in parts: continue
    node.pop('translation',None)
    obj=scene['meshes'][node['mesh']]
    mesh=obj['primitives'][0]
    obj['primitives']=[mesh]
    mesh['attributes'].pop('TANGENT',None)
    name=node['name']
    part_mesh=parts[name]
    def fit(pos):
        x,y,z=pos
        if name=='icp':
            return x*.94,y*.86-.031,z+.013
        if name=='screen_main' and y>-.15: return pos
        if name in ('panel','pedestal','undercarriage_handle') or name.startswith('screen_'):
            # Lean the lower stack toward the pilot so that the dials read round.
            return x,y*.93-.040,z+(y+.27)*.42
        return pos
    if name!='hud_frame':
        def facing(n):
            if name not in ('panel','pedestal','undercarriage_handle') and not name.startswith('screen_'): return n
            a,b,c=n
            out=(a,(b-.42*c)/.93,c)
            return tuple(i/math.hypot(*out) for i in out)
        part_mesh.points=[(fit(pos),n if name=='screen_main' and pos[1]>-.15 else facing(n),uv)
                          for pos,n,uv in part_mesh.points]
    for key,rows in part_mesh.arrays().items():
        index=mesh['indices'] if key=='indices' else mesh['attributes'][key]
        ac=scene['accessors'][index]
        ac['count']=len(rows)
        if key=='POSITION':
            for field,fn in [('max',max),('min',min)]:
                ac[field]=[round(fn(col),7) for col in zip(*rows)]
            if node['name'].startswith('screen_'):
                node['extras']['size_m']=[round(max(c)-min(c),7) for c in list(zip(*rows[:4]))[:2]]
        pack=struct.Struct('<'+('H' if key=='indices' else 'f')*len(rows[0])).pack
        changes[ac['bufferView']]=b''.join(pack(*row) for row in rows)
# Repack referenced attributes, without disturbing the other meshes or their indices.
out,accessors,views = bytearray(),[],[]
def copy(old):
    ac = scene['accessors'][old].copy()
    n = ac['bufferView']
    view = scene['bufferViews'][n].copy()
    offset = view.get('byteOffset',0)
    block = changes.get(n,body[offset:offset+view['byteLength']])
    ac['bufferView'] = len(views)
    view.update(byteOffset=len(out),byteLength=len(block))
    out.extend(block)
    out.extend(bytes(-len(out)%4))
    views.append(view)
    accessors.append(ac)
    return len(accessors)-1
for mesh in scene['meshes']:
    for p in mesh['primitives']:
        # The game computes its own tangent space. Keep just the inputs.
        p['attributes'].pop('TANGENT',None)
        p['attributes']={name:copy(old) for name,old in p['attributes'].items()}
        p['indices']=copy(p['indices'])
scene.update(bufferViews=views,accessors=accessors,buffers=[dict(byteLength=len(out))])
meta=json.dumps(scene,separators=(',',':')).encode()
meta+=b' '*(-len(meta)%4)
result=struct.pack('<4sIII4s',b'glTF',2,28+len(meta)+len(out),len(meta),b'JSON')+meta
result+=struct.pack('<I4s',len(out),b'BIN\0')+out
(dest/'cockpit.glb').write_bytes(result)
for name,atlas in [('color',colour),('detail',detail)]:
    atlas.save(dest/f'cockpit_{name}.webp', lossless=True,exact=True,method=1)
print(len(result),len(swatches),'finishes')
