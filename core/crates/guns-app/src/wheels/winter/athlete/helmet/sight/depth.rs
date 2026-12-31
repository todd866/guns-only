//! Measure the visible silhouette of a held glove against the same opaque
//! triangles sent to the renderer. A palm on screen can still be behind a knee.
use super::*;
mod profile;

const N:usize=20;
type Depth=[[f64;N];N];

struct Crop {
    cam:Camera,
    x:f64,y:f64,
    sx:f64,sy:f64,
}

fn view(cam:Camera,xyz:[f32;3])->V3 {
    let [x,y,z]=xyz.map(f64::from);
    cam.att.unrotate(v3(x,y,z)-cam.eye)
}

impl Crop {
    // A fixed sample count per glove even on a half-width screen.
    fn glove(cam:Camera,mesh:&Mesh)->Self {
        let (mut l,mut r,mut b,mut t)=(f64::MAX,f64::MIN,f64::MAX,f64::MIN);
        for [xyz,_,_] in mesh.streams()[0] {
            let p=view(cam,*xyz);
            assert!(p.z>cam.near);
            l=l.min(p.x/p.z);r=r.max(p.x/p.z);
            b=b.min(p.y/p.z);t=t.max(p.y/p.z);
        }
        assert!(l<r && b<t);
        Self{cam,x:l,y:b,sx:N as f64/(r-l),sy:N as f64/(t-b)}
    }

    fn raster(&self,mesh:&Mesh,omit:std::ops::Range<usize>)->Depth {
        let mut depth=[[0.;N];N];
        for (index,tri) in mesh.streams()[0].as_chunks::<3>().0.iter().enumerate() {
            if omit.contains(&(3*index)) {continue}
            let point=|i:usize|view(self.cam,tri[i][0]);
            let mut a=point(2);
            let mut poly=[V3::ZERO;4];
            let mut n=0;
            // A binding or a thigh can cross the near plane.
            for b in [point(0),point(1),a] {
                let near=self.cam.near;
                if (a.z>=near)!=(b.z>=near) {
                    poly[n]=a.lerp(b,(near-a.z)/(b.z-a.z));
                    n+=1;
                }
                if b.z>=near {poly[n]=b;n+=1;}
                a=b;
            }
            for v in &mut poly[..n] {
                *v=v3((v.x/v.z-self.x)*self.sx,(v.y/v.z-self.y)*self.sy,1./v.z);
            }
            for i in 2..n {triangle(&mut depth,poly[0],poly[i-1],poly[i]);}
        }
        depth
    }
}

// Interpolate reciprocal depth at sample centres. The closest surface wins.
fn triangle(buf:&mut Depth,a:V3,b:V3,c:V3) {
    let x0=a.x.min(b.x).min(c.x) as usize;
    let y0=a.y.min(b.y).min(c.y) as usize;
    let x1=a.x.max(b.x).max(c.x).ceil() as usize;
    let y1=a.y.max(b.y).max(c.y).ceil() as usize;
    if x0>=N || y0>=N || x1==0 || y1==0 {return}
    let u=b-a;
    let v=c-a;
    let area=u.x*v.y-u.y*v.x;
    if area.abs()<1e-10 {return}
    for (j,row) in buf.iter_mut().enumerate().take(y1).skip(y0) {
        let y=j as f64+0.5-a.y;
        for (i,d) in row.iter_mut().enumerate().take(x1).skip(x0) {
            let x=i as f64+0.5-a.x;
            let s=(x*v.y-y*v.x)/area;
            let t=(y*u.x-x*u.y)/area;
            if s>=0. && t>=0. && s+t<=1. {*d=d.max(a.z+s*u.z+t*v.z);}
        }
    }
}

