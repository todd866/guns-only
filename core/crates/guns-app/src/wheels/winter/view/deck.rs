//! The marked deck stays level. Its supports follow the fall line.
//! Keep the approach circle clear of equipment and bright steel.
use super::*;

const GIRDER:[f32;3]=[0.095,0.141,0.17];
const ZINC:[f32;3]=[0.29,0.36,0.41];
const PAINT:[f32;3]=[0.92,0.27,0.035];

fn strut(m:&mut Mesh,a:V3,b:V3,r:f64,colour:[f32;3]) {
    let along=(b-a).unit_or(V3::UP);
    let side=along.cross(V3::UP).unit_or(V3::RIGHT)*r;
    let top=along.cross(side);
    for edge in [side,-side,top,-top] {
        let face=along.cross(edge);
        ribbon(m,a+edge,b+edge,face,colour);
    }
}

fn pier(c:V3,i:i32)->(V3,V3) {
    let p=c+V3::from_heading(f64::from(i)*guns_core::math::TAU/12.,0.)*6.56;
    (p-V3::UP*0.24,v3(p.x,height(p.x,p.z)-0.36,p.z))
}

fn trestle(m:&mut Mesh,c:V3,near:bool) {
    let mut post=pier(c,0);
    for i in 1..=12 {
        let (a,foot)=post;
        post=pier(c,i);
        let (b,end)=post;
        strut(m,a,foot,0.154,GIRDER);
        strut(m,a,b,0.16,GIRDER);
        if !near {continue}
        // The downhill bays are tallest. An uphill brace may disappear
        // into the snow, but no sill or pier hangs above the slope.
        let drop=a.y-foot.y;
        if drop>0.86 {
            strut(m,a-V3::UP*0.20,a-V3::UP*0.42,0.171,PAINT);
            strut(m,foot,foot+V3::UP*0.56,0.282,ZINC);
        }
        if drop.max(b.y-end.y)>1.28 {
            let u=a-V3::UP*0.17;
            let v=b-V3::UP*0.17;
            strut(m,u,end,0.074,ZINC);
            strut(m,v,foot,0.074,ZINC);
        }
    }
}

// Walk out of the rotor circle towards the high edge of the snow.
// Build the two sides of each tread separately on the cross-slope.
fn exit_edge(c:V3,side:f64,step:i32)->[V3;2] {
    let out=v3(side*0.5,0.,-0.866025403784);
    let cross=out.cross(V3::UP);
    let t=f64::from(step);
    [-0.78,0.78].map(|across|{
        let mut p=c+out*(7.28+t*0.30)+cross*across;
        let ground=height(p.x,p.z);
        let join=guns_core::math::smoothstep(t,0.,9.);
        let clear=0.085*(1.-guns_core::math::smoothstep(t,12.,16.));
        p.y=(c.y+0.026).max(ground+clear)*(1.-join)+(ground+clear)*join;
        p
    })
}

pub(super) fn draw_summit_exit(m:&mut Mesh,c:V3,eye:V3) {
    if !m.in_view_or_shadow(c,16.) || (eye-c).length_sq()>230.*230. {return}
    let near=(eye-c).length_sq()<55.*55.;
    for side in [-1.,1.] {
        let mut a=exit_edge(c,side,0);
        let foot=|p:V3|c+(v3(p.x,c.y,p.z)-c)*0.976;
        m.tri(foot(a[0]),foot(a[1]),a[0],ZINC);
        m.tri(foot(a[1]),a[1],a[0],ZINC);
        for i in 1..=16 {
            let b=exit_edge(c,side,i);
            let colour=match i {
                1|15=>[0.94,0.43,0.05],
                _ if i%3==0=>[0.34,0.235,0.148],
                _=>[0.39,0.284,0.187],
            };
            // Each plank has a narrow dark rebate. Turn the sides of the
            // bearer down below the snow on the low side of the mountain.
            let end=[b[0].lerp(a[0],0.04),b[1].lerp(a[1],0.04)];
            let start=a;
            for (edge,dye) in [(end,colour),(b,GIRDER)] {
                m.tri(a[0],a[1],edge[0],dye);
                m.tri(a[1],edge[1],edge[0],dye);
                a=edge;
            }
            for j in 0..2 {
                let (l,r)=(start[j],b[j]);
                let down=|p:V3|v3(p.x,height(p.x,p.z)-0.09,p.z);
                m.tri(l,down(l),r,GIRDER);
                m.tri(r,down(l),down(r),GIRDER);
                if near {
                    let p=l.lerp(r,0.48).lerp(start[1-j].lerp(b[1-j],0.48),0.08)+V3::UP*0.007;
                    let width=(b[1]-b[0])*0.018;
                    ribbon(m,p-width,p+width,(r-l)*0.09,ZINC);
                }
            }
        }
    }
}

