//! The resort keeps the static mountain on the GPU across laps and both views.
use crate::{Camera, gpu::{Gpu, Target, DEPTH_FORMAT}, upload, wgpu};
use wgpu::util::DeviceExt;
use std::sync::Arc;
use guns_core::{V3,v3,math};

struct Tile {
    end:u32,
    centre:V3,
    half:V3,
}

impl Tile {
    fn bounds(vertices:&[Vertex],end:u32)->Self {
        let mut lo=[f32::INFINITY;3];
        let mut hi=[f32::NEG_INFINITY;3];
        for [p,_,_] in vertices {
            for d in 0..3 {
                lo[d]=lo[d].min(p[d]);
                hi[d]=hi[d].max(p[d]);
            }
        }
        let vec=|[x,y,z]:[f32;3]|v3(x.into(),y.into(),z.into());
        let (a,b)=(vec(lo),vec(hi));
        Tile{end,centre:(a+b)*0.5,half:(b-a)*0.5}
    }

    fn visible(&self,eye:V3,planes:&[V3;5])->bool {
        let p=self.centre-eye;
        // Support point of the box in each inward half-space. Keep a
        // one-metre guard at the boundary for float projection error.
        planes.iter().all(|n|p.dot(*n)+self.half.dot(v3(n.x.abs(),n.y.abs(),n.z.abs()))>= -1.)
    }
}

fn planes(camera:&Camera,aspect:f64)->[V3;5] {
    let f=camera.att.forward();
    let r=camera.att.right();
    let u=camera.att.up();
    let y=f*math::tan(camera.fov_y*0.5);
    let x=y*aspect;
    [f,x+r,x-r,y+u,y-u]
}


fn ranges(tiles:&[Tile],first:u32,end:u32,camera:&Camera,aspect:f64,mut emit:impl FnMut(std::ops::Range<u32>)) {
    let clip=planes(camera,aspect);
    let (mut start,mut cursor)=(first,first);
    for tile in tiles {
        if !tile.visible(camera.eye,&clip) {
            if start<cursor {emit(start..cursor);}
            start=tile.end;
        }
        cursor=tile.end;
    }
    if start<end {emit(start..end);}
}

type Vertex=[[f32;3];3];

/// One cross section of the soft shadow under a running base, in metres.
#[derive(Clone,Copy)]
pub struct ShadeRow {
    pub ends:[V3;2],
    pub width:f32,
    pub gaps:[f32;2],
    pub fade:f32,
}
#[derive(Default)]
pub struct Mesh(Vec<Vertex>,Vec<Tile>,Vec<Vertex>,Forest,Grid,Option<Window>,Vec<(V3,f32)>);

// Each moving mesh belongs to one camera. Opaque objects may still cast
// shadows into that pane from behind it. Match light_space in alpine.wgsl.
struct Window {
    eye:V3,
    clip:[V3;5],
    sun:V3,
    right:V3,
    up:V3,
}

impl Window {
    fn new(camera:&Camera,aspect:f64)->Self {
        let sun=v3(-0.844,0.435,0.314).unit();
        let right=V3::UP.cross(sun).unit();
        Self{eye:camera.eye,clip:planes(camera,aspect).map(V3::unit),sun,right,up:sun.cross(right)}
    }
    fn sees(&self,delta:V3,radius:f64)->bool {
        self.clip.iter().all(|&n|delta.dot(n)>= -radius-0.1)
    }
    fn casts(&self,d:V3,r:f64)->bool {
        // Include the snapped shadow origin and float rounding at the edges.
        d.dot(self.right).abs()<=16.5+r && d.dot(self.up).abs()<=16.5+r && d.dot(self.sun).abs()<=64.5+r
    }
}

// Grid vertices lead the static buffer. Only the snow uses indices. Scenery,
// the sky and the instanced crowns retain their absolute vertex offsets.
#[derive(Default)]
struct Grid {
    indices:Vec<u32>,
    tiles:Vec<Tile>,
    vertices:u32,
    relief:Option<Vec<u8>>,
    trees:Option<Vec<u8>>,
}

// Build the hardware mip chain once, on the CPU, so distant ridge samples
// keep their broad shape when the camera moves across the valley.
fn relief_levels<const N:usize>(base:&[u8])->Vec<Vec<u8>> {
    let mut levels=Vec::new();
    loop {
        let previous=levels.last().map_or(base,Vec::as_slice);
        if previous.len()<=N {break;}
        let side=(previous.len()/N).isqrt();
        let next_side=(side/2).max(1);
        let mut next=vec![0u8;next_side*next_side*N];
        for y in 0..next_side {
            for x in 0..next_side {
                let mut sum=[0u32;N];
                for oy in 0..2 { for ox in 0..2 {
                    let at=((y*2+oy)*side+(x*2+ox))*N;
                    for channel in 0..N {sum[channel]+=u32::from(previous[at+channel]);}
                }}
                let at=(y*next_side+x)*N;
                for channel in 0..N {next[at+channel]=((sum[channel]+2)/4) as u8;}
            }
        }
        levels.push(next);
    }
    levels
}

fn field<const N:usize>(gpu:&Gpu,name:&str,source:&[u8],format:wgpu::TextureFormat)->wgpu::TextureView {
    let levels=relief_levels::<N>(source);
    let sizes=std::iter::once(source).chain(levels.iter().map(Vec::as_slice)).map(|bytes| {
        let side=(bytes.len()/N).isqrt() as u32;
        (side,side,bytes)
    }).collect::<Vec<_>>();
    upload::picture(gpu,name,&sizes,format)
}

pub type SnowPoint=(V3,[f32;3],f32,f32);

type Instance=[[f32;4];2];
type Batch=(std::ops::Range<u32>,std::ops::Range<u32>);
#[derive(Default)]
struct Forest {
    stands:Vec<Vec<(V3,Instance)>>,
    shapes:Vec<[u32;3]>,
}

impl Forest {
    fn batches(&self,camera:&Camera,aspect:f64,instances:&mut Vec<Instance>)->Vec<Batch> {
        let clip=planes(camera,aspect).map(|n|n.unit());
        let mut draws=Vec::with_capacity(self.shapes.len()*2);
        instances.clear();
        for (stand,&[start,split,end]) in self.stands.iter().zip(&self.shapes) {
            let first=instances.len();
            let mut near=first;
            for &(root,mut tree) in stand {
                let h=f64::from(tree[0][3]);
                let offset=root+V3::UP*(0.5*h)-camera.eye;
                if clip.iter().any(|n|offset.dot(*n)< -h*0.95) {continue}
                // Keep the core at all distances. Tuck fine branches into
                // the crown before dropping their draw at 32 tree heights.
                let ratio=offset.length_sq()/(h*h);
                tree[1][3]=split as f32;
                instances.push(tree);
                if ratio<1024. {
                    let last=instances.len()-1;
                    instances.swap(near,last);
                    near+=1;
                }
            }
            let last=instances.len();
            if last>first {draws.push((start..split,first as u32..last as u32));}
            if near>first {draws.push((split..end,first as u32..near as u32));}
        }
        draws
    }
}
/// Surface finishes packed alongside local coordinates on the moving rider.
/// Keep the tags in step with the pattern cuts in alpine.wgsl.
#[derive(Clone,Copy)]
#[repr(u8)]
pub enum Fabric { Shell=8, Gauntlet, Knuckle, Hide, Finger, Jacket, Trousers,
    SkiBase, BoardBase, SkiTop, BoardTop, Steel, Sidewall, Rubber, Palm, ToeHousing, HeelLever, HeelTower }

