from roads import *

def colors(h,c,shade=True):
    palette = np.array([[183,181,150],[80,118,99],[63,119,91],[49,97,73],[184,171,105],[208,165,116]],'f')
    rgb = np.stack([np.interp(c,np.arange(6),v) for v in palette.T],-1)
    snow = smooth((h-650-420*c)/500)
    rock = smooth((h-320-240*c)/700)
    rgb = blend(rgb,[142,126,112],rock[...,None])
    rgb = blend(rgb,[241,244,249],snow[...,None])
    if shade:
        north,east = np.gradient(h,30)
        light = (.8+.55*(east-north))/np.sqrt(1+east**2+north**2)
        rgb *= np.clip(light,.34,1.32)[...,None]
    rgb[h==0] = [121,178,195]
    return np.clip(rgb,0,255).astype('B')

def map_image(h,c,main,alt,south):
    im = Image.new("RGB",h.shape)
    for start in range(0,4096,128):
        span = slice(start,start+128)
        im.paste(Image.fromarray(colors(h[span],c[span])),(0,start))
    im = im.transpose(Image.Transpose.FLIP_TOP_BOTTOM).resize((2400,2400),Image.Resampling.LANCZOS)
    draw = ImageDraw.Draw(im)
    def pos(p):
        return tuple((p*[1,-1]+61.44)*2400/122.88)
    ink = '#16313c'
    paper = '#fff9e6'
    for xy,deck,ends,dist,_ in [alt,south,main]:
        path = list(map(pos,xy))
        draw.line(path,ink,10)
        draw.line(path,paper if xy is main[0] else '#e7b66c',5)
    xy,deck,ends,dist,_ = main
    a,b = np.load(out/'main.npz')['ferry']
    for j in range(a,b,24):
        draw.line(list(map(pos,xy[j:min(j+13,b)])),'#286584',8)
    for i,(a,b) in enumerate(zip(ends,ends[1:])):
        x,y = pos(xy[(a+b)//2])
        label = f'{(dist[b]-dist[a])*.75:.1f}'
        draw.text((x-25,y+24),label,ink,font=ImageFont.load_default(28),anchor='mm',stroke_width=5,stroke_fill=paper)
    for i,(name,*_) in enumerate(places):
        x,y = pos(xy[ends[i]])
        draw.ellipse((x-10,y-10,x+10,y+10),ink,paper,3)
        right = i in [0,1,3,5,7,9]
        draw.text((x+23 if right else x-23,y),name,ink,font=ImageFont.load_default(40),
                  anchor='lm' if right else 'rm',stroke_width=6,stroke_fill=paper)
    draw.text((115,1900),'PACIFIC',ink,font=ImageFont.load_default(100))
    draw.text((120,2030),'Travel time in minutes   /   80 km/h',ink,font=ImageFont.load_default(35))
    draw.text((120,2100),'Gold   /   Inland route      Blue   /   Ferry',ink,font=ImageFont.load_default(35))
    im.save(out/'map.png')

if __name__ == '__main__':
    h,main,alt,south = build()
    c = np.load(root/'zones.npy')
    Image.fromarray(np.rint(c*51).astype('B')).save(out/'climate.png')
    map_image(h,c,main,alt,south)
