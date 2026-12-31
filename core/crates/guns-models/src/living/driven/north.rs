//! Northline V8. All body sections share the same waist, greenhouse
//! corners and axle stations. Coordinates are metres in the sprung frame.
use super::*;
use std::f32::consts::{PI,TAU};
type P = [f32;3];
const MID: P = [0.,0.54,0.];
const BLACK: Ink = ink([0.008,0.009,0.012],Stuff::Dull);
const NICKEL: Ink = ink([0.53,0.51,0.46],Stuff::Brushed);
const GOLD: Ink = ink([0.78,0.43,0.115],Stuff::Brushed);
const LEATHER: Ink = ink([0.20,0.067,0.026],Stuff::Dull);
const ENDS: [f32;2] = [-2.20,2.21];
const BASE: [f32;2] = [-1.76,0.69];
const TOP: [f32;2] = [-0.75,0.04];
fn lerp(a:f32,b:f32,t:f32)->f32 { a+(b-a)*t }
fn width(z:f32)->f32 {
    0.883 + 0.045*(-3.8*(z+1.37).powi(2)).exp() + 0.039*(-4.*(z-1.36).powi(2)).exp()
        - 0.078*((z.abs()-1.67).max(0.)/0.56).powi(2)
}
fn waist(z:f32)->f32 {
    0.85 - 0.014*z + 0.052*(-3.1*(z+1.36).powi(2)).exp() + 0.031*(-5.*(z-1.42).powi(2)).exp()
        - 0.10*((z-1.6).max(0.)/0.65).powi(2)
}
fn edge(z:f32)->f32 { width(z)-0.109 }
fn screen(u:f32,t:f32,end:usize)->P {
    let z=lerp(BASE[end],TOP[end],t);
    let w=lerp(edge(BASE[end]),0.608,t)+0.024*t*(1.-t);
    let y=lerp(waist(BASE[end]),1.285,t);
    [w*u,y+(1.-u*u)*lerp(0.028,0.056,t),z]
}
fn side_glass(h:f32,u:f32,t:f32)->P {
    let a=screen(h,t,0);
    let b=screen(h,t,1);
    let z=lerp(a[2],b[2],u);
    let s=lerp(BASE[0],BASE[1],u);
    let bow=waist(s)-lerp(waist(BASE[0]),waist(BASE[1]),u);
    let swell=edge(s)-lerp(edge(BASE[0]),edge(BASE[1]),u);
    [lerp(a[0],b[0],u)+h*(swell*(1.-t)+0.067*u*(1.-u)*t),
     lerp(a[1],b[1],u)+bow*(1.-t)+0.105*u*(1.-u)*t,z]
}

pub fn glass()->Solid {
    let mut s=Solid::default();
    for end in 0..2 {
        road_pane(&mut s,[14,4],[7.,5.][end],|i,j|screen(i as f32/7.-1.,j as f32/4.,end),[0.,1.,-0.3]);
    }
    both(|h|road_pane(&mut s,[16,5],6.,|i,j|side_glass(h,i as f32/16.,j as f32/5.),MID));
    s
}

