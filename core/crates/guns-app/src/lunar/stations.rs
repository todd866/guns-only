//! Scenery beyond the test range and the sample stations at its edge.
use super::*;

fn habitat(m:&mut Mesh,p:V3,paint:Paint) {
    let at=|y|p+UP*y;
    for (h,a,b,c) in [(0.,5.,5.,DARK),(1.,5.5,5.5,WHITE),(2.,5.6,5.6,paint),
                       (3.,5.5,5.5,GLASS),(4.,5.8,5.,WHITE),(5.,5.,3.8,WHITE),(6.,3.8,1.,STEEL)] {
        tube(m,at(h),at(h+1.),a,b,24,c);
    }
    tube(m,at(7.),at(12.),0.1,0.07,8,STEEL);
    tube(m,at(11.),at(12.)-Z,0.17,1.4,16,WHITE);
    for j in -2..=2 {
        let q=p+X*(j as f64*2.);
        tube(m,q-Z*5.,q+UP*4.-Z*5.,0.11,0.11,6,STEEL);
    }
}

fn aerostat(m:&mut Mesh,p:V3) {
    for j in -12..12 {
        let ring=|n:i32| {
            let a=n as f64*TAU/48.;
            (p+X*(sin(a)*40.),14.*cos(a))
        };
        let (a,r)=ring(j);
        let (b,s)=ring(j+1);
        tube(m,a,b,r,s,24,if matches!(j,-8|6|7){GOLD}else{WHITE});
    }
    for side in [-1.,1.] {
        let q=p+X*(side*8.)-UP*19.;
        tube(m,q,p+X*(side*18.),0.25,0.25,6,DARK);
        block(m,q,v3(4.,1.6,3.),STEEL);
    }
    block(m,p-UP*19.,v3(8.,1.4,3.),GLASS);
    quad(m,[p-X*36.,p-X*39.+UP*14.,p-X*31.+UP*14.,p-X*23.],GOLD);
}

pub(super) fn range(m:&mut Mesh,world:Go) {
    if world==Go::Venus {
        for i in 0..12 {
            let a=i as f64*TAU/12.;
            let p=forward(a)*260.+UP*(35.+36.*sin(5.*a));
            aerostat(m,p);
        }
        for i in 0..96 {
            let a=forward(i as f64*TAU/96.)*238.;
            let b=forward((i+1) as f64*TAU/96.)*238.;
            tube(m,a,a+UP*2.,0.15,0.12,6,WHITE);
            tube(m,a+UP*1.9,b+UP*1.9,0.1,0.1,6,GOLD);
        }
    }
    if world==Go::Astronaut {
        winter(m);
        for j in -3..=3 {
            let p=v3(j as f64*35.,0.,242.);
            block(m,p+UP*6.,v3(16.,6.,13.),STEEL);
            block(m,p+UP*5.-Z*13.,v3(12.,5.,0.2),GLASS);
            block(m,p+UP*12.,v3(16.5,0.4,14.),WHITE);
        }
        let p=v3(-165.,0.,176.);
        tube(m,p,p+UP*30.,4.,3.,8,WHITE);
        tube(m,p+UP*30.,p+UP*35.,6.,8.,8,GLASS);
        tube(m,p+UP*35.,p+UP*36.,8.4,8.4,8,GOLD);
    }
    for i in 0..3 {
        let p=site(world,i);
        let accent=[BLUE,[0.95,0.075,0.045],GOLD][i];
        if world==Go::Mars && i<2 {
            let q=p+Z*17.;
            insignia(m,q-X*5.-Z*6.,i==1);
            habitat(m,q,accent);
            habitat(m,q+X*14.,accent);
            tube(m,q+UP*2.,q+UP*2.+X*14.,1.4,1.4,12,WHITE);
            for j in 0..5 {
                let t=q-X*(9.+j as f64*3.5);
                tube(m,t,t+UP*1.4,0.1,0.1,6,STEEL);
                block(m,t+UP*1.45,v3(1.6,0.09,3.),GLASS);
            }
        }
        if matches!(world,Go::Venus|Go::Astronaut) {
            if world==Go::Astronaut {plough(m,p);}
            lane(m,p,accent);
            tube(m,p,p+UP*0.25,4.,4.,32,accent);
            block(m,p+UP,v3(1.7,0.8,1.),WHITE);
            block(m,p+UP*1.7,v3(1.9,0.12,1.2),accent);
            if world==Go::Venus {
                habitat(m,p+Z*15.,accent);
                for side in [-1.,1.] {
                    let q=p+X*(2.7*side);
                    tube(m,q,q+UP*3.,0.25,0.25,12,STEEL);
                    for y in [2.3,2.6,2.9] {
                        tube(m,q+UP*y,q+UP*(y+0.16),0.56,0.46,12,WHITE);
                    }
                    tube(m,q+UP*3.,q+UP*3.3,0.19,0.19,8,accent);
                }
            }
        }
    }
}