impl guns_models::lodge::Mesh for Mesh {
    fn tri(&mut self, a: V3, b: V3, c: V3, rgb: [f32;3]) {
        self.tri(a,b,c,rgb);
    }
}

impl Mesh {
    /// Attach a 1024² RGBA relief field to the static mountain mesh.
    /// Physics continues to use the surveyed height field independently.
    pub fn ridge_relief(&mut self,rgba:Vec<u8>) {
        assert_eq!(rgba.len(),1024*1024*4);
        self.4.relief=Some(rgba);
    }
    /// Ground cover and sunlight intercepted by the spruce crowns.
    pub fn stand_shade(&mut self,rg:Vec<u8>) {
        assert_eq!(rg.len(),1024*1024*2);
        self.4.trees=Some(rg);
    }
    /// Start another moving stream using the existing allocation.
    pub fn begin_view(&mut self,camera:&Camera,aspect:f64) {
        self.reset_moving();
        self.5=Some(Window::new(camera,aspect));
    }
    fn reset_moving(&mut self) {
        debug_assert!(self.1.is_empty() && self.3.stands.is_empty() && self.4.indices.is_empty());
        self.0.clear();
        self.2.clear();
        self.5=None;
        self.6.clear();
    }

    /// A closed mitten shields the ski from light even under overcast skies.
    /// Keep its position with the articulated mesh through flips and spins.
    pub fn ski_palm(&mut self,centre:V3,reach:f32) {
        if reach>0. {self.6.push((centre,reach.min(1.)));}
    }

    fn palm_shadows(&self,eye:V3)->[[f32;4];4] {
        // Two riders can reach for both skis. In a crowd take the nearest
        // four hands separately in each pane, after all rider rotations.
        let mut out=[[0.;4];4];
        let mut far=[0.;4];
        for (i,&(p,amount)) in self.6.iter().enumerate() {
            let d=(p-eye).length_sq();
            // Fill the four places in order, then let a nearer hand take the furthest one's.
            let slot=if i<4 {i} else {
                let worst=(1..4).fold(0,|a,b|if far[b]>far[a] {b} else {a});
                if d>=far[worst] {continue}
                worst
            };
            let [x,y,z]=(p-eye).to_f32();
            far[slot]=d;
            out[slot]=[x,y,z,amount];
        }
        out
    }
    /// Opaque and translucent triangle lists in upload order.
    pub fn streams(&self)->[&[Vertex];2] {[&self.0,&self.2]}
    pub fn in_view(&self,centre:V3,radius:f64)->bool {
        self.5.as_ref().is_none_or(|w|w.sees(centre-w.eye,radius))
    }
    pub fn in_view_or_shadow(&self,centre:V3,radius:f64)->bool {
        self.5.as_ref().is_none_or(|w|{
            let d=centre-w.eye;
            w.sees(d,radius) || w.casts(d,radius)
        })
    }

    pub fn plant(&mut self,index:usize,p:V3,h:f64,yaw:f64,width:f64) {
        if index>=self.3.stands.len() {self.3.stands.resize_with(index+1,Vec::new);}
        let [x,y,z]=p.to_f32();
        self.3.stands[index].push((p,[[x,y,z,h as f32],
            [math::cos(yaw) as f32,math::sin(yaw) as f32,width as f32,0.]]));
    }
    /// Append reusable models after the sky, outside the ordinary tile draw.
    pub fn crown(&mut self,core:Mesh,detail:Mesh) {
        let start=self.0.len() as u32;
        self.0.extend(core.0);
        let split=self.0.len() as u32;
        self.0.extend(detail.0);
        self.3.shapes.push([start,split,self.0.len() as u32]);
    }

    /// Finish a spatially contiguous group. Leave the enclosing sky hull
    /// outside the groups so it draws for every seat.
    pub fn finish_tile(&mut self) {
        let start=self.1.last().map_or(self.4.vertices,|t|t.end) as usize;
        if start==self.0.len() {return}
        self.1.push(Tile::bounds(&self.0[start..],self.0.len() as u32));
    }

    fn visible(&self,camera:&Camera,aspect:f64,emit:impl FnMut(std::ops::Range<u32>)) {
        let end=self.3.shapes.first().map_or(self.0.len() as u32,|r|r[0]);
        ranges(&self.1,self.4.vertices,end,camera,aspect,emit);
    }

    /// Adjacent cells share samples, except where the material changes.
    /// The negative blue channel carries a constant crest station for
    /// both triangles, so dye never interpolates onto an unmarked cell.
    pub fn slope_tile(&mut self,width:usize,height:usize,
        point:impl Fn(usize,usize)->SnowPoint,lip:impl Fn(usize,usize)->Option<f64>) {
        if width==0 || height==0 {return}
        let first=self.0.len();
        assert_eq!(first,self.4.vertices as usize);
        let mut cache=vec![u32::MAX;(width+1)*(height+1)];
        for j in 0..height {
            for i in 0..width {
                let station=-(lip(i,j).unwrap_or(1.) as f32);
                let mut corner=|x:usize,z:usize| {
                    let slot=&mut cache[z*(width+1)+x];
                    if *slot==u32::MAX || self.0[*slot as usize][2][2]!=station {
                        let (p,n,trail,light)=point(x,z);
                        *slot=self.0.len() as u32;
                        self.0.push([p.to_f32(),n,[trail,light,station]]);
                    }
                    *slot
                };
                let (a,b)=(corner(i,j+1),corner(i+1,j+1));
                let (c,d)=(corner(i,j),corner(i+1,j));
                self.4.indices.extend([a,b,c,b,d,c]);
            }
        }
        self.4.vertices=self.0.len() as u32;
        self.4.tiles.push(Tile::bounds(&self.0[first..],self.4.indices.len() as u32));
    }