pub fn shell()->Solid {
    let mut s=Solid::default();
    s.block([-0.61,0.168,-2.14],[0.61,0.31,2.16],&BLACK);
    for end in 0..2 {
        let point=|u:f32,t:f32| {
            let z=lerp(BASE[end],ENDS[end],t);
            let crown=(1.-u*u)*0.028;
            let swage=if end==1 {
                (0.063*(-(u/0.37).powi(4)).exp()+0.025*(-((u.abs()-0.84)/0.14).powi(2)).exp())*(PI*t).sin()
            } else { 0.04*t.powi(3)*(1.-u*u) };
            [edge(z)*u,waist(z)+crown+swage,z]
        };
        s.skin([16,if end==1 {8} else {3}],|i,j|point(i as f32/8.-1.,j as f32/if end==1 {8.} else {3.}),MID,&PAINT);
        both(|h|{
            let pillar=|u:f32,t:f32| {
                let mut p=screen(h*(1.-u),t,end);
                p[2]+=if end==1 {0.008} else {-0.008};
                p
            };
            // The inset liner bridges the two flanges when viewed from the seat.
            s.skin([1,5],|i,j|{
                let mut v=screen(h,j as f32/5.,end);
                if i==0 { v[2]+=if end==1 {0.008} else {-0.008}; }
                else { v[0]+=h*0.008; }
                v
            },MID,&BLACK);
            s.skin([1,5],|i,j|pillar(i as f32*if end==1 {0.062} else {0.135},j as f32/5.),MID,&PAINT);
            s.skin([1,5],|i,j|{
                let span=if end==1 {0.027} else {0.22-0.13*j as f32/5.};
                let mut p=side_glass(h,if end==1 {1.-i as f32*span} else {i as f32*span},j as f32/5.);
                p[0]+=0.008*h;
                p
            },MID,&PAINT);
        });
    }
    s.skin([12,5],|i,j|{
        let u=i as f32/6.-1.;
        let t=j as f32/5.;
        [u*(0.608+0.067*t*(1.-t)),1.285+0.056*(1.-u*u)+0.105*t*(1.-t),lerp(TOP[0],TOP[1],t)]
    },MID,&PAINT);
    s
}

// Vertical section from the inner window seal over the fender crown.
fn shoulder(h:f32,z:f32,t:f32)->P {
    let a=t*PI*0.5;
    [h*(edge(z)+0.109*a.sin()),waist(z)-0.078*(1.-a.cos()),z]
}
fn flank(h:f32,z:f32,y:f32)->P {
    let t=((waist(z)-0.078-y)/0.56).clamp(0.,1.);
    // Fade the door scallop to a straight edge where the arch takes over.
    let distance=((z+1.35).abs().min((z-1.39).abs())-0.403).max(0.);
    let swell=(distance/0.27).min(1.)*0.018*(TAU*t).sin();
    [h*(width(z)-0.064*t+swell),y,z]
}

pub fn sides()->Solid {
    let mut s=Solid::default();
    both(|h|{
        s.skin([19,3],|i,j|shoulder(h,lerp(ENDS[0],ENDS[1],i as f32/19.),j as f32/3.),MID,&PAINT);
        for (a,b) in [(-2.20,-1.752),(1.792,2.21)] {
            s.skin([4,4],|i,j|{
                let z=lerp(a,b,i as f32/4.);
                flank(h,z,lerp(waist(z)-0.078,0.18,j as f32/4.))
            },MID,&PAINT);
        }
        for axle in [-1.35,1.39] {
            let arch=|i:u32|{
                let (sn,cs)=(PI*i as f32/14.).sin_cos();
                (axle+0.402*cs,0.34+0.398*sn)
            };
            s.skin([14,1],|i,j|{
                let (z,y)=arch(i);
                flank(h,z,if j==0 {y} else {waist(z)-0.078})
            },MID,&PAINT);
            for i in 0..14 {
                let point=|k:u32,inset:bool|{
                    let (z,y)=arch(k);
                    let mut p=flank(h,z,y);
                    if inset {p[0]=0.58*h;}
                    p
                };
                s.face(&[point(i,false),point(i+1,false),point(i+1,true),point(i,true)],
                    [0.,1.2,axle],&BLACK);
            }
        }
        side(&mut s,h,[0.68,0.858],[0.153,0.204],[-0.948,0.988],&IRON);
        side(&mut s,h,[0.83,0.86],[0.184,0.197],[-0.946,0.982],&NICKEL);
    });
    s
}

