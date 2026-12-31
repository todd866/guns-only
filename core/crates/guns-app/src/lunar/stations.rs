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
