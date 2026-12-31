from pictures import *

def view(name, eye, target, lift, pitch):
    h = np.load(out/'heights.npy',mmap_mode='r')
    c = np.load(root/'zones.npy',mmap_mode='r')
    eye = np.array(eye,float)
    z = read(h,eye[None,:])[0] + lift
    forward = target-eye
    forward /= np.linalg.norm(forward)
    side = forward[::-1]*[1,-1]
    rays = (np.arange(1280)-639.5)/1050
    directions = forward + rays[:,None]*side
    sky = blend(np.array([105,164,203]),np.array([226,235,240]),np.linspace(0,1,720)[:,None])
    image = np.broadcast_to(sky[:,None,:],(720,1280,3)).copy()
    bottom = np.full(1280,720)
    from scipy.spatial import cKDTree
    road = np.load(out/'main.npz')
    tree = cKDTree(road['xy'])
    for distance in np.geomspace(.025,40,850):
        xy = eye + directions*distance
        height = read(h,xy)
        top = np.clip(360+pitch-1.05*(height-z)/distance,0,720).astype(int)
        visible = top<bottom
        if not visible.any():
            continue
        uv = xy[visible]
        levels = height[visible]
        zone = read(c,uv)
        color = colors(levels,zone,False)
        # Use actual east slope rather than adjacent rays.
        east = (read(h,uv+[.03,0])-read(h,uv-[.03,0]))/60
        north = (read(h,uv+[0,.03])-read(h,uv-[0,.03]))/60
        normal = (.82+.6*(east-north))/np.sqrt(1+east**2+north**2)
        color = color.astype(float)*np.clip(normal,.4,1.3)[:,None]/.8
        color[levels==0] = [79,153,176]
        gap,index = tree.query(uv)
        pavement = (gap<.019) & (abs(road['deck'][index]-levels)<3) & (levels>0)
        color[pavement] = [92,89,85]
        color = blend(color,[209,225,236],1-np.exp(-distance/23))
        for col,shade in zip(np.flatnonzero(visible),color):
            image[top[col]:bottom[col],col] = shade
        bottom[visible] = top[visible]
    Image.fromarray(np.clip(image,0,255).astype('B')).save(out/f'{name}.png')

if __name__ == '__main__':
    view('arm',[-25,29.3],[-19,32],65,50)
    view('fjord',[-18.6,18],[-17,25],85,35)
    view('volcano',[-4,5],[12,13],65,120)
    view('strait',[23.5,-13.1],[27,-14],40,0)
    view('cliff',[27.1,-23.9],[28,-30],65,15)
    view('basin',[52,-26],[44,-20],110,35)