// The valance curls under the nose. Recess the black insert behind
// the rolled edge, leaving the surrounds proud of the grille.
fn end_panel(s:&mut Solid,end:usize) {
    let z=ENDS[end];
    let f=if end==1 {1.} else {-1.};
    let top=waist(z);
    let point=|i:u32,j:u32|{
        let u=i as f32/8.-1.;
        if i==0 || i==16 {
            return flank(u,z,lerp(top-0.078,0.18,j as f32/4.));
        }
        if j==0 {
            return [edge(z)*u,top+(1.-u*u)*if end==1 {0.028} else {0.068},z];
        }
        let x=u*width(z);
        let (y,d,w)=[(top-0.09,0.026,1.),(0.39,0.033,0.956),
            (0.30,0.041,0.945),(0.18,-0.052,0.91)][j as usize-1];
        [x*w,y,z+f*(d-0.021*u.powi(4))]
    };
    s.skin([16,4],point,MID,&PAINT);
    for (h,i,k) in [(-1.,1,0),(1.,15,16)] {
        let rim=|j|shoulder(h,z,j as f32/3.);
        s.face(&[point(i,0),rim(0),rim(1),rim(2),point(k,0)],MID,&PAINT);
    }
    let (lo,hi)=if end==1 {(0.405,0.671)} else {(0.465,0.786)};
    let plate=|x:f32,y:f32,d:f32|[x,y,z+f*(0.047+d-0.016*x*x)];
    let strip=|s:&mut Solid,x:f32,y:f32,w:f32,t:f32,d:f32,ink:Ink|{
        s.face(&[plate(x-w,y-t,d),plate(x+w,y-t,d),plate(x+w,y+t,d),plate(x-w,y+t,d)],MID,&ink);
    };
    strip(s,0.,(hi+lo)*0.5,0.762,(hi-lo)*0.5,0.,BLACK);
    for y in [lo,hi] {strip(s,0.,y,0.764,0.008,0.006,NICKEL);}
    if end==1 {
        for i in 0..8 {
            strip(s,0.,lo+0.026+i as f32*0.031,0.483,0.006,0.009,STEEL);
        }
        strip(s,0.,0.277,0.507,0.051,0.0,BLACK);
        for i in -7..=7 { strip(s,i as f32*0.064,0.276,0.006,0.049,0.003,IRON); }
        strip(s,0.,0.531,0.077,0.061,0.014,BLACK);
        for hand in [-1.,1.] {
            let emblem=|x:f32,y:f32|plate(hand*x,y,0.018);
            s.face(&[emblem(0.,0.484),emblem(0.074,0.568),emblem(0.026,0.551),emblem(0.,0.518)],MID,&GOLD);
        }
    } else {
        strip(s,0.,0.37,0.208,0.082,0.003,BLACK);
        strip(s,0.,0.37,0.168,0.061,0.006,FACE);
        for x in [-0.14,0.14] {strip(s,x,0.408,0.008,0.007,0.01,IRON);}
        for i in -4..=4 {strip(s,i as f32*0.038,0.635,0.009,0.024,0.012,GOLD);}
        strip(s,0.,0.812,0.245,0.011,0.002,TAIL);
    }
    both(|h|{
        let (x,y,r) = if end==1 {(0.613,0.539,0.119)} else {(0.607,0.626,0.111)};
        let lamp=|s:&mut Solid,centre:f32,r:f32,n:u32|{
            let p=|i:u32,radius:f32,d:f32|{
                let (sn,cs)=(i as f32*TAU/n as f32).sin_cos();
                plate(h*centre+r*radius*cs,y+r*radius*sn,d)
            };
            let mut band=|a,b,d,e,paint| {
                s.skin([n,1],|i,j|if j==0 {p(i,a,d)} else {p(i,b,e)},[h*centre,y,z],&paint);
            };
            band(1.,0.85,0.004,0.025,NICKEL);
            band(0.85,0.76,0.025,0.014,IRON);
            band(0.76,0.48,0.014,0.022,if end==1 {LAMP} else {TAIL});
            s.face(&(0..n).map(|i|p(i,0.48,0.022)).collect::<Vec<_>>(),MID,if end==1 {&GLASS} else {&BLACK});
            let (core,paint)=if end==1 {(0.27,LAMP)} else if centre<0.4 {
                (0.45,ink([0.46,0.49,0.52],Stuff::BackupLamp))
            } else {(0.24,TAIL)};
            s.face(&(0..n).map(|i|p(i,core,0.024)).collect::<Vec<_>>(),MID,&paint);
        };
        lamp(s,x,r,16);
        if end==0 { lamp(s,0.37,0.091,12); }
        strip(s,0.692*h,if end==1 {0.331} else {0.430},0.073,0.014,0.005,AMBER);
    });
}

