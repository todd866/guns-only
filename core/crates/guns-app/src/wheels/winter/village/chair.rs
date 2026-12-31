//! Two-place carrier. Coordinates in metres from the cushion, positive
//! z behind the riders. Only the jaws follow the haul rope.
mod pads;
use super::{COL_SEAT_PAD as PAD,COL_SAFETY_RED as RED,COL_STEEL as STEEL,COL_STEEL_DARK as IRON,
    Frame,LIFT_HANGER_LEN as H,Mesh,V3,beam,fbox,quad,v3};
use super::super::lift::Rope;
use guns_core::math::{sin_cos,smoothstep,TAU};

type Colour=[f32;3];
const ZINC:Colour=[0.275,0.299,0.32];

fn raised(travel:f64,remaining:f64)->f64 {
    1.-smoothstep(travel,8.,20.)*smoothstep(remaining,11.,23.)
}

// The two hinges rotate the padded rail as one rigid piece. A low
// fixed ski rail remains below the boots through the whole cycle.
pub(in super::super) fn lap_geometry(open:f64)->[(V3,V3,f64);3] {
    let (s,c)=sin_cos(open*TAU*(100./360.));
    let pivot=v3(1.036,0.76,0.27);
    let end=pivot+v3(0.,-0.496*c+0.83*s,-0.496*s-0.83*c);
    let other=|v:V3|v3(-v.x,v.y,v.z);
    [(other(end),end,0.035),(other(pivot),other(end),0.023),(pivot,end,0.023)]
}

// Sweep a hexagonal section down a planar centreline. Intersect adjacent
// spans at their bisector so even the insides of the elbows stay closed.
fn tube(m:&mut Mesh,path:&[V3],axis:V3,r:f64,tint:Colour) {
    const C:f64=0.8660254037844386;
    const RING:[(f64,f64);6]=[(1.,0.),(0.5,C),(-0.5,C),(-1.,0.),(-0.5,-C),(0.5,-C)];
    let mut prev=(path[1]-path[0]).unit();
    let round=|p:V3,a:V3,b:V3| {
        let t=(a+b).unit();
        let v=t.cross(axis);
        let stretch=r/a.dot(t);
        RING.map(|(x,y)|(p+axis*(r*x)+v*(stretch*y),axis*x+v*y))
    };
    let mut start=round(path[0],prev,prev);
    for i in 1..path.len() {
        let next=if i+1<path.len() {(path[i+1]-path[i]).unit()}else{prev};
        let end=round(path[i],prev,next);
        for j in 0..6 {
            let k=(j+1)%6;
            for tri in [[start[j],start[k],end[k]],[start[j],end[k],end[j]]] {
                if tint==ZINC {m.alloy(tri,tint);}
                else {m.outerwear(tri,tint,true);}
            }
        }
        start=end;
        prev=next;
    }
}

fn across(m:&mut Mesh,f:&Frame,span:[f64;2],y:f64,z:f64,r:f64,col:Colour) {
    tube(m,&span.map(|x|f.p(x,y,z)),f.ry,r,col);
}

fn restraint(m:&mut Mesh,f:&Frame,open:f64) {
    let [(_,bar,rr),left,right]=lap_geometry(open);
    let world=|p:V3|f.p(p.x,p.y,p.z);
    for (a,b,r) in [left,right] {
        let sign=a.x.signum();
        tube(m,&[world(a),world(b)],f.rx,r,ZINC);
        across(m,f,[0.96*sign,1.068*sign],a.y,a.z,0.06,IRON);
        // Outboard keeper and end plug. Match the six flats on the tube.
        for (p,rad) in [(a,0.06),(b,rr)] {
            let mid=world(p)+f.rx*(0.033*sign);
            let rim=|i| {
                let (s,c)=sin_cos(f64::from(i)*TAU/6.);
                mid+(f.ry*c+f.rz*s)*rad
            };
            for k in 0..6 {m.tri(mid,rim(k),rim(k+1),RED);}
        }
    }
    let bands=[(-1.069,-0.83,ZINC),(-0.83,-0.79,RED),(-0.79,-0.17,PAD),
        (-0.17,-0.09,ZINC),(-0.09,0.09,RED),(0.09,0.17,ZINC),
        (0.17,0.79,PAD),(0.79,0.83,RED),(0.83,1.069,ZINC)];
    for (x0,x1,c) in bands {across(m,f,[x0,x1],bar.y,bar.z,rr,c);}
}

fn bench(m:&mut Mesh,f:&Frame) {
    pads::draw(m,f);
    let p=|x,y,z|f.p(x,y,z);
    for (y,z,r) in [(-0.139,-0.205,0.029),(-0.139,0.245,0.029),(0.76,0.27,0.025)] {
        across(m,f,[-0.995,0.995],y,z,r,ZINC);
    }
    tube(m,&[p(0.,-0.139,-0.205),p(0.,-0.139,0.245),p(0.,0.76,0.35)],f.rx,0.027,IRON);
    for side in [-1.,1.] {
        let x=0.99*side;
        let along=|y,z|p(x,y,z);
        tube(m,&[along(0.76,0.27),along(-0.061,0.245),along(-0.139,0.171),
            along(-0.139,-0.132),along(-0.084,-0.196),along(0.166,-0.196),
            along(0.228,-0.142),along(0.228,0.26)],f.rx,0.028,ZINC);
        tube(m,&[along(0.228,-0.142),along(0.228,0.162)],f.rx,0.042,PAD);
        let x=0.48*side;
        tube(m,&[p(x,-0.139,-0.205),p(x,-0.58,-0.28)],f.rx,0.02,IRON);
        tube(m,&[p(x,-0.139,0.245),p(x,0.04,0.366),p(x,0.76,0.366)],f.rx,0.023,ZINC);
        tube(m,&[p(x,0.743,0.366),p(0.,1.065,0.366)],f.rz,0.031,ZINC);
    }
    across(m,f,[-0.93,0.93],-0.58,-0.28,0.028,IRON);
    across(m,f,[-0.99,0.99],0.739,0.366,0.028,ZINC);
    tube(m,&[p(0.,0.718,0.366),p(0.,1.58,0.366),p(0.,1.85,0.34),p(0.,2.07,0.265),
        p(0.,2.396,0.06),p(0.,2.48,0.),p(0.,H,0.)],f.rx,0.046,ZINC);
}