fn visibility(cam:Camera,aspect:f64,hand:&Mesh,other:&Mesh,omit:std::ops::Range<usize>)->f64 {
    let crop=Crop::glove(cam,hand);
    let glove=crop.raster(hand,0..0);
    let body=crop.raster(other,omit);
    let (mut total,mut clear)=(0,0);
    let half=(cam.fov_y*0.5).tan();
    for (i,&g) in glove.iter().flatten().enumerate() {
        if g==0. {continue}
        total+=1;
        // Offscreen parts of the glove count against its visible area.
        let x=crop.x+((i%N)as f64+0.5)/crop.sx;
        let y=crop.y+((i/N)as f64+0.5)/crop.sy;
        if x.abs()<=half*aspect && y.abs()<=half && g>body[i/N][i%N] {clear+=1;}
    }
    assert!(total>0);
    f64::from(clear)/f64::from(total)
}

pub(super) fn held(s:&Seat,cam:Camera,p:&Pose,second:bool,aspect:f64)->[Option<f64>;2] {
    let pal=palette(second);
    let motion=Motion{grip:s.line.grip,reach:s.line.reach,..Default::default()};
    let mut lower=Mesh::default();
    draw_legs(&mut lower,p,&pal);
    draw_boots(&mut lower,p,&pal,s.gear==1);
    if s.gear==0 {draw_skis_and_bindings(&mut lower,p,&pal);}
    else {draw_snowboard_and_bindings(&mut lower,p,&pal);}
    [0,1].map(|side| {
        if !holds(s,second,side) {return None}
        let mut hand=Mesh::default();
        glove::draw(&mut hand,p,&pal,side,&s.rider,motion);
        Some(visibility(cam,aspect,&hand,&lower,0..0))
    })
}

// Project the actual glove and deck through the last 95 mm in board space.
// Look down from above for the thumb or up from below for the fingers.
// A negative result means the pad crosses the corresponding deck surface.
fn clearance(p:&Pose,hand:&Mesh,span:std::ops::Range<usize>,board:&Mesh,start:f64,side:f64)->f64 {
    deck_gap(p,hand,span,board,[-0.047,start],side)
}

fn deck_gap(p:&Pose,hand:&Mesh,span:std::ops::Range<usize>,board:&Mesh,[x0,z0]:[f64;2],side:f64)->f64 {
    let patch=|mesh:&Mesh,span:std::ops::Range<usize>,sign:f64| {
        let mut depth=[[f64::NEG_INFINITY;N];N];
        let (triangles,rest)=mesh.streams()[0][span].as_chunks::<3>();
        assert!(rest.is_empty());
        for tri in triangles {
            let [a,b,c]=tri.map(|[xyz,_,_]| {
                let [x,y,z]=xyz.map(f64::from);
                let v=P(x,y,z).sub(p.board_origin);
                let b=p.board_b;
                v3((v.dot(b.r)-x0)*N as f64/0.094,
                    (v.dot(b.f)-z0)*N as f64/0.095,sign*v.dot(b.u))
            });
            triangle(&mut depth,a,b,c);
        }
        depth
    };
    let pad=patch(hand,span,-side);
    let face=patch(board,0..board.streams()[0].len(),side);
    pad.iter().flatten().zip(face.iter().flatten()).map(|(lo,hi)|-lo-hi).fold(f64::INFINITY,f64::min)
}

#[test]
fn indy_hooks_the_base_and_presses_the_thumb_on_the_print() {
    // Measure contact on the actual emitted triangles. The wrist can
    // hit its mark even when a closed fist passes through the edge.
    for second in [false,true] {
        for switch in [false,true] {indy_sweep(second,switch);}
    }
}