pub fn nose()->Solid {
    let mut s=Solid::default();
    end_panel(&mut s,1);
    s.skin([16,3],|i,j|{
        let u=i as f32/8.-1.;
        let (y,z)=[(0.149,2.10),(0.145,2.308),(0.181,2.308),(0.196,2.13)][j as usize];
        [u*0.791,y+0.015*u*u,z-0.128*u.powi(4)]
    },[0.,0.17,2.18],&IRON);
    both(|h|{
        side(&mut s,h,[0.48,0.81],[0.366,0.389],[2.215,2.294],&NICKEL);
        for i in 0..5 {
            let z=0.824+i as f32*0.058;
            let slat=|u:f32,d:f32|{
                let t=(z+d-0.69)/1.52;
                let rise=0.063*(-(u/0.37).powi(4)).exp()+0.025*(-((u-0.84)/0.14).powi(2)).exp();
                [h*u*edge(z+d),waist(z+d)+0.028*(1.-u*u)+rise*(PI*t).sin()+0.005,z+d]
            };
            s.face(&[slat(0.44,0.),slat(0.73,0.),slat(0.70,0.029),slat(0.43,0.029)],MID,&IRON);
        }
    });
    s
}
pub fn tail()->Solid {
    let mut s=Solid::default();
    end_panel(&mut s,0);
    s.skin([12,3],|i,j|{
        let u=i as f32/6.-1.;
        let (y,z)=[(0.844,-2.044),(0.919,-2.185),(0.927,-2.23),(0.847,-2.191)][j as usize];
        [0.77*u,y+0.065*(1.-u*u)-0.051*u.powi(6),z+0.072*u.powi(4)]
    },MID,&PAINT);
    s
}

// The upper press line and the return above the sill catch different
// parts of the horizon. Use the same stations for the seams and skin.
fn door(h:f32,column:usize,row:usize)->P {
    let (t,bow)=[(0.,0.),(0.08,0.011),(0.16,0.016),(0.26,-0.004),(0.38,-0.015),
        (0.61,0.020),(0.74,0.033),(0.84,0.022),(0.92,0.012),(1.,0.)][row];
    let (base,drift,weight)=[(-0.948,0.,0.),(-0.85,0.07,0.64),(-0.65,0.05,0.93),
        (-0.32,0.02,1.),(0.,0.,1.),(0.34,0.03,1.),(0.63,0.07,0.95),
        (0.825,0.03,0.57),(0.988,0.,0.)][column];
    let z=base+drift*t;
    let top=waist(z)-0.078;
    let y=lerp(top,0.18,t);
    [h*(width(z)-0.064*((top-y)/0.56).min(1.)+weight*bow),y,z]
}