    /// Rotate a complete articulated rider about the centre of mass.
    pub fn rotated(&mut self,pivot:guns_core::V3,turn:guns_core::Quat,draw:impl FnOnce(&mut Mesh)) {
        let first=self.0.len();
        let hand=self.6.len();
        draw(self);
        for (p,_) in &mut self.6[hand..] {*p=pivot+turn.rotate(*p-pivot);}
        let vector=|[x,y,z]:[f32;3]|guns_core::v3(x.into(),y.into(),z.into());
        for [position,normal,_] in &mut self.0[first..] {
            *position=(pivot+turn.rotate(vector(*position)-pivot)).to_f32();
            *normal=turn.rotate(vector(*normal)).to_f32();
        }
    }
    /// Premesh a camera-facing snow puff in this pane's transparent stream.
    /// The normal slot holds local coordinates and a stable noise seed.
    pub fn spray(&mut self,centre:V3,right:V3,up:V3,seed:f32,opacity:f32) {
        let vertex=|x:f64,y:f64|[(centre+right*x+up*y).to_f32(),[x as f32,y as f32,seed],[opacity,0.,0.]];
        let [a,b,c,d]=[vertex(-1.,-1.),vertex(1.,-1.),vertex(1.,1.),vertex(-1.,1.)];
        self.2.extend([a,b,c,a,c,d]);
    }
    /// A backlit duct rim, depth tested against the blades and the pilot.
    /// Units on the quad span three duct radii either side of the axle.
    pub fn fan_light(&mut self,centre:V3,right:V3,up:V3,load:f32) {
        let v=|x:f64,y:f64|[(centre+right*x+up*y).to_f32(),[x as f32,y as f32,0.],[load,-2.,0.]];
        let [a,b,c,d]=[v(-1.,-1.),v(1.,-1.),v(1.,1.),v(-1.,1.)];
        self.2.extend([a,b,c,a,c,d]);
    }
    /// Short-lived shade below a running base. Each row carries the two
    /// clearances so a rolled ski can shade one edge without the other.
    pub fn base_shade(&mut self,rows:[ShadeRow;2],skirt:f32) {
        let [[a,b],[c,d]]=rows.map(|ShadeRow{ends,width,gaps,fade}| {
            [0,1].map(|i|{
                let x=if i==0 {-(width+skirt)}else{width+skirt};
                [ends[i].to_f32(),[x,gaps[0],gaps[1]],[width,-1.,fade]]
            })
        });
        self.2.extend([a,b,c,c,b,d]);
    }
    // The green channel selects the snow groove in the translucent pass.
    pub fn furrow(&mut self,a:[V3;2],b:[V3;2],fade:[f32;2],bank:[f32;2]) {
        // Direction across each end of the cut relative to the winter sun.
        // A reversal changes both the wall facing the light and the bank.
        let light=self.5.as_ref().map_or_else(||v3(-0.844,0.435,0.314).unit(),|w|w.sun);
        let section=[a,b].map(|[left,right]| {
            let axis=right-left;
            let width=axis.length().max(0.0001);
            ((axis.dot(light)/width) as f32,width as f32)
        });
        let vertex=|p:V3,x:f32,i:usize|[p.to_f32(),[x,bank[i],section[i].0],[fade[i],1.,section[i].1]];
        let [l,r]=[vertex(a[0],-1.,0),vertex(a[1],1.,0)];
        let [u,v]=[vertex(b[0],-1.,1),vertex(b[1],1.,1)];
        self.2.extend([l,r,u,u,r,v]);
    }
    /// Curved close-up equipment uses the existing vertex stream and lighting.
    pub fn smooth_quad(&mut self, points:[V3;4], normals:[V3;4], colour:[f32;3]) {
        let corners: [Vertex;4] = std::array::from_fn(|i| [points[i].to_f32(),normals[i].to_f32(),colour]);
        self.0.extend([0,1,2,0,2,3].map(|i| corners[i]));
    }

    /// Keep smooth lens normals through mesh rotations. Sky uses -1
    /// in the red channel, so reserve -2 and below for silvered glass.
    pub fn lens(&mut self,points:[(V3,V3);3],tint:[f32;3]) {
        let tag=[-2.-tint[0],tint[1],tint[2]];
        self.0.extend(points.map(|(p,n)|[p.to_f32(),n.to_f32(),tag]));
    }
    /// A rolled metal surface. Keep its radial normals through a bend.
    pub fn alloy(&mut self,points:[(V3,V3);3],mut tint:[f32;3]) {
        tint[1]+=2.;
        self.0.extend(points.map(|(p,n)|[p.to_f32(),n.to_f32(),tint]));
    }
    /// The green channel has room above the alloy range for two finishes.
    /// Decode before interpolation, keeping the vertex buffer and both
    /// shadow passes identical in size to the flat triangles.
    pub fn outerwear(&mut self,points:[(V3,V3);3],mut dye:[f32;3],helmet:bool) {
        dye[1]+=if helmet {6.}else{4.};
        self.0.extend(points.map(|(p,n)|[p.to_f32(),n.to_f32(),dye]));
    }
    /// Vary the diffuse tint across a soft surface without changing the
    /// material, vertex stride or shading normal at a shared edge.
    pub fn shaded_patch(&mut self,points:[(V3,V3,[f32;3]);3]) {
        self.0.extend(points.map(|(p,n,mut dye)|{
            dye[1]+=4.;
            [p.to_f32(),n.to_f32(),dye]
        }));
    }
    /// Use the colour slot for a flat dye and two local pattern coordinates.
    /// A float holds a 24-bit integer exactly. Store the square root of each
    /// dye channel to keep the steps small in near-black leather. This uses
    /// the same 36-byte vertex, upload and shadow path as ordinary outerwear.
    pub fn tailored(&mut self,points:[(V3,V3,[f32;2]);3],dye:[f32;3],fabric:Fabric) {
        let [r,g,b]=dye.map(|c|(c.clamp(0.,1.).sqrt()*255.).round() as u32);
        let colour=(r | g<<8 | b<<16) as f32;
        let tag=f32::from(fabric as u8);
        self.0.extend(points.map(|(p,n,[u,v])|{
            debug_assert!((0.0..=1.).contains(&u) && (0.0..=1.).contains(&v));
            [p.to_f32(),n.to_f32(),[colour,tag+0.5*u,v]]
        }));
    }
    /// Put a signed toe-edge load on one board triangle. The normalised
    /// print occupies [0,1]. Even offsets keep its ends distinct and
    /// carry a flat value without an extra varying or a decal mesh.
    pub fn gripped(&mut self,points:[(V3,V3,[f32;2]);3],dye:[f32;3],fabric:Fabric,load:f32) {
        debug_assert!(matches!(fabric,Fabric::BoardTop|Fabric::BoardBase));
        self.tailored(points,dye,fabric);
        let level=(load.abs().min(1.)*16.).round();
        if level==0. {return}
        let offset=if load<0. {32.}else{0.}+2.*level;
        for vertex in self.0.last_chunk_mut::<3>().unwrap() {vertex[2][2]+=offset;}
    }
    pub fn tri(&mut self, a:guns_core::V3,b:guns_core::V3,c:guns_core::V3,colour:[f32;3]) {
        self.tinted_tri([a,b,c],[colour;3]);
    }
    /// A sunlit tip can share the same face as its dark foot.
    pub fn tinted_tri(&mut self,[a,b,c]:[V3;3],tints:[[f32;3];3]) {
        let n=(b-a).cross(c-a).unit_or(V3::UP).to_f32();
        self.0.extend([a,b,c].into_iter().zip(tints).map(|(p,rgb)|[p.to_f32(),n,rgb]));
    }
}