pub(super) fn draw(m:&mut Mesh,c:V3,eye:V3) {
    if !m.in_view_or_shadow(c,16.) {return}
    let amber=[1.,0.49,0.045];
    let white=[0.93,0.97,1.];
    let slate=[0.095,0.145,0.17];
    let distance=(eye-c).length();
    let far=guns_core::math::smoothstep(distance,31.,55.);
    if distance<440. {trestle(m,c,distance<145.);}
    let lip=V3::UP*0.29;
    for i in 0..64 {
        let spoke=|n:i32|V3::from_heading(f64::from(n)*std::f64::consts::TAU/64.,0.);
        let (a,b)=(spoke(i),spoke(i+1));
        let (l,r)=(c+a*7.5,c+b*7.5);
        m.tri(c,l,r,slate);
        let strip=if i%8==0 {PAINT}else{GIRDER};
        m.tri(l,l-lip,r,strip);
        m.tri(r,l-lip,r-lip,strip);
        if distance<145. {
            m.tri(c-lip,r-lip,l-lip,GIRDER);
            // Rolled edge along the fascia and recessed reflectors.
            let p=l+a*0.026;
            let q=r+b*0.026;
            ribbon(m,p-lip,q-lip,V3::UP*0.032,ZINC);
            if i%4==2 {
                let mid=(p+q)*0.5-V3::UP*0.142;
                let along=(q-p)*0.19;
                ribbon(m,mid-along,mid+along,V3::UP*0.062,white);
            }
        }
        for (radius,color) in [(motor::PAD,white),(7.25,if i%8<4 {amber}else{slate})] {
            let o=c+V3::UP*(0.009+0.012*far);
            let (p,q)=(o+a*radius,o+b*radius);
            let (u,v)=(p+a*0.24,q+b*0.24);
            m.tri(p,u,q,color);
            m.tri(q,u,v,color);
        }
    }
    let mark=|x,z|c+v3(x,0.01+0.04*far,z);
    for x in [-1.25,1.25] {
        ribbon(m,mark(x,-2.1),mark(x,2.1),v3(0.36,0.,0.),white);
    }
    ribbon(m,mark(-1.25,0.),mark(1.25,0.),v3(0.,0.,-0.36),white);
    // Recessed joins in the steel deck. Keep the paint unbroken above
    // the plates and lose the narrow lines before they beat at distance.
    let visibility=1.-far;
    if visibility<=0. {return}
    let seam=slate.map(|v|v*(1.-0.46*visibility as f32));
    let bolt=slate.map(|v|v*(1.+0.92*visibility as f32));
    for i in -4..=4 {
        let x=f64::from(i)*1.6;
        let end=(7.46*7.46-x*x).sqrt();
        let at=|x,z|c+v3(x,0.003,z);
        ribbon(m,at(x,-end),at(x,end),v3(0.014,0.,0.),seam);
        for side in [-1.,1.] {
            let p=at(x,side*(end-0.48))+V3::UP*0.008;
            ribbon(m,p-V3::RIGHT*0.14,p+V3::RIGHT*0.14,v3(0.,0.,0.056),seam);
            for dx in [-0.087,0.087] {
                let q=p+v3(dx,0.008,0.);
                ribbon(m,q-V3::RIGHT*0.026,q+V3::RIGHT*0.026,v3(0.,0.,0.026),bolt);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summit_exits_bridge_the_rim_and_meet_each_run() {
        for run in 0..RUNS.len() {
            let mut seat=Seat::new(PILOT,0.);
            seat.run=run;
            seat.ready();
            let c=seat.motor.landing.deck;
            for side in [-1.,1.] {
                for i in 0..=16 {
                    for p in exit_edge(c,side,i) {
                        let snow=height(p.x,p.z);
                        let r=(p.x-c.x).hypot(p.z-c.z);
                        assert!(r>7.25 && p.y>=snow-1e-6);
                        if i==0 {assert!(r<7.49 && (p.y-c.y-0.026).abs()<1e-5);}
                        if i==16 {assert!((p.y-snow).abs()<1e-6);}
                    }
                }
            }
        }
    }
}