pub fn trim(electric:bool)->Solid {
    let mut s=Solid::default();
    both(|h|{
        // Two colour coachline and a fine door reveal.
        for (t,paint) in [(0.615,GOLD),(0.755,BLACK)] {
            s.skin([20,1],|i,j|{
                let mut p=shoulder(h,lerp(ENDS[0],ENDS[1],i as f32/20.),t+j as f32*0.063);
                p[0]+=h*0.008;
                p[1]+=0.006;
                p
            },MID,&paint);
        }
        for column in [1,6] {
            s.skin([1,9],|i,j|{
                let mut p=door(h,column,j as usize);
                p[0]+=h*0.004;
                p[2]+=0.009*i as f32;
                p
            },MID,&BLACK);
        }
        side(&mut s,h,[0.875,0.935],[0.694,0.723],[-0.777,-0.618],&NICKEL);
        // Window rubbers, quarter light divider and sail vents.
        for (a,b) in [(0.,0.038),(0.954,1.)] {
            s.skin([14,1],|i,j|{
                let mut p=side_glass(h,i as f32/14.,lerp(a,b,j as f32));
                p[0]+=h*0.009;
                p
            },MID,&NICKEL);
        }
        for (a,b) in [(0.343,0.365),(0.057,0.082),(0.105,0.130),(0.153,0.178)] {
            let post=a>0.3;
            s.skin([1,3],|i,j|{
                let mut p=side_glass(h,lerp(a,b,i as f32),j as f32/3.*if post {1.} else {0.33}+if post {0.} else {0.13});
                p[0]+=h*0.014;
                p
            },MID,if post {&NICKEL} else {&BLACK});
        }
        // Bullet mirror pod and recessed glass.
        s.limb([h*0.796,0.865,0.453],[h*0.954,0.942,0.413],[0.024,0.021],&IRON);
        let mirror=|i:u32,j:u32|{
            let (sn,cs)=(i as f32*TAU/10.).sin_cos();
            let (r,z)=[(0.96,0.356),(1.,0.412),(0.43,0.494)][j as usize];
            [h*(0.958+0.096*r*cs),0.972+0.053*r*sn,z]
        };
        s.skin([10,2],mirror,[h*0.958,0.972,0.412],&PAINT);
        let back=[h*0.958,0.972,0.412];
        door_mirror(&mut s,&(0..10).map(|i|mirror(i,0)).collect::<Vec<_>>(),back,[0.096*0.96,0.053*0.96],1.10);
        s.face(&(0..10).map(|i|mirror(i,2)).collect::<Vec<_>>(),back,&PAINT);
        if electric {
            // The battery floor ends in a finned diffuser in place of the pipes.
            for x in [0.23,0.43,0.63] {
                let p = |dx:f32,y,z| [h*(x+dx),y,z];
                for dx in [-0.009,0.009] {
                    s.face(&[p(dx,0.16,-2.28),p(dx,0.305,-2.20),p(dx,0.23,-1.94),p(dx,0.14,-1.94)],
                        [h*x,0.20,-2.13],&IRON);
                }
                s.face(&[p(-0.009,0.16,-2.28),p(0.009,0.16,-2.28),
                    p(0.009,0.305,-2.20),p(-0.009,0.305,-2.20)],MID,&STEEL);
            }
            return;
        }
        // Rolled, slash-cut stainless pipes set into the rear apron.
        let pipe=|i:u32,j:u32|{
            let (sn,cs)=(i as f32*TAU/12.).sin_cos();
            let (r,z)=[(0.054,-2.151),(0.058,-2.289),(0.047,-2.289)][j as usize];
            [h*0.566+r*cs,0.241+r*sn,z-r*sn*0.27]
        };
        s.skin([12,2],pipe,[h*0.566,0.241,-2.185],&STEEL);
        s.face(&(0..12).map(|i|pipe(i,2)).collect::<Vec<_>>(),MID,&BLACK);
    });
    s
}

pub fn cab()->Solid {
    let mut s=Solid::default();
    both(|h|s.skin([8,9],|i,j|door(h,i as usize,j as usize),MID,&PAINT));
    s.block([-0.734,0.243,-1.06],[0.734,0.3,0.67],&BLACK);
    s.block([-0.73,0.38,0.54],[0.73,0.807,0.681],&PLASTIC);
    s.block([-0.715,0.693,0.526],[0.715,0.746,0.54],&LEATHER);
    s.block([-0.112,0.302,-0.75],[0.112,0.484,0.55],&IRON);
    s.block([-0.728,0.32,-1.65],[0.728,0.816,-0.848],&SEAT);
    dash_skin(&mut s,[14,3],|i,j|{
        let u=i as f32/7.-1.;
        let (y,z)=[(0.73,0.51),(0.827,0.537),(0.853,0.70),(0.74,0.76)][j as usize];
        [0.781*u,y-0.024*u*u,z]
    },[0.,0.71,0.63],0.51,0.70,0.796);
    both(|h|{
        for axle in [-1.35,1.39] {
            side(&mut s,h,[0.557,0.58],[0.18,0.768],[axle-0.418,axle+0.418],&BLACK);
        }
        let x=0.36*h;
        side(&mut s,h,[0.732,0.78],[0.3,0.824],[-0.93,0.614],&SEAT);
        side(&mut s,h,[0.716,0.737],[0.64,0.72],[-0.78,0.54],&LEATHER);
        s.block([x-0.237,0.308,-0.603],[x+0.237,0.422,0.11],&LEATHER);
        s.shift=[x,0.,0.];
        s.slab(&[[-0.491,0.392,0.226],[-0.626,0.975,0.192],[-0.544,0.975,0.192],[-0.397,0.392,0.226]],&LEATHER,&SEAT);
        s.block([-0.125,0.962,-0.61],[0.125,1.124,-0.49],&SEAT);
        for r in [-0.178,0.178] {
            s.limb([r,0.432,-0.385],[r*0.87,0.946,-0.513],[0.051,0.037],&LEATHER);
        }
        s.shift=[0.;3];
    });
    for x in [0.018,0.41] {
        s.block([x-0.106,0.745,0.513],[x+0.106,0.794,0.541],&BLACK);
        for y in [0.754,0.766,0.778] {s.block([x-0.099,y,0.509],[x+0.099,y+0.004,0.517],&STEEL);}
    }
    s
}