// Rigid mast panels, readable even when the crew arrive together.
fn insignia(m:&mut Mesh,origin:V3,china:bool) {
    let red=[0.96,0.035,0.025];
    let mast=origin+UP*7.;
    tube(m,origin,mast+UP*0.2,0.068,0.068,8,STEEL);
    let panel=|m:&mut Mesh,x:f64,y:f64,width:f64,height:f64,z:f64,col:Paint| {
        let p=mast+X*x-UP*y-Z*z;
        quad(m,[p,p-UP*height,p+X*width-UP*height,p+X*width],col);
    };
    if china {
        panel(m,0.,0.,3.,2.,0.,red);
        for (x,y,r) in [(0.5,0.5,0.32),(1.,0.2,0.11),(1.2,0.4,0.11),(1.2,0.7,0.11),(1.,0.9,0.11)] {
            let centre=mast+X*x-UP*y-Z*0.025;
            let ray=|i:i32|{
                let a=i as f64*TAU/10.;
                centre+(UP*cos(a)+X*sin(a))*r*if i%2==0 {1.}else{0.4}
            };
            for i in 0..10 {m.tri(centre,ray(i),ray(i+1),[1.5,1.1,0.045]);}
        }
    } else {
        for n in 0..13 {
            panel(m,0.,n as f64*0.14,3.46,0.14,0.,if n%2==0 {red}else{WHITE});
        }
        panel(m,0.,0.,1.38,0.98,0.02,[0.035,0.12,0.39]);
        for y in 0..9 {
            for x in 0..6-y%2 {
                panel(m,0.08+x as f64*0.23+(y%2) as f64*0.115,0.06+y as f64*0.1,0.06,0.06,0.04,WHITE);
            }
        }
    }
}

fn lane(m:&mut Mesh,target:V3,paint:Paint) {
    let end=target.flat();
    let u=end.unit();
    let side=UP.cross(u);
    let line=|m:&mut Mesh,a:f64,b:f64,width:f64,offset:f64,col:Paint| {
        let p=u*a+side*offset+UP*0.018;
        let q=p+u*(b-a);
        quad(m,[p-side*width,q-side*width,q+side*width,p+side*width],col);
    };
    for sign in [-1.,1.] {
        line(m,20.,end.length()-4.,0.11,3.2*sign,paint);
        line(m,20.,end.length()-4.,0.06,3.55*sign,WHITE);
    }
    let mut t=21.;
    while t<end.length()-7. {
        line(m,t,t+2.,0.095,0.,WHITE);
        t+=5.;
    }
}

// The same axis as the paint. Carry the lateral distance in the last
// colour channel for the tyre marks, without a second set of waypoints.
fn plough(m:&mut Mesh,target:V3) {
    let end=target.flat().length();
    let u=target.flat().unit();
    let side=UP.cross(u);
    let at=|t:f64,x:f64,h:f64|u*t+side*x+UP*h;
    let edge=|x|[0.44,0.42,x];
    let [a,b,c,d]=[at(19.5,-4.2,0.008),at(end,-4.2,0.008),at(end,4.2,0.008),at(19.5,4.2,0.008)];
    m.tinted_tri([a,b,c],[edge(-4.2),edge(-4.2),edge(4.2)]);
    m.tinted_tri([a,c,d],[edge(-4.2),edge(4.2),edge(4.2)]);
    for sign in [-1.,1.] {
        let crest=|t:f64|at(t,sign*(4.8+0.12*sin(t*1.7)),0.43+0.14*sin(t*0.68)+0.06*cos(t*3.1));
        let mut t=21.;
        while t<end {
            let b=(t+0.9).min(end);
            for x in [4.1,5.8] {
                quad(m,[at(t,sign*x,0.),crest(t),crest(b),at(b,sign*x,0.)],[0.43,0.425,0.42]);
            }
            t=b;
        }
    }
}