fn grip_frame(f:&Frame,line:&Rope,t:f64,sign:f64)->Frame {
    let half=0.22/line.length;
    let axis=(line.at(t+half)-line.at(t-half)).unit()*sign;
    Frame::basis(f.p(0.,H,0.),f.rx,axis.cross(f.rx),-axis)
}

fn grip(m:&mut Mesh,g:&Frame) {
    fbox(m,g,-0.084,0.084,-0.102,0.034,-0.214,0.214,IRON,true);
    for s in [-1.,1.] {
        let x=0.092*s;
        fbox(m,g,x-0.023,x+0.023,-0.144,0.019,-0.094,0.094,STEEL,true);
        tube(m,&[g.p(0.,-0.062,s*0.138),g.p(0.,-0.021,s*0.316)],g.rx,0.043,ZINC);
    }
    across(m,g,[-0.136,0.136],-0.06,0.,0.048,ZINC);
}

// As the bench recedes, keep the daylight between the pads, and the
// silhouettes of the yoke and open bar. Single sheets past 235 metres.
fn passing(m:&mut Mesh,f:&Frame,d:f64,open:f64) {
    let p=|x,y,z|f.p(x,y,z);
    if d>235. {
        quad(m,p(-1.,0.,-0.25),p(1.,0.,-0.25),p(1.,0.,0.25),p(-1.,0.,0.25),PAD);
        quad(m,p(-1.,0.13,0.28),p(1.,0.13,0.28),p(1.,0.72,0.34),p(-1.,0.72,0.34),RED);
        quad(m,p(-0.06,0.72,0.34),p(0.06,0.72,0.34),p(0.06,H,0.),p(-0.06,H,0.),STEEL);
        return;
    }
    let near=d<=90.;
    fbox(m,f,-0.96,0.96,-0.11,0.,-0.26,0.26,PAD,true);
    for s in [-1.,1.] {
        let (a,b)=(s*0.023,s*0.957);
        if near {
            fbox(m,f,a,b,0.11,0.71,0.24,0.345,PAD,false);
            beam(m,p(s,0.74,0.28),p(s,-0.125,0.245),0.032,STEEL);
            beam(m,p(0.48*s,0.7,0.34),p(0.,1.065,0.36),0.035,STEEL);
            beam(m,p(0.48*s,-0.12,-0.205),p(0.48*s,-0.58,-0.28),0.024,IRON);
        }
        quad(m,p(a,0.13,0.35),p(b,0.13,0.35),p(b,0.7,0.35),p(a,0.7,0.35),RED);
    }
    if near {
        let w=|v:V3|p(v.x,v.y,v.z);
        for (a,b,r) in lap_geometry(open) {beam(m,w(a),w(b),r,IRON);}
        beam(m,p(-0.93,-0.58,-0.28),p(0.93,-0.58,-0.28),0.028,IRON);
    }
    beam(m,p(0.,0.55,0.35),p(0.,1.85,0.34),0.05,STEEL);
    beam(m,p(0.,1.85,0.34),p(0.,H,0.),0.05,STEEL);
}

pub(super) fn draw(m:&mut Mesh,f:&Frame,d:f64,line:&Rope,t:f64,sign:f64,occupied:bool) {
    let open=if occupied {raised(t*line.length,(1.-t)*line.length)}else{1.};
    let reach=if occupied {32.}else{11.};
    if d>reach {return passing(m,f,d,open)}
    bench(m,f);
    restraint(m,f,open);
    grip(m,&grip_frame(f,line,t,sign));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rigid_bar_opens_only_at_the_two_platforms() {
        let line=super::super::super::lift::rope(2);
        let mut last=1.;
        for tick in 0..=(120.*line.seconds).ceil() as usize {
            let d=tick as f64/24.;
            let left=line.length-d;
            let open=raised(d,left);
            if d<=8. || left<=11. {assert_eq!(open,1.);}
            if d>=20. && left>=23. {assert_eq!(open,0.);}
            if left>23. {assert!(open<=last);}else{assert!(open>=last);}
            last=open;
            let [(a,b,_),(l,u,_),(r,v,_)]=lap_geometry(open);
            assert_eq!((a,b),(u,v));
            for arm in [a-l,b-r] {
                assert!((arm.dot(arm)-(0.496*0.496+0.83*0.83)).abs()<1e-6);
            }
        }
    }

    #[test]
    fn swinging_carrier_keeps_jaws_on_both_cables() {
        let line=super::super::super::lift::rope(2);
        for sign in [-1.,1.] {
            for tick in 0..=1600 {
                let t=tick as f64/(120.*line.seconds);
                let (p,up,front)=line.carrier(t,sign);
                let f=Frame::basis(p,line.side*sign,up,-front);
                let grip=grip_frame(&f,line,t,sign);
                let wire=line.at(t)+line.side*(2.5*sign)+V3::UP*H;
                assert!((wire-grip.o).length()<1e-8);
                assert!(grip.ry.y>0. && grip.rz.dot(front)<0.);
                let tangent=line.at(t+0.22/line.length)-line.at(t-0.22/line.length);
                assert!(tangent.dot(grip.ry).abs()<1e-8);
            }
        }
    }
}