pub(super) fn barrel()->Solid {
    let mut s=Solid::default();
    let point=|a:f32,r:f32,x:f32|[x,a.cos()*r,a.sin()*r];
    let ring=|i:u32,r,x|point(TAU*i as f32/32.,r,x);
    let profile=[(0.9,-0.32),(1.,-0.26),(1.,0.26),(0.94,0.338),(0.81,0.36),(0.671,0.324)];
    s.moves(Joint::Tyre);
    s.skin([32,5],|i,j|{let (r,x)=profile[j as usize];ring(i,r,x)},[0.;3],&ink([0.022,0.021,0.022],Stuff::Tread));
    s.moves(Joint::Fixed);
    for ((r,x),(r1,x1),paint) in [((0.678,0.324),(0.62,0.351),NICKEL),((0.62,0.351),(0.575,0.224),STEEL),
        ((0.575,0.224),(0.567,0.047),IRON)] {
        s.skin([32,1],|i,j|if j==0 {ring(i,r,x)} else {ring(i,r1,x1)},if r > 0.67 { [0.;3] } else { [1.,0.,0.] },&paint);
    }
    for (x,r,paint) in [(-0.32,0.9,BLACK),(0.064,0.51,ink([0.28,0.29,0.30],Stuff::RotorFace)),(0.263,0.21,STEEL),(0.278,0.106,BLACK)] {
        let n=if r>0.5 {32} else {12};
        s.face(&(0..n).map(|i|point(TAU*i as f32/n as f32,r,x)).collect::<Vec<_>>(),[0.;3],&paint);
    }
    s
}

pub fn wheel()->Solid {
    let mut s=barrel();
    let point=|a:f32,r:f32,x:f32|[x,a.cos()*r,a.sin()*r];
    for i in 0..5 {
        let a=TAU*i as f32/5.;
        let ridge=point(a,0.583,0.269);
        let root=point(a,0.145,0.292);
        for h in [-1.,1.] {
            let low=point(a+h*0.55,0.17,0.215);
            let high=point(a+h*0.151,0.582,0.224);
            s.face(&[low,high,ridge,root],[0.;3],if h>0. {&NICKEL} else {&STEEL});
            s.face(&[low,high,point(a+h*0.151,0.582,0.126),point(a+h*0.55,0.17,0.126)],point(a,0.32,0.20),&IRON);
        }
        let c=point(a+0.628,0.152,0.273);
        s.face(&(0..6).map(|k|{
            let p=point(TAU*k as f32/6.,0.028,0.);
            [c[0],c[1]+p[1],c[2]+p[2]]
        }).collect::<Vec<_>>(),[0.;3],&BLACK);
    }
    s.face(&(0..6).map(|k|point(TAU*k as f32/6.,0.073,0.282)).collect::<Vec<_>>(),[0.;3],&GOLD);
    s
}