// Keep service equipment beyond the driving limit. Leave the approaches
// between the banks open where the painted lanes run out of the apron.
fn winter(m:&mut Mesh) {
    let tower=v3(-94.,0.,223.);
    let beam=|m:&mut Mesh,a,b|tube(m,a,b,0.22,0.22,5,DARK);
    for j in 0..10 {
        let p=tower+UP*(j as f64*5.);
        let colour=if j%3==0 {GOLD}else{WHITE};
        block(m,p,v3(5.,0.19,4.),colour);
        for side in [-1.,1.] {
            for sign in [-1.,1.] {
                let a=p+X*(side*4.5)+Z*(sign*3.5);
                beam(m,a,a+UP*5.);
                beam(m,a,a+UP*5.-X*(side*9.));
            }
        }
        let step=X*(if j%2==0 {1.}else{-1.});
        let start=p-step*4.-Z*4.8;
        beam(m,start+UP,start+UP*6.+step*8.);
        for k in 0..16 {
            block(m,start+(UP*5.+step*8.)*(k as f64/16.),v3(0.27,0.14,0.86),colour);
        }
    }
    block(m,tower+UP*50.,v3(6.,0.54,5.),WHITE);
    for side in [-1.,1.] {
        let p=tower+UP*51.+X*(side*5.);
        beam(m,p,p+UP*4.);
        block(m,p+UP*4.,v3(1.,0.5,0.65),[3.,2.2,1.3]);
    }
    for j in 0..3 {
        let q=tower-X*(13.+j as f64*11.);
        tube(m,q,q+UP*16.,4.7,4.7,16,STEEL);
        tube(m,q+UP*7.,q+UP*16.1,4.76,4.76,16,[0.81,0.9,0.98]);
        tube(m,q+UP*16.,q+UP*18.,4.77,0.2,16,WHITE);
        tube(m,q+UP*4.,q+UP*4.6,4.81,4.81,16,GOLD);
        let elbow=q-Z*6.+UP*3.;
        tube(m,elbow,elbow+Z*3.,0.46,0.46,8,DARK);
        tube(m,elbow,elbow-UP*2.,0.46,0.46,8,DARK);
    }
    tube(m,tower-Z*6.+UP,tower-Z*6.+UP-X*36.,0.5,0.5,8,GOLD);
    m.finish_tile();
    for j in 0..480 {
        let a=j as f64;
        let q=forward(a*2.4+0.021*sin(a*7.))*(251.+12.*sin(a*43.));
        let p=q+UP*(skyline(Go::Astronaut,q.x,q.z)-1.);
        let h=5.+9.*sq(sin(a*5.7));
        // Stagger the boughs. Each dark skirt carries a smaller, uneven
        // shelf of snow, leaving the tips and the underside exposed.
        for k in 0..6 {
            let t=k as f64;
            let root=p+UP*h*(0.07+0.144*t);
            let r=h*(0.188-0.024*t);
            let tip=root+UP*h*0.26;
            let branch=|i:f64| {
                let angle=a+t*2.4+i*TAU/9.;
                let reach=r*(0.87+0.19*sin(angle*4.+a));
                root+forward(angle)*reach+UP*r*0.19*cos(angle*3.+t)
            };
            for i in 0..9 {
                let l=branch(i as f64);
                let b=branch(i as f64+1.);
                let cap=|q:V3|q+(root-q)*0.12+UP*r*0.31;
                m.tri(l,b,tip,[0.018,0.069,0.042]);
                m.tri(cap(l),cap(b),tip+UP*r*0.12,[0.83,0.88,0.94]);
            }
        }
    }
    m.finish_tile();
    for j in 0..128 {
        let a=j as f64*TAU/128.;
        let d=forward(a);
        if (0..3).any(|k| d.dot(site(Go::Astronaut,k).flat().unit())>0.96) {continue}
        let bank=|b:f64|forward(b)*(20.95+0.15*sin(19.*b))+UP*(0.22+0.09*sin(11.*b));
        let b=a+TAU/128.;
        for r in [20.,22.] {
            quad(m,[d*r,bank(a),bank(b),forward(b)*r],[0.43,0.425,0.42]);
        }
    }
}