struct Pane {
    shadow: Target,
    view: wgpu::Buffer,
    caster: wgpu::BindGroup,
    spray: wgpu::BindGroup,
    group: wgpu::BindGroup,
    woods: wgpu::BindGroup,
}
struct Mountain {
    source:std::sync::Weak<Mesh>,
    vertices:wgpu::Buffer,
    indices:Option<wgpu::Buffer>,
    relief:wgpu::TextureView,
    canopy:wgpu::TextureView,
}

// The mountain goes straight to the display, unlike the flight scene
// which renders at reduced resolution. Bound the two multisample surfaces
// on devices where they cannot live entirely in tile memory.
fn coverage(display:(u32,u32),requested:u32)->u32 {
    if display.0.saturating_mul(display.1)<=2_600_000 {requested}else{1}
}

pub struct Pass {
    colour:Option<Target>,
    format: wgpu::TextureFormat,
    pipeline: Option<wgpu::RenderPipeline>,
    trees: Option<wgpu::RenderPipeline>,
    instances:Vec<Instance>,
    spare:Vec<Mesh>,
    spray: Option<wgpu::RenderPipeline>,
    depth: Option<Target>,
    mountain: Option<Mountain>,
    moving: Option<wgpu::Buffer>,
    sun: Option<wgpu::RenderPipeline>,
    shade: Vec<Pane>,
    filter: Option<wgpu::Sampler>,
    relief_filter: Option<wgpu::Sampler>,
}
pub struct SharedScene {
    pub cameras:Vec<Camera>,
    pub mesh:Mesh,
    pub finish:[f32;4],
}

// Snow spray and culled skiers are specific to each camera. Expedition
// vehicles are in world space, so both shadow passes can read the same range.
enum MovingViews<'a> {
    Separate(&'a [(Camera,Mesh,[f32;4])]),
    Shared(&'a [Camera], &'a Mesh, &'a [f32;4]),
}

impl MovingViews<'_> {
    fn len(&self)->usize {
        match self { Self::Separate(v)=>v.len(), Self::Shared(c,..)=>c.len() }
    }

    fn pane(&self,i:usize)->(&Camera,&Mesh,&[f32;4]) {
        match self {
            Self::Separate(v)=>(&v[i].0,&v[i].1,&v[i].2),
            Self::Shared(c,m,f)=>(&c[i],m,f),
        }
    }

    fn bytes(&self)->u64 {
        let size=|m:&Mesh| (m.0.len()+m.2.len()) as u64*std::mem::size_of::<Vertex>() as u64;
        match self {
            Self::Separate(v)=>v.iter().map(|(_,m,_)|size(m)).sum(),
            Self::Shared(_,m,_)=>size(m),
        }
    }

    // The first moving stream starts at byte zero. Each pane's trees are
    // appended independently, even when its moving geometry is shared.
    fn upload(&self,i:usize,offset:&mut u64,mut write:impl FnMut(u64,&[u8]))->u64 {
        if i>0 && matches!(self,Self::Shared(..)) {return 0}
        let start=*offset;
        for stream in self.pane(i).1.streams() {
            if stream.is_empty() {continue}
            let bytes=bytemuck::cast_slice(stream);
            write(*offset,bytes);
            *offset+=bytes.len() as u64;
        }
        start
    }
}

impl Pass {
    pub fn new(format:wgpu::TextureFormat)->Self {
        Self {format,colour:None,trees:None,spare:Vec::new(),instances:Vec::new(),pipeline:None,spray:None,depth:None,mountain:None,moving:None,sun:None,shade:Vec::new(),filter:None,relief_filter:None}
    }

    /// Recycle both streams without inheriting the previous skier's clip planes.
    pub fn shared_mesh(&mut self)->Mesh {
        let mut mesh=self.spare.pop().unwrap_or_default();
        mesh.reset_moving();
        mesh
    }

    pub fn moving_mesh(&mut self,camera:&Camera,aspect:f64)->Mesh {
        let mut mesh=self.spare.pop().unwrap_or_default();
        mesh.begin_view(camera,aspect);
        mesh
    }

    pub fn draw(&mut self,gpu:&Gpu,display:(u32,u32),out:&wgpu::TextureView,terrain:&Arc<Mesh>,
                views:Vec<(Camera,Mesh,[f32;4])>,storm:f32) {
        self.draw_views(gpu,display,out,terrain,MovingViews::Separate(&views),storm);
        self.spare.extend(views.into_iter().map(|(_,m,_)|m));
    }

    /// Draw one uncropped world-space mesh with independent cameras and shadows.
    pub fn draw_shared(&mut self,gpu:&Gpu,display:(u32,u32),out:&wgpu::TextureView,terrain:&Arc<Mesh>,
                       scene:SharedScene,storm:f32) {
        let SharedScene{cameras,mesh,finish}=scene;
        self.draw_views(gpu,display,out,terrain,MovingViews::Shared(&cameras,&mesh,&finish),storm);
        self.spare.push(mesh);
    }

