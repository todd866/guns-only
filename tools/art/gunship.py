"""Original tandem helicopter. Run beside f15.py with NumPy and Pillow. Metres right, up, forward."""
import numpy as np
from PIL import Image, ImageDraw
import f15 as g
from f15 import OUT, part, loft, plate, box, tube

g.PALETTE['green'] = (60,70,56)

def paint():
    rng = np.random.default_rng(64)
    img = Image.new('RGBA',(1024,1024),(62,72,60,215))
    d = ImageDraw.Draw(img)
    for x in (256,768):
        for lane in range(-4,4):
            u = x+lane*36
            y = int(rng.integers(30,75))
            while y < 1024:
                h = int(rng.integers(35,93))
                c = int(rng.integers(-7,7))
                d.rounded_rectangle((u,y,u+36,y+h),4,(62+c,72+c,60+c,213+c),(39,47,38,224))
                d.line((u+2,y+5,u+2,y+h-5),(79,85,72,205))
                for v in range(y+5,y+h-3,6):
                    d.point((u+33,v),(134,137,112,185))
                if h>65:
                    d.rounded_rectangle((u+6,y+9,u+29,y+42),4,outline=(48,58,50,222))
                    d.line((u+12,y+14,u+20,y+14),(147,146,119,197),2)
                y += h
        for y in range(421,612,10):
            d.line((x-30,y,x-30,y+6),(175,166,123,206),2)
    a = np.array(img)
    a[:,:,:3] = np.clip(a[:,:,:3].astype(float)+rng.normal(0,2,(1024,1024,1)),0,255)
    b = np.full_like(a,[128,128,255,0])
    for i,(name,col) in enumerate(g.PALETTE.items()):
        a[:24,i*24:i*24+24] = (*col,int(g.ROUGH[name]*255))
        b[:24,i*24:i*24+24,3] = int(g.METAL.get(name,0)*255)
    for name,pixels in [('color',a),('detail',b)]:
        Image.fromarray(pixels).save(OUT/f'gunship_{name}.webp',exact=True,quality=91)