fn indy_sweep(second:bool,switch:bool) {
    let mut contacts=0;
    let mut opened=false;
    let mut released=false;
    let lip=1186;
    let release=1369-24;
    let mut s=Seat::new(1,if second {1.6}else{-1.6});
    s.run=PARK;s.ready();s.begin();s.first_person=true;s.switch=switch;
    let back=usize::from(!second);
    for tick in 0..release+14 {
        if tick>=lip-24 {s.input.turn=if second {1.}else{-1.};}
        s.grab=(lip..release).contains(&tick);
        s.tick(false);
        if tick<lip {continue}
        let mut r=s.rider;
        let angle=s.spin+if switch {PI}else{0.};
        r.yaw+=angle+s.shifty(second);
        let hill=surface(r.x,r.z,false);
        let mut grade=[hill.dx,hill.dz];
        let motion=Motion{posture:s.snow_posture(&mut grade),twist:s.twist(s.shifty(second)),
            reach:s.line.reach,held:Some(s.held),indy_fold:s.indy_fold(),reverse:reverse(angle),..Default::default()};
        let pal=palette(second);
        let mut p=compute_pose(&r,second,grade,0.,motion);
        for near in [false,true] {
            let mut hand=Mesh::default();
            if near {helmet_sleeves(&mut p,s.camera(16./9.),16./9.,&r,motion);}
            let mut board=Mesh::default();
            draw_snowboard_and_bindings(&mut board,&p,&pal);
            let (thumb,count,size)=if near {
                (glove::draw(&mut hand,&p,&pal,back,&r,motion),4,126)
            }else{
                tailor::arm(&mut hand,&p,&pal,back,glove::wrap(false,true,motion));
                let end=hand.streams()[0].len();
                (end-75..end,1,120)
            };
            let pos=[if second {-0.149}else{0.055},-0.180];
            let gap=|span,side|deck_gap(&p,&hand,span,&board,pos,side)*1000.;
            let digits:Vec<_>=(1..=count).map(|i| {
                let start=thumb.start-size*i;
                gap(start..start+size,-1.)
            }).collect();
            let top=gap(thumb,1.);
            let load=p.indy.pressure;
            let band=board.streams()[0].iter().map(|v|(v[2][2]*0.5).floor() as u32).max().unwrap();
            if (lip+21..=release).contains(&(tick+1)) {
                contacts+=1;
                assert_eq!(band,if second {32}else{16});
                assert_eq!(load,1.);
                for gap in std::iter::once(&top).chain(&digits) {
                    assert!((0.0..3.0).contains(gap),
                        "second {second} switch {switch} helmet {near} tick {tick} mm {top} {digits:?}");
                }
            }else if tick==release {
                opened=true;
                assert!(load<0.75 && band>0);
                assert!(top>1.8 && digits.iter().all(|&d|d>1.8));
            }else if tick>=release+3 {
                released=true;
                assert_eq!(band,0);
                assert_eq!(load,0.);
            }else{
                assert!(load<1.);
            }
        }
    }
    assert!(contacts>250 && opened && released);
}

#[test]
fn a_short_indy_opens_without_leaving_a_shadow_or_a_paid_grab() {
    let mut s=Seat::new(1,-1.6);
    s.run=PARK;s.ready();s.begin();
    let end=1186+Grip::Standard.ticks()-1;
    let mut loaded=0.;
    for tick in 0..1380 {
        s.grab=(1186..end).contains(&tick);
        s.tick(false);
        if tick<end-1 || tick>end+14 {continue}
        let motion=Motion{reach:s.line.reach,held:Some(s.held),indy_fold:s.indy_fold(),posture:s.snow_posture(&mut [0.;2]),..Default::default()};
        let p=compute_pose(&s.rider,false,[0.;2],0.,motion);
        if tick<end {
            loaded=p.indy.pressure;
        }else{
            let mut board=Mesh::default();
            draw_snowboard_and_bindings(&mut board,&p,&palette(false));
            assert_eq!(p.indy.pressure,0.);
            assert!(board.streams()[0].iter().all(|v|v[2][2]<=1.));
        }
    }
    assert!(loaded>0. && loaded<1.);
    assert!(!s.last.grab && s.falls==0 && s.rider.grounded);
}