    fn draw_views(&mut self,gpu:&Gpu,display:(u32,u32),out:&wgpu::TextureView,terrain:&Arc<Mesh>,
                  views:MovingViews<'_>,storm:f32) {
        let d=&gpu.device;
        let samples=coverage(display,gpu.quality.samples);
        if self.depth.as_ref().is_some_and(|t|t.texture.sample_count()!=samples) {
            // Automatic bind group layouts belong to their pipeline.
            self.pipeline=None;
            self.trees=None;
            self.spray=None;
            self.shade.clear();
            self.depth=None;
        }
        if self.depth.as_ref().is_none_or(|t| (t.texture.width(),t.texture.height())!=display) {
            self.depth=Some(gpu.target("snow depth",display,DEPTH_FORMAT,samples));
            self.colour=(samples>1).then(||gpu.target("snow colour",display,self.format,samples));
        }
        let build=|transparent:bool,instanced:bool| {
            let vertex=Some(wgpu::VertexBufferLayout {array_stride:36,step_mode:wgpu::VertexStepMode::Vertex,
                attributes:&wgpu::vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x3]});
            let instance=Some(wgpu::VertexBufferLayout {array_stride:32,step_mode:wgpu::VertexStepMode::Instance,
                attributes:&wgpu::vertex_attr_array![3=>Float32x4,4=>Float32x4]});
            let buffers=[vertex,instance];
            let shader=gpu.shader("alpine",&SURFACE);
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label:Some(if transparent {"blown snow"}else{"winter"}),layout:None,
                vertex:wgpu::VertexState {module:&shader,entry_point:Some(if instanced {"tree_vs"}else if transparent {"spray_vs"}else{"vs"}),
                    compilation_options:Default::default(),buffers:&buffers[..if instanced {2}else{1}]},
                primitive:Default::default(),multisample:wgpu::MultisampleState{count:samples,..Default::default()},
                depth_stencil:Some(wgpu::DepthStencilState {format:DEPTH_FORMAT,depth_write_enabled:Some(!transparent),
                    depth_compare:Some(wgpu::CompareFunction::GreaterEqual),stencil:Default::default(),bias:Default::default()}),
                fragment:Some(wgpu::FragmentState {module:&shader,entry_point:Some(if transparent {"spray_fs"}else{"fs"}),compilation_options:Default::default(),
                    targets:&[Some(wgpu::ColorTargetState {format:self.format,blend:transparent.then_some(wgpu::BlendState::ALPHA_BLENDING),write_mask:wgpu::ColorWrites::ALL})]}),
                multiview_mask:None,cache:None,
            })
        };
        let pipeline=self.pipeline.get_or_insert_with(||build(false,false));
        let trees=self.trees.get_or_insert_with(||build(false,true));
        let spray=self.spray.get_or_insert_with(||build(true,false));
        let sun=self.sun.get_or_insert_with(|| {
            let shader=gpu.shader("sun projection",&SURFACE);
            d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label:Some("ski shadows"),layout:None,
                vertex:wgpu::VertexState {module:&shader,entry_point:Some("shadow_vs"),compilation_options:Default::default(),
                    buffers:&[Some(wgpu::VertexBufferLayout {array_stride:36,step_mode:wgpu::VertexStepMode::Vertex,
                        attributes:&wgpu::vertex_attr_array![0=>Float32x3]})]},
                primitive:Default::default(),multisample:Default::default(),
                depth_stencil:Some(wgpu::DepthStencilState {format:DEPTH_FORMAT,depth_write_enabled:Some(true),
                    depth_compare:Some(wgpu::CompareFunction::Less),stencil:Default::default(),bias:Default::default()}),
                fragment:None,multiview_mask:None,cache:None,
            })
        });
        let filter=self.filter.get_or_insert_with(||d.create_sampler(&wgpu::SamplerDescriptor {
            compare:Some(wgpu::CompareFunction::LessEqual),min_filter:wgpu::FilterMode::Linear,
            mag_filter:wgpu::FilterMode::Linear,..Default::default()
        }));
        let relief_filter=self.relief_filter.get_or_insert_with(||d.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u:wgpu::AddressMode::ClampToEdge,address_mode_v:wgpu::AddressMode::ClampToEdge,
            address_mode_w:wgpu::AddressMode::ClampToEdge,min_filter:wgpu::FilterMode::Linear,
            mag_filter:wgpu::FilterMode::Linear,mipmap_filter:wgpu::MipmapFilterMode::Linear,..Default::default()
        }));
        if self.mountain.as_ref().is_none_or(|old| old.source.as_ptr()!=Arc::as_ptr(terrain)) {
            let vertices=d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label:Some("mountain"),contents:bytemuck::cast_slice(&terrain.0),usage:wgpu::BufferUsages::VERTEX});
            let indices=(!terrain.4.indices.is_empty()).then(||d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label:Some("snow grid"),contents:bytemuck::cast_slice(&terrain.4.indices),usage:wgpu::BufferUsages::INDEX}));
            let relief=field::<4>(gpu,"ridge relief",terrain.4.relief.as_deref().unwrap_or(&[128,128,255,255]),wgpu::TextureFormat::Rgba8Unorm);
            let canopy=field::<2>(gpu,"stand shade",terrain.4.trees.as_deref().unwrap_or(&[0,0]),wgpu::TextureFormat::Rg8Unorm);
            self.shade.clear();
            self.mountain=Some(Mountain{source:Arc::downgrade(terrain),vertices,indices,relief,canopy});
        }
        while self.shade.len()<views.len() {
            let shadow=gpu.target("ski shadow",(1024,1024),DEPTH_FORMAT,1);
            let u=d.create_buffer(&wgpu::BufferDescriptor {label:Some("ski view"),size:160,
                usage:wgpu::BufferUsages::UNIFORM|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false});
            let window=&shadow.view;
            let uniform=wgpu::BindGroupEntry {binding:0,resource:u.as_entire_binding()};
            let caster=d.create_bind_group(&wgpu::BindGroupDescriptor {label:None,layout:&sun.get_bind_group_layout(0),
                entries:std::slice::from_ref(&uniform)});
            let snow=d.create_bind_group(&wgpu::BindGroupDescriptor {label:None,layout:&spray.get_bind_group_layout(0),
                entries:&[uniform.clone(),wgpu::BindGroupEntry {binding:1,resource:wgpu::BindingResource::TextureView(window)},
                    wgpu::BindGroupEntry {binding:2,resource:wgpu::BindingResource::Sampler(filter)}]});
            let bind=|pipe:&wgpu::RenderPipeline|d.create_bind_group(&wgpu::BindGroupDescriptor {label:None,layout:&pipe.get_bind_group_layout(0),
                entries:&[uniform.clone(),wgpu::BindGroupEntry {binding:1,resource:wgpu::BindingResource::TextureView(window)},
                    wgpu::BindGroupEntry {binding:2,resource:wgpu::BindingResource::Sampler(filter)},
                    wgpu::BindGroupEntry {binding:3,resource:wgpu::BindingResource::TextureView(&self.mountain.as_ref().unwrap().relief)},
                    wgpu::BindGroupEntry {binding:4,resource:wgpu::BindingResource::Sampler(relief_filter)},
                    wgpu::BindGroupEntry {binding:5,resource:wgpu::BindingResource::TextureView(&self.mountain.as_ref().unwrap().canopy)}]});
            let group=bind(pipeline);
            let woods=bind(trees);
            self.shade.push(Pane{shadow,view:u,caster,group,woods,spray:snow});
        }
        let capacity=terrain.3.stands.iter().map(Vec::len).sum::<usize>() as u64*32*views.len() as u64;
        let size=capacity+views.bytes().max(36);
        if self.moving.as_ref().is_none_or(|b|b.size()<size) {
            self.moving=Some(d.create_buffer(&wgpu::BufferDescriptor {label:Some("skiers"),size:size.next_power_of_two(),
                usage:wgpu::BufferUsages::VERTEX|wgpu::BufferUsages::COPY_DST,mapped_at_creation:false}));
        }
        let moving=self.moving.as_ref().unwrap();
        let mut encoder=d.create_command_encoder(&Default::default());
        // Each pane has its own light-space window. Draw only the moving geometry
        // into it. The mountain receives shadows without a second mountain draw.
        let mut offset=0;
        let mut panes=Vec::with_capacity(views.len());
        for (i,rect) in crate::panes::cut(display,views.len()).into_iter().enumerate() {
            let (camera,mesh,finish)=views.pane(i);
            let [_,_,w,h]=rect;
            let [ex,ey,ez]=camera.eye.to_f32();
            let matrix=camera.view_proj(w as f64/h.max(1) as f64);
            let mut data=[0f32;40];
            data[..16].copy_from_slice(bytemuck::cast_slice(&matrix));
            data[16..20].copy_from_slice(&[ex,ey,ez,storm]);
            data[20..24].copy_from_slice(finish);
            data[24..].copy_from_slice(bytemuck::cast_slice(&mesh.palm_shadows(camera.eye)));
            let pane=&self.shade[i];
            gpu.queue.write_buffer(&pane.view,0,bytemuck::cast_slice(&data));
            let window=&pane.shadow.view;
            let rider=views.upload(i,&mut offset,|at,bytes|gpu.queue.write_buffer(moving,at,bytes));
            let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label:Some("sun"),color_attachments:&[],
                depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment {view:window,
                    depth_ops:Some(wgpu::Operations {load:wgpu::LoadOp::Clear(1.),store:wgpu::StoreOp::Store}),stencil_ops:None}),
                ..Default::default()
            });
            pass.set_pipeline(sun);
            pass.set_bind_group(0,&pane.caster,&[]);
            pass.set_vertex_buffer(0,moving.slice(rider..));
            pass.draw(0..mesh.0.len() as u32,0..1);
            drop(pass);
            let batches=terrain.3.batches(camera,w as f64/h.max(1) as f64,&mut self.instances);
            let roots=bytemuck::cast_slice(&self.instances);
            if !roots.is_empty() {gpu.queue.write_buffer(moving,offset,roots);}
            panes.push((rect,rider,mesh.0.len() as u32,mesh.2.len() as u32,pane,camera,offset,batches));
            offset+=roots.len() as u64;
        }
        {
            let (view,resolve_target,store)=match &self.colour {
                Some(c)=>(&c.view,Some(out),wgpu::StoreOp::Discard),
                None=>(out,None,wgpu::StoreOp::Store),
            };
            let mut pass=encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label:Some("alpine"),
                color_attachments:&[Some(wgpu::RenderPassColorAttachment {view,resolve_target,depth_slice:None,
                    ops:wgpu::Operations {load:wgpu::LoadOp::Clear(wgpu::Color::BLACK),store}})],
                depth_stencil_attachment:Some(wgpu::RenderPassDepthStencilAttachment {view:&self.depth.as_ref().unwrap().view,
                    depth_ops:Some(wgpu::Operations {load:wgpu::LoadOp::Clear(0.),store:wgpu::StoreOp::Discard}),stencil_ops:None}),
                ..Default::default()
            });
            for ([x,y,w,h],offset,count,flakes,pane,camera,roots,batches) in panes {
                pass.set_pipeline(pipeline);
                pass.set_viewport(x as f32,y as f32,w as f32,h as f32,0.,1.);
                pass.set_scissor_rect(x,y,w,h);
                pass.set_bind_group(0,&pane.group,&[]);
                let mountain=self.mountain.as_ref().unwrap();
                pass.set_vertex_buffer(0,mountain.vertices.slice(..));
                if let Some(indices)=&mountain.indices {
                    pass.set_index_buffer(indices.slice(..),wgpu::IndexFormat::Uint32);
                    let grid=&terrain.4;
                    ranges(&grid.tiles,0,grid.indices.len() as u32,camera,w as f64/h.max(1) as f64,
                        |range|pass.draw_indexed(range,0,0..1));
                }
                terrain.visible(camera,w as f64/h.max(1) as f64,|range|pass.draw(range,0..1));
                if !batches.is_empty() {
                    pass.set_pipeline(trees);
                    pass.set_bind_group(0,&pane.woods,&[]);
                    pass.set_vertex_buffer(1,moving.slice(roots..));
                    for (model,stand) in batches {pass.draw(model,stand);}
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0,&pane.group,&[]);
                }
                pass.set_vertex_buffer(0,moving.slice(offset..));
                pass.draw(0..count,0..1);
                if flakes>0 {
                    pass.set_pipeline(spray);
                    pass.set_bind_group(0,&pane.spray,&[]);
                    pass.draw(count..count+flakes,0..1);
                }
            }
        }
        gpu.queue.submit([encoder.finish()]);
    }
}