def oval(x,y,z,w,h,r,c='side'):
    loft([(z+r*np.cos(t),x,y,w*np.sin(t),h*np.sin(t)) for t in np.linspace(0,np.pi,g.sides//2+2)],g.sides,c)

def cabin():
    # A narrow, stepped roof above the two seats. Glazing has a separate frame on each facet.
    stations = [(4.35,.35,-.18),(3.48,.46,.74),(2.57,.48,.76),(1.94,.48,1.20),(.85,.46,1.17),(.41,.44,.68)]
    def pane(p):
        plate(p,(.002,.003,.002),'glass')
        if g.level: return
        for a,b in zip(p,p[1:]+p[:1]):
            tube(a,b,.037,'green',6)
    for (z,w,y),(a,b,h) in zip(stations,stations[1:]):
        pane([(-w,y,z),(w,y,z),(b,h,a),(-b,h,a)])
        for s in (-1,1):
            pane([(s*w,y,z),(s*b,h,a),(s*.57,-.24,a),(s*.57,-.24,z)])
    if g.level: return
    for z,y in ((1.35,.80),(2.98,.37)):
        box(0,y-.42,z-.21,.34,.47,.12,'rubber')
        oval(0,y-.05,z,.19,.22,.21,'green')
        oval(0,y-.05,z+.13,.18,.12,.13,'visor')

def outside():
    part('loc_eye',(0,.79,1.47))
    if g.level==0:
        part('loc_light_red',(-2.83,-.31,.1))
        part('loc_light_green',(2.83,-.31,.1))
        part('loc_light_white',(0,2.06,-8.97))
    part('body')
    loft([(z,0,y,w,h) for z,y,w,h in [
        (5.1,-.38,.05,.05),(4.62,-.34,.42,.29),(3.9,-.47,.56,.47),(2.7,-.46,.63,.54),
        (1,-.39,.74,.72),(.36,-.12,.84,1.02),(-.7,-.06,.87,1.07),(-2,.06,.65,.82),
        (-3.4,-.03,.39,.47),(-6.5,-.21,.23,.28),(-8.9,-.27,.16,.2),(-9.24,-.25,.03,.04)]],g.sides,'side')
    if g.level==2:
        loft([(4.3,0,-.2,.3,.04),(3,0,.2,.61,.55),(1.2,0,.36,.62,.86),(.45,0,.31,.48,.54)],5,'glass')
    else:
        cabin()
    loft([(.86,0,.78,.26,.1),(.48,0,.94,.52,.33),(-.74,0,.88,.58,.34),(-1.9,0,.65,.32,.13)],g.sides)
    if not g.level:
        for x in (-.43,.43):
            tube((x,-.73,-.03),(x*1.35,-1.23,.1),.039,'burnt')
            tube((x*1.35,-1.23,.1),(x*1.35,-1.23,-.52),.029,'steel')
        tube((0,.98,-1.0),(0,1.43,-1.27),.04,'rubber',end=.012)
        for y,r in [(1.26,.32),(1.45,.29),(1.63,.24)]:
            tube((0,y,.373),(0,y+.063,.373),r,'burnt')
        for z in (-4.2,-4.29,-4.38):
            tube((0,-.5,z),(0,.4,z),.023,'steel')
        oval(0,1.96,-8.97,.085,.081,.083,'red')
    for s in (-1,1):
        loft([(z,s*x,y,w,h) for z,x,y,w,h in [(3.94,.52,-.54,.02,.02),(3.42,.61,-.51,.21,.23),
             (1.3,.74,-.45,.31,.34),(-1,.74,-.39,.31,.36),(-2.87,.42,-.22,.04,.06)]],g.sides,'side')
        loft([(z,s*1.03,y,w,h) for z,y,w,h in [(.73,.41,.32,.33),(.47,.42,.47,.49),
            (-1.28,.45,.51,.51),(-2,.43,.45,.36),(-2.75,.39,.43,.18)]],g.sides,'side')
        tube((1.03*s,.41,.72),(1.03*s,.41,.77),.32,'rubber')
        oval(1.03*s,.41,.76,.17,.17,.24,'burnt')
        box(1.03*s,.39,-2.76,.43,.17,.08,'bronze')
        box(1.03*s,.39,-2.86,.39,.12,.025,'hot')
        plate([(s*.74,-.22,.32),(s*2.72,-.31,-.06),(s*2.72,-.31,-.95),(s*.74,-.22,-1.23)],(0,.067,0))
        for x in (1.43,2.24):
            box(s*x,-.47,-.51,.075,.19,.34,'green')
            box(s*x,-.68,-.52,.11,.036,.52,'burnt')
        box(s*2.73,-.31,-.48,.06,.09,.62,'green')
        oval(s*2.78,-.31,.1,.047,.045,.055,'red' if s<0 else 'jade')
        if g.level==0:
            for i in range(11):
                tube((s*1.49,.34,-1.26+i*.064),(s*1.47,.57,-1.19+i*.064),.023,'rubber',5)
            for z in (1.32,2.91):
                tube((s*.78,-.55,z),(s*1.08,-.85,z),.032,'burnt')
                tube((s*1.08,-.85,z),(s*1.08,-.85,z+.44),.029,'steel')
                tube((s*1.08,-.85,z+.44),(s*.78,-.55,z+.44),.032,'burnt')
    plate([(0,-.28,-7.42),(0,.16,-7.72),(0,1.98,-8.51),(0,2.05,-9.25),(0,-.38,-9.06)],(.105,0,0),'side')
    tube((0,1.76,-8.7),(-.43,1.76,-8.7),.12,'green')
    part('tailplane',(0,-.08,-8.1))
    plate([(-1.72,-.06,-7.83),(1.72,-.06,-7.83),(1.62,-.06,-8.77),(-1.62,-.06,-8.77)],(0,.044,0))
    part('optics',(0,-.32,4.52))
    oval(0,-.42,4.84,.48,.41,.44,'green')
    oval(0,.03,4.68,.31,.28,.31,'burnt')
    for x,y,z,r in [(-.19,-.4,5.19,.18),(.21,-.4,5.19,.135),(0,.06,4.94,.16)]:
        tube((x,y,z-.11),(x,y,z+.08),r,'steel')
        tube((x,y,z+.08),(x,y,z+.09),r*.84,'visor')
    part('mount',(0,-.92,2.82))
    tube((0,-.86,2.82),(0,-1.27,2.82),.25,'green')
    box(0,-1.33,2.82,.14,.12,.48,'burnt')
    tube((0,-1.33,3.2),(0,-1.33,4.76),.046,'rubber')
    tube((0,-1.33,4.68),(0,-1.33,4.89),.075,'burnt')
    for s,name in [(-1,'main_l'),(1,'main_r'),(0,'tail')]:
        x,y,z,r = (1.351*s,-1.611,1.485,.32) if s else (0,-1.72,-7.334,.19)
        part('leg_'+name,(x, -.55 if s else -.36,z))
        if s:
            if not g.level:
                tube((s*.82,-.51,z),(x,y,z),.082,'steel',end=.049)
            for k in (-1,1):
                tube((s*.74,-.55,z+k*.54),(x,y,z),.059,'green',end=.042)
        else:
            # One short leg under the boom, a little ahead of the wheel, and the arm the wheel trails on.
            tube((0,-.36,z+.24),(0,-1.24,z+.2),.1,'green',end=.075)
            tube((0,-1.2,z+.2),(0,-1.44,z+.19),.05,'steel')
            for k in (-1,1):
                tube((k*.055,-1.42,z+.2),(k*.15,y,z),.036,'green',end=.03)
            if not g.level:
                tube((0,-.34,z-.34),(0,-1.1,z+.16),.034,'steel')
        part('wheel_'+name,(x,y,z))
        for w,radius,c in [(.112,r,'rubber'),(.12,r*.58,'green'),(.127,r*.29,'steel')]:
            if g.level and c!='rubber': continue
            tube((x-w,y,z),(x+w,y,z),radius,c)
    part('mast')
    tube((0,.72,.373),(0,2.24,.373),.143,'burnt')
    oval(0,2.38,.373,.67,.24,.67,'green')
    part('rotor',(0,1.697,.373),(0,1,0),360)
    def at(r,w=0):
        return (r*np.sin(t)+w*np.cos(t),1.697+.052*r*np.cos(t),.373-r*np.cos(t)+w*np.sin(t))
    for i in range(4):
        t = i*np.pi/2
        tube(at(0),at(1.22),.091,'steel',end=.067)
    for i in range(4):
        t = i*np.pi/2
        part('blade_'+str(i+1),at(.38))
        plate([at(1,-.2),at(1,.2),at(6.91,.27),at(7.31,.1),at(7.31,-.29)],(0,.024,0),'burnt')
    hub = next(n for n in g.nodes if n['name']=='rotor')
    hub['children'] = list(range(len(g.nodes)-4,len(g.nodes)))
    for i in hub['children']:
        g.nodes[i]['translation'] = list(np.subtract(g.nodes[i]['translation'],hub['translation']))
    part('tail_rotor',(-.42,1.76,-8.7),(1,0,0),360)
    for t in (0,55):
        a,b = np.cos(np.radians(t)),np.sin(np.radians(t))
        plate([(-.42,1.76+a*r-b*w,-8.7+b*r+a*w) for r,w in [(-1.4,-.11),(1.4,-.11),(1.4,.11),(-1.4,.11)]],(.023,0,0),'burnt')

def inside():
    # Pilot eye is the origin. The lower station is 1.51 m ahead.
    part('frame')
    for s in (-1,1):
        for z,y,a,b in [(-.55,.37,.45,.37),(.45,.37,1.12,-.05),(1.12,-.05,2,-.05),(2,-.05,2.93,-.9)]:
            tube((s*.44,y,z),(s*.44,b,a),.034,'burnt')
            tube((s*.47,y,z),(s*.47,b,a),.019,'green')
        for z,y in ((.44,.37),(1.12,-.05),(2,-.05)):
            tube((s*.44,y,z),(s*.54,-1,z),.032,'rubber')
            for k in range(6):
                tube((s*(.44+.012*k/(1+y)),y-.12*k,z-.033),(s*(.44+.012*k/(1+y)),y-.12*k,z-.04),.008,'steel',5)
        tube((s*.52,-.32,-.5),(s*.52,-.46,1.12),.066,'burnt')
    for z,y in ((.45,.37),(1.12,-.05),(2,-.05)):
        tube((-.45,y,z),(.45,y,z),.035,'green')
    tube((-.45,-.91,2.93),(.45,-.91,2.93),.037,'green')
    part('helmet',(0,0,0))
    oval(0,-.38,1.51,.18,.21,.21,'green')
    tube((-.14,-.27,1.38),(.14,-.27,1.38),.012,'bronze')
    tube((-.17,-.38,1.5),(.17,-.38,1.5),.09,'rubber')
    box(0,-.51,1.29,.21,.17,.054,'rubber')
    for x in (-.16,.16):
        tube((x,-.69,1.27),(x,-.38,1.27),.02,'burnt')
    tube((-.158,-.275,1.49),(.158,-.275,1.49),.038,'burnt')
    part('panel')
    box(0,-.46,.86,.49,.25,.07,'rubber')
    box(0,-.204,.82,.49,.018,.1,'burnt')
    tube((-.49,-.19,.72),(.49,-.19,.72),.022,'rubber')
    for side in (-1,1):
        x = side*.255
        box(x,-.398,.77,.186,.176,.027,'burnt')
        for i in range(-3,4):
            for e in (-1,1):
                box(x+e*.165,-.398+i*.041,.734,.013,.012,.013,'rubber')
                box(x+i*.043,-.398+e*.158,.734,.015,.011,.013,'rubber')
                box(x+i*.043,-.398+e*.158,.72,.006,.0015,.002,'ivory')
        for k in (-1,1):
            tube((x+k*.15,-.55,.74),(x+k*.15,-.55,.705),.021,'steel',8,end=.017)
        part('screen_left' if side<0 else 'screen_main')
        g.mesh([(x+u*.145,-.398+v*.143,.739) for u,v in [(-1,1),(1,1),(1,-1),(-1,-1)]],[(0,1,2),(0,2,3)])
        g.groups[-1]['skin'][0][2][:] = [(0,0),(1,0),(1,1),(0,0),(1,1),(0,1)]
        part('console_'+str(side))
        for i in range(6):
            box(side*.025,-.29-i*.04,.763,.019,.016,.034,'burnt')
            box(side*.025,-.29-i*.04,.727,.01,.004,.002,'jade' if i<2 else 'steel')
    for node in g.nodes[g.nodes.index(next(n for n in g.nodes if n['name']=='panel')):]:
        node['translation'][1] -= .049
    for side in (-1,1):
        right = side>0
        x = .065 if right else -.33
        part('stick' if right else 'lever',(x,-.545,.58))
        tube((x,-.545,.58),(x,-.355,.51),.019,'steel')
        tube((x,-.45,.535),(x,-.312,.52),.029,'rubber')
        oval(x,-.31,.52,.039,.037,.036,'burnt')
        tube((x,-.307,.49),(x,-.307,.476),.013,'red',8)
        oval(x+side*.033,-.397,.498,.054,.072,.062,'green')
        for i in range(4):
            tube((x-side*.024,-.358-i*.023,.485),(x+side*.044,-.365-i*.023,.461),.014,'green',7)
        tube((x+side*.044,-.427,.477),(x+side*.18,-.63,.19),.064,'green',end=.09)
        tube((x+side*.044,-.427,.477),(x+side*.064,-.464,.43),.068,'burnt')
    part('grips')
    box(0,-.93,2.21,.446,.214,.08,'rubber')
    tube((-.45,-.715,2.13),(.45,-.715,2.13),.019,'burnt')
    for s in (-1,1):
        x = s*.19
        tube((x,-.95,2.04),(x,-.74,2.07),.03,'burnt')
        oval(x,-.734,2.07,.05,.04,.05,'green')
        oval(x,-.733,2.023,.015,.015,.015,'red')
        oval(x+s*.036,-.825,2.035,.05,.07,.058,'green')
        for i in range(4):
            tube((x-s*.026,-.784-i*.023,2.025),(x+s*.046,-.791-i*.023,1.998),.0135,'green',7)
        tube((x+s*.03,-.79,2.03),(x-s*.004,-.752,2.018),.015,'green',7)
        tube((x+s*.05,-.86,2.01),(x+s*.19,-1.07,1.74),.06,'green',end=.088)
        tube((x+s*.05,-.86,2.01),(x+s*.082,-.908,1.948),.065,'burnt')
    for x in (-.34,.34):
        box(x,-.936,2.119,.067,.14,.015,'burnt')
        for k in range(4):
            box(x,-.84-k*.06,2.091,.033,.015,.017,'green')
            tube((x,-.84-k*.06,2.08),(x,-.83-k*.06,2.05),.01,'steel')
    box(0,-.832,2.1,.137,.128,.04,'burnt')
    for k in (-1,1):
        box(0,-.832+k*.117,2.052,.137,.011,.014,'rubber')
        box(k*.126,-.832,2.052,.011,.128,.014,'rubber')
        for i in range(-2,3):
            box(i*.042,-.832+k*.117,2.036,.011,.006,.003,'steel')
    part('screen_right')
    g.mesh([(u*.112,-.832+v*.103,2.056) for u,v in [(-1,1),(1,1),(1,-1),(-1,-1)]],[(0,1,2),(0,2,3)])
    g.groups[-1]['skin'][0][2][:] = [(0,0),(1,0),(1,1),(0,0),(1,1),(0,1)]
    part('sill')
    tube((-.19,-.934,2.04),(.19,-.934,2.04),.023,'steel')

def build(name,level,draw):
    g.nodes,g.groups,g.level,g.sides = [],[],level,[12,7,5][level]
    draw()
    g.write_glb(OUT/f'gunship_{name}.glb')

if __name__ == '__main__':
    paint()
    import gunship_cockpit
    gunship_cockpit.main()
    for i in range(3):
        build(f'lod{i}',i,outside)