#[test]
fn tail_grab_thumb_braces_the_topsheet() {
    // The b-tail-35 visor shot had a spot of leather on the running base
    // at (1056,844) in 1080p. Measure the actual pad and deck in board
    // space so changing the camera cannot hide a penetration.
    let lip=1186;
    let release=1369-24;
    for second in [false,true] {
        let mut s=Seat::new(1,if second {1.6}else{-1.6});
        s.run=PARK;s.ready();s.begin();s.first_person=true;
        s.line.grip=Grip::Back;
        let mut held=0;
        let mut closest=f64::INFINITY;
        let mut farthest=0_f64;
        for tick in 0..release {
            if tick>=lip-24 {s.input.turn=if second {1.}else{-1.};}
            s.grab=tick>=lip;
            s.tick(false);
            if s.line.reach<=0.9999 {continue}
            held+=1;
            let (_,p)=rider(&s,second,16./9.);
            let pal=palette(second);
            let mut board=Mesh::default();
            draw_snowboard_and_bindings(&mut board,&p,&pal);
            let mut hand=Mesh::default();
            let motion=Motion{grip:s.line.grip,reach:s.line.reach,..Default::default()};
            let thumb=glove::draw(&mut hand,&p,&pal,usize::from(!second),&s.rider,motion);

            let gap=clearance(&p,&hand,thumb,&board,-0.780,1.);
            closest=closest.min(gap);
            farthest=farthest.max(gap);
            assert!((0.0..0.003).contains(&gap),"second {second} tick {tick} thumb gap {gap} m");
        }
        assert!(held>=140);
        eprintln!("tail thumb second {second} over {held} ticks: {closest:.6} to {farthest:.6} m");
    }
}

#[test]
fn nose_grab_pinches_the_deck_in_both_stances() {
    // Repeat clear-helmet-held and its mirror, from full closure until
    // release. A clear thumb alone can hide fingers cutting into the base.
    let lip=1186;
    let release=1369-24;
    for (second,near) in [(false,true),(true,true),(false,false),(true,false)] {
        let mut s=Seat::new(1,if second {1.6}else{-1.6});
        s.run=PARK;s.ready();s.begin();s.first_person=near;
        s.line.grip=Grip::Front;
        let mut held=0;
        let mut cuff=f64::INFINITY;
        let mut closest=[f64::INFINITY;2];
        let mut farthest=[f64::NEG_INFINITY;2];
        for tick in 0..release {
            s.input.turn=if (lip-24..lip+98).contains(&tick) {if second {-1.}else{1.}}else{0.};
            s.grab=tick>=lip;
            s.tick(false);
            if s.line.reach<=0.9999 {continue}
            // The chase board finishes lifting on the eighteenth step.
            if !near && s.air<18 {continue}
            held+=1;
            let motion=Motion{grip:s.line.grip,reach:s.line.reach,..Default::default()};
            let (p,hint)=if near {
                let (cam,p)=rider(&s,second,16./9.);
                let right=cam.att.right();
                (p,P(right.x,right.y,right.z))
            }else{
                let mut p=spin::pose(&s,second);
                glove::outside_nose(&mut p,motion);
                let hint=p.torso_b.r;
                (p,hint)
            };
            let pal=palette(second);
            let mut board=Mesh::default();
            draw_snowboard_and_bindings(&mut board,&p,&pal);
            let mut hand=Mesh::default();
            let (thumb,count,size,pad)=if near {
                tailor::shell(&mut hand,&p,&pal,usize::from(second),hint);
                (glove::draw(&mut hand,&p,&pal,usize::from(second),&s.rider,motion),4,126,18)
            }else{
                tailor::arm(&mut hand,&p,&pal,usize::from(second),1.);
                let end=hand.streams()[0].len();
                (end-75..end,1,120,24)
            };
            // The four fingers precede the thumb, with the same rings
            // and six closing triangles on each tip. Only the returning
            // pads belong beneath the deck. The knuckles lie above it.
            assert_eq!(thumb.len(),if near {42*3}else{75});
            let fingers=(0..count).map(|i| {
                let end=thumb.start-i*size;
                clearance(&p,&hand,end-pad..end,&board,0.725,-1.)
            }).fold(f64::INFINITY,f64::min);
            // A half turn exposes the base. The gauntlet must disappear
            // behind the board with the palm, never come through the base.
            let palm=0..thumb.start-count*size;
            for z in [0.640,0.725] {
                cuff=cuff.min(clearance(&p,&hand,palm.clone(),&board,z,1.));
            }
            let gaps=[clearance(&p,&hand,thumb,&board,0.725,1.),fingers];
            for (i,gap) in gaps.into_iter().enumerate() {
                closest[i]=closest[i].min(gap);
                farthest[i]=farthest[i].max(gap);
            }
        }
        assert!(held>=140);
        eprintln!("nose thumb and fingers second {second} near {near} over {held} ticks: {closest:.6?} to {farthest:.6?} m");
        eprintln!("gauntlet and palm second {second}: {cuff:.6} m");
        assert!(cuff>=0. && cuff.is_finite(),"{second} palm or cuff enters board by {} m",-cuff);
        for (i,pad) in ["thumb","fingers"].into_iter().enumerate() {
            assert!(closest[i]>=0. && farthest[i]<0.003,
                "second {second} {pad} gap {} to {} m",closest[i],farthest[i]);
        }
    }
}