const SURFACE: [&str; 2] = [include_str!("shaders/alpine.wgsl"), include_str!("shaders/lunar.wgsl")];

#[cfg(test)]
mod tests {
    #[cfg(any(target_vendor="apple",target_os="linux"))]
    #[test]
    fn alpine_and_lunar_shader_validates_without_a_gpu() {
        use wgpu::naga::{front::wgsl,valid::{Capabilities,ValidationFlags,Validator}};
        let source = super::SURFACE.join("\n");
        let module = wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
        Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    }

    #[test]
    fn ridge_relief_builds_complete_halves_and_preserves_asymmetric_channels() {
        let mut base=vec![0u8;1024*1024*4];
        base[0]=1;
        base[1]=17;
        base[2]=231;
        base[3]=255;
        base[(1024*1024-1)*4+2]=13;
        let levels=super::relief_levels::<4>(&base);
        assert!(super::relief_levels::<4>(&[128,128,255,255]).is_empty());
        assert_eq!(levels.iter().map(Vec::len).collect::<Vec<_>>(),
            [1048576,262144,65536,16384,4096,1024,256,64,16,4]);
        assert_eq!(levels[0][0..4],[0,4,58,64]);
        assert_eq!(&levels[0][levels[0].len()-4..],&[0,0,3,0]);
    }

    #[test]
    fn a_shaded_well_and_a_crossing_shadow_keep_separate_mip_channels() {
        let channels=[255,0, 0,9, 128,0, 0,254];
        let levels=super::relief_levels::<2>(&channels);
        assert_eq!(levels,[vec![96,66]]);
        assert!(super::relief_levels::<2>(&[0,0]).is_empty());
    }

    #[test]
    fn full_frame_coverage_respects_display_cost_and_device() {
        for size in [(1366,768),(768,1366),(1920,1080),(2400,1080)] {
            assert_eq!(super::coverage(size,4),4);
            assert_eq!(super::coverage(size,1),1);
        }
        assert_eq!(super::coverage((3840,2160),4),1);
        assert_eq!(super::coverage((u32::MAX,2),4),1);
    }

    use super::*;
    use guns_core::Quat;

    #[test]
    fn shared_rovers_upload_once_and_skiers_keep_both_windows() {
        let mut pass=Pass::new(wgpu::TextureFormat::Bgra8Unorm);
        let front=Camera{eye:V3::ZERO,att:Quat::from_heading_pitch_bank(0.,0.,0.),near:0.1,fov_y:1.};
        let back=Camera{att:Quat::from_heading_pitch_bank(math::PI,0.,0.),..front};
        let rear=v3(0.,0.,-120.);
        let skier=pass.moving_mesh(&front,0.9);
        assert!(!skier.in_view(rear,1.));
        pass.spare.push(skier);
        let mut mesh=pass.shared_mesh();
        assert!(mesh.in_view(rear,1.));
        mesh.tri(rear,V3::UP,V3::ZERO,[1.;3]);
        let cameras=[front,back];
        let world=MovingViews::Shared(&cameras,&mesh,&[0.;4]);
        let mut writes=Vec::new();
        let mut offset=0;
        for (i,camera) in cameras.iter().enumerate() {
            assert_eq!(world.pane(i).0,camera);
            assert_eq!(world.upload(i,&mut offset,|at,b|writes.push((at,b.len()))),0);
            offset+=32; // camera-specific tree instance
        }
        assert_eq!(writes,[(0,108)]);
        assert_eq!(world.bytes(),108);
        assert_eq!(offset,172);

        let mut snow=pass.moving_mesh(&back,0.9);
        snow.tri(rear,V3::UP,V3::ZERO,[1.;3]);
        snow.spray(rear,V3::RIGHT,V3::UP,0.,1.);
        let pair=[(front,mesh,[0.;4]),(back,snow,[1.;4])];
        let resort=MovingViews::Separate(&pair);
        writes.clear();
        offset=0;
        assert_eq!(resort.upload(0,&mut offset,|at,b|writes.push((at,b.len()))),0);
        offset+=32;
        assert_eq!(resort.upload(1,&mut offset,|at,b|writes.push((at,b.len()))),140);
        assert_eq!(writes,[(0,108),(140,108),(248,216)]);
        assert_eq!(offset,resort.bytes()+32);
    }

    #[test]
    fn ski_palm_shadows_follow_only_the_turning_rider_and_clear_between_views() {
        let mut mesh=Mesh::default();
        let pivot=v3(2200.,105.,-1230.);
        let pilot=pivot+v3(0.05,0.04,0.38);
        let other=pivot+v3(0.4,0.,0.1);
        let flip=Quat::from_axis_angle(v3(1.,0.,0.),1.3);
        mesh.ski_palm(other,0.75);
        mesh.rotated(pivot,flip,|m|m.ski_palm(pilot,1.));
        let [x,y,z]=flip.rotate(pilot-pivot).to_f32();
        let palms=mesh.palm_shadows(pivot);
        assert_eq!(palms[0],[0.4,0.,0.1,0.75]);
        assert_eq!(palms[1],[x,y,z,1.]);
        assert_eq!(palms[2..],[[0.;4];2]);
        for i in 1..=5 {mesh.ski_palm(pivot+v3(f64::from(i),0.,0.),1.);}
        assert!(mesh.palm_shadows(pivot).iter().all(|p|p[0]<=2.));
        assert!(mesh.palm_shadows(pivot+v3(5.,0.,0.)).iter().all(|p|p[0]>= -3.));
        let camera=Camera{eye:pivot,att:Quat::IDENTITY,near:0.01,fov_y:1.};
        mesh.begin_view(&camera,1.);
        mesh.ski_palm(pilot,0.);
        assert_eq!(mesh.palm_shadows(pivot),[[0.;4];4]);
    }

    #[test]
    fn reversing_a_cut_keeps_the_same_wall_in_sunlight() {
        let mut m=Mesh::default();
        let a=[v3(-0.08,0.,0.),v3(0.08,0.,0.)];
        let b=[v3(-0.12,0.,1.),v3(0.12,0.,1.)];
        m.furrow(a,b,[0.88,0.6],[-0.75,-0.36]);
        m.furrow([b[1],b[0]],[a[1],a[0]],[0.6,0.88],[0.36,0.75]);
        let cuts=m.streams()[1];
        assert_eq!(cuts.len(),12);
        for &[p,[x,bank,sun],tint] in &cuts[..6] {
            assert!(sun< -0.8);
            assert_eq!(tint[2],if p[2]==0. {0.16}else{0.24});
            assert!(cuts[6..].contains(&[p,[-x,-bank,-sun],tint]));
        }
    }

    #[test]
    fn cloth_dye_survives_the_pattern_seam_and_keeps_the_vertex_stride() {
        let mut m=Mesh::default();
        for finish in [Fabric::Shell,Fabric::Gauntlet,Fabric::Knuckle,Fabric::Hide,Fabric::Finger,
            Fabric::Jacket,Fabric::Trousers,Fabric::SkiBase,Fabric::BoardBase,Fabric::SkiTop,Fabric::BoardTop,
            Fabric::Steel,Fabric::Sidewall,Fabric::Rubber,Fabric::Palm,Fabric::ToeHousing,Fabric::HeelLever,
            Fabric::HeelTower] {
            let dye=[0.016,0.22,0.93];
            let pattern=[[0.,1.],[0.625,0.125],[1.,0.]];
            m.tailored(pattern.map(|uv|(V3::ZERO,V3::UP,uv)),dye,finish);
            for (v,uv) in m.streams()[0].last_chunk::<3>().unwrap().iter().zip(pattern) {
                let [d,tag,t]=v[2];
                assert_eq!([tag.fract()*2.,t],uv);
                assert_eq!(tag as u8,finish as u8);
                for (i,c) in dye.into_iter().enumerate() {
                    let unpacked=((d as u32>>(i*8))&255) as f32/255.;
                    assert!((unpacked*unpacked-c).abs()<0.004);
                }
            }
        }
        assert_eq!(std::mem::size_of::<Vertex>(),36);
    }

    #[test]
    fn board_pressure_keeps_both_ends_of_the_print_through_rounding() {
        for side in [-1.,1.] {
            for level in 0..=16 {
                let mut m=Mesh::default();
                let points=[0.,0.405,1.].map(|v|(V3::ZERO,V3::UP,[0.5,v]));
                m.gripped(points,[1.;3],Fabric::BoardTop,side*level as f32/16.);
                for (vertex,(_,_,[_,v])) in m.streams()[0].iter().zip(points) {
                    for err in [-0.00001,0.00001] {
                        let printed=vertex[2][2]+err;
                        let band=((printed+0.5)*0.5).floor();
                        let offset=if side<0. && level>0 {16}else{0};
                        assert_eq!(band as i32,level+offset);
                        assert!((printed-2.*band-v).abs()<0.00002);
                    }
                }
            }
        }
    }

    #[test]
    fn goggle_normals_turn_with_the_lens_and_keep_the_coating() {
        let mut m=Mesh::default();
        let turn=Quat::from_heading_pitch_bank(0.79,-0.48,0.03);
        let pts=[v3(-0.08,0.,0.),v3(0.,0.05,0.01),v3(0.08,0.,0.)];
        let lens=pts.map(|p|(p,(p+v3(0.,0.,0.12)).unit()));
        let tint=[0.79,0.16,0.024];
        m.rotated(V3::ZERO,turn,|m|m.lens(lens,tint));
        m.tri(pts[0],pts[1],pts[2],[-1.;3]);
        let [glass,_]=m.streams();
        assert_eq!(glass.len(),6);
        for (vertex,(_,normal)) in glass.iter().zip(lens) {
            let [x,y,z]=vertex[1];
            assert!((v3(x.into(),y.into(),z.into())-turn.rotate(normal)).length()<1e-6);
            let [r,g,b]=vertex[2];
            assert!(r<= -2. && (r+2.+tint[0]).abs()<1e-6);
            assert_eq!([g,b],[tint[1],tint[2]]);
        }
        assert_eq!(glass[3][2],[-1.;3]);
    }