#[derive(Default)]
struct Sweep {
    visible:f64,
    hidden:u32,
    streak:u32,
}

#[test]
fn standard_grabs_clear_the_riders_legs() {
    for gear in [0,1] {
        let mut samples=0;
        let mut below_half=0;
        let mut visible=0.;
        for second in [false,true] {
            let mut s=Seat::new(gear,if second {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();s.first_person=true;
            s.line.grip=Grip::Standard;
            for _ in 0..1320 {
                s.grab=s.air>0;
                s.tick(false);
                if s.air==80 {break}
            }
            assert!(s.air==80 && s.line.reach>0.9999);
            for aspect in [0.46,0.89,1.78] {
                for edge in [0.,0.6,-0.6] {
                    s.rider.edge=edge;
                    let mut hands=[Sweep::default(),Sweep::default()];
                    for degrees in (0..360).step_by(10) {
                        s.spin=f64::from(degrees)*PI/180.;
                        let (cam,p)=rider(&s,second,aspect);
                        let view=held(&s,cam,&p,second,aspect);
                        for (side,sweep) in hands.iter_mut().enumerate() {
                            let Some(f)=view[side] else {continue};
                            sweep.visible+=f;
                            samples+=1;
                            visible+=f;
                            // Either stance can be held indefinitely. During a turn a
                            // knee may pass the glove, but only for a short arc.
                            if degrees%180==0 {
                                assert!(f>0.65,"{gear} {second} {aspect} {edge} {side} at {degrees} saw {f}");
                            }
                            if f<0.5 {
                                below_half+=1;
                                sweep.hidden+=1;
                                sweep.streak+=1;
                                assert!(sweep.streak<=3,"{gear} {second} {aspect} {edge} {side} at {degrees}");
                            }else{
                                sweep.streak=0;
                            }
                        }
                    }
                    for (side,sweep) in hands.iter().enumerate() {
                        if !holds(&s,second,side) {continue}
                        assert!(sweep.hidden<=6 && sweep.visible/36.>0.75,
                            "{gear} {second} {aspect} {edge} {side} hidden {} visible {}",sweep.hidden,sweep.visible/36.);
                    }
                }
            }
        }
        assert_eq!(samples,if gear==0 {1296}else{648});
        // Check the whole circle as well as individual angles. A knee
        // repeatedly hiding a short hold can pass the streak limit.
        if gear==1 {
            assert!(below_half<=40 && visible>0.92*f64::from(samples),
                "Indy: {below_half} below half, mean {}",visible/f64::from(samples));
        }
        println!("glove {gear} legs+kit avg {:.3} below half {below_half}/{samples}",visible/f64::from(samples));
    }
}