    #[test]
    fn moving_windows_preserve_casters_and_reuse_both_streams() {
        let mut pass=Pass::new(wgpu::TextureFormat::Bgra8Unorm);
        let mut camera=Camera{eye:V3::ZERO,att:Quat::from_heading_pitch_bank(0.,0.,0.),near:0.1,fov_y:1.};
        let mut m=pass.moving_mesh(&camera,0.48);
        let rear=v3(0.,0.,-12.);
        assert!(!m.in_view(rear,1.) && m.in_view_or_shadow(rear,1.));
        assert!(!m.in_view_or_shadow(rear*10.,1.));
        let w=m.5.as_ref().unwrap();
        let corner=w.sun*(-64.)+w.right*16.+w.up*16.;
        assert!(w.casts(corner,0.) && !w.casts(corner+w.right*3.,1.));
        // A sphere straddling the side of a wide pane must not disappear.
        let wide=Window::new(&camera,3.);
        let edge=v3(30.*math::tan(0.5),0.,10.);
        assert!(wide.sees(edge-wide.clip[2]*1.9,2.));
        assert!(!wide.sees(edge-wide.clip[2]*2.2,2.));
        m.tri(rear,V3::UP,V3::ZERO,[1.;3]);
        m.spray(rear,wide.right,V3::UP,0.,1.);
        let buffers=(m.0.as_ptr(),m.2.as_ptr());
        pass.spare.push(m);
        camera.att=Quat::from_heading_pitch_bank(math::PI,0.,0.);
        let next=pass.moving_mesh(&camera,2.);
        assert!(next.in_view(rear*10.,1.) && next.streams().iter().all(|s|s.is_empty()));
        assert_eq!((next.0.as_ptr(),next.2.as_ptr()),buffers);
    }

    #[test]
    fn grid_reconstructs_both_triangles_and_keeps_crest_tags_separate() {
        let mut mesh=Mesh::default();
        let point=|x:usize,z:usize|(v3(x as f64,0.,z as f64),[0.,1.,0.],x as f32,z as f32);
        mesh.slope_tile(32,32,point,|_,_|None);
        assert_eq!(mesh.0.len(),33*33);
        assert_eq!(mesh.4.indices.len(),32*32*6);
        let start=mesh.4.indices.len();
        let station=|x:usize,z:usize|(x==1 && z==0).then_some(1800.);
        mesh.slope_tile(3,2,point,station);
        let (cells,rest)=mesh.4.indices[start..].as_chunks::<6>();
        assert!(rest.is_empty());
        assert_eq!(cells.len(),6);
        for (cell,indices) in cells.iter().enumerate() {
            let (x,z)=(cell%3,cell/3);
            for (&index,(dx,dz)) in indices.iter().zip([(0,1),(1,1),(0,0),(1,1),(1,0),(0,0)]) {
                let (p,n,trail,light)=point(x+dx,z+dz);
                assert_eq!(mesh.0[index as usize],[p.to_f32(),n,[trail,light,-(station(x,z).unwrap_or(1.) as f32)]]);
            }
        }
    }

    #[test]
    fn snow_and_scenery_cull_in_their_own_units() {
        let mut mesh=Mesh::default();
        for z in [20.,-20.,40.] {
            mesh.slope_tile(1,1,|i,j|(v3(i as f64,0.,z+j as f64),[0.,1.,0.],0.,1.),|_,_|None);
        }
        for z in [-20.,20.,-40.] {
            mesh.tri(v3(-1.,0.,z),v3(1.,0.,z),v3(0.,1.,z),[1.;3]);
            mesh.finish_tile();
        }
        mesh.tri(V3::ZERO,V3::UP,V3::RIGHT,[-1.;3]);
        let grid=&mesh.4;
        for (yaw,snow,props) in [(0.,vec![0..6,12..18],vec![15..18,21..24]),
            (math::PI,std::iter::once(6..12).collect(),vec![12..15,18..24])] {
            let cam=Camera{eye:V3::ZERO,att:Quat::from_heading_pitch_bank(yaw,0.,0.),near:0.1,fov_y:1.};
            let mut got=Vec::new();
            ranges(&grid.tiles,0,grid.indices.len() as u32,&cam,0.6,|r|got.push(r));
            assert_eq!(got,snow);
            got.clear();
            mesh.visible(&cam,0.6,|r|got.push(r));
            assert_eq!(got,props);
        }
    }

    #[test]
    fn opposite_seats_have_independent_ranges_and_keep_the_sky() {
        let mut mesh=Mesh::default();
        for z in [12.,18.,-20.,-12.,-90.] {
            mesh.tri(v3(-1.,0.,z),v3(1.,0.,z),v3(0.,1.,z),[1.;3]);
            if z!= -90. {mesh.finish_tile();}
        }
        for (yaw,want) in [(0.,vec![0..6,12..15]),(math::PI,std::iter::once(6..15).collect())] {
            let cam=Camera {eye:v3(0.,0.,0.),att:Quat::from_heading_pitch_bank(yaw,0.,0.),near:0.1,fov_y:1.};
            let mut got=Vec::new();
            mesh.visible(&cam,0.8,|r|got.push(r));
            assert_eq!(got,want);
        }
    }

    #[test]
    fn each_seat_gets_visible_crowns_and_only_its_own_close_branches() {
        let mut mesh=Mesh::default();
        let triangle=|m:&mut Mesh|m.tri(V3::ZERO,V3::RIGHT,V3::UP,[1.;3]);
        triangle(&mut mesh); // sky
        for (x,z) in [(0.,600.),(0.,-50.),(0.,120.),(0.,-900.),(0.,-70.),(15.,50.)] {
            mesh.plant(0,v3(x,-5.,z),10.,0.,1.);
        }
        let mut core=Mesh::default();
        let mut detail=Mesh::default();
        triangle(&mut core);
        triangle(&mut detail);
        mesh.crown(core,detail);
        let mut instances=Vec::new();
        for (yaw,expected) in [(0.,[120.,50.,600.]),(math::PI,[-50.,-70.,-900.])] {
            let cam=Camera {eye:V3::ZERO,att:Quat::from_heading_pitch_bank(yaw,0.,0.),near:0.1,fov_y:1.};
            let mut sky=vec![];
            mesh.visible(&cam,0.45,|range|sky.push(range));
            assert_eq!(sky.len(),1);
            assert_eq!(sky[0],0..3);
            // The last root is off the edge of a narrow pane but its branches can enter it.
            assert_eq!(mesh.3.batches(&cam,0.45,&mut instances),[(3..6,0..3),(6..9,0..2)]);
            assert_eq!(instances.iter().map(|p|p[0][2]).collect::<Vec<_>>(),expected);
        }
    }

    #[test]
    fn banked_frustum_keeps_every_projected_point() {
        for aspect in [0.45,0.88,1.78,2.21] {
            let cam=Camera {eye:v3(8.,42.,-7.),att:Quat::from_heading_pitch_bank(-1.7,-0.37,0.41),near:0.1,fov_y:1.18};
            let clip=planes(&cam,aspect);
            let mut kept=0;
            for x in -20..20 {
                for y in -14..14 {
                    let p=v3(x as f64*3.,y as f64*4.,12.);
                    let tile=Tile {end:3,centre:p+v3(2.,-4.,3.),half:v3(2.,4.,3.)};
                    if cam.project(aspect,p).is_some_and(|(u,v)|u.abs()<=1. && v.abs()<=1.) {
                        assert!(tile.visible(cam.eye,&clip));
                        kept+=1;
                    }
                }
            }
            assert!(kept>0);
        }
    }
}
