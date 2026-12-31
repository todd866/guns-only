//! Outerwear for the two close guests, on the same joints as the crowd.
use super::*;
use super::super::super::beam;

const ZIP:Rgb=[0.82,0.86,0.88];
const PACK:Rgb=[0.025,0.038,0.052];
const RUBBER:Rgb=[0.012,0.017,0.025];
const BUCKLE:Rgb=[0.45,0.50,0.54];

fn face(m:&mut Mesh,f:&Fan,head:Frame) {
    let s=f.scale;
    coat::<12>(m,head,s,&[(-0.148,0.038,0.048,f.skin),(-0.095,0.094,0.123,f.skin),
        (-0.036,0.116,0.13,f.skin),(0.049,0.128,0.127,f.skin),(0.108,0.077,0.085,f.skin)]);
    coat::<14>(m,head,s,&[(0.013,0.137,0.162,INK),(0.046,0.151,0.166,INK),(0.076,0.147,0.156,f.hat),
        (0.141,0.115,0.121,f.hat),(0.168,0.074,0.084,f.hat),(0.185,0.004,0.004,f.hat)]);
    let at=|x,y,z|head.p(x*s,y*s,z*s);
    for d in [-1.,1.] {
        let mut ear=head;
        ear.o=at(d*0.113,-0.024,0.);
        coat::<8>(m,ear,s,&[(-0.066,0.008,0.012,INK),(-0.043,0.032,0.040,INK),
            (0.044,0.030,0.059,INK),(0.07,0.013,0.017,INK)]);
        beam(m,at(d*0.135,0.013,0.067),at(d*0.139,0.029,-0.056),0.017*s,f.coat);
        beam(m,at(d*0.037,0.165,0.081),at(d*0.042,0.178,0.043),0.008*s,PACK);
        m.tri(at(0.,-0.027,0.151),at(d*0.026,-0.072,0.126),at(0.,-0.083,0.151),f.skin);
    }
    let glass=if f.right==0 {[0.09,0.39,0.53]}else{[0.88,0.26,0.032]};
    let panel=|i:i32| {
        let a=f64::from(i)*0.205;
        let n=head.rx*sin(a)+head.rz*cos(a);
        let x=0.149*sin(a);
        let z=0.025+0.137*cos(a);
        let y= -0.062+if i==0 {0.024}else{0.009*a.abs()};
        [(at(x,y,z),n-head.ry*0.08),(at(x,0.027,z),n+head.ry*0.08)]
    };
    for i in -6..6 {
        let [a,b]=panel(i);
        let [c,d]=panel(i+1);
        m.lens([a,c,b],glass);
        m.lens([c,d,b],glass);
        beam(m,a.0,c.0,0.009*s,RUBBER);
        beam(m,b.0,d.0,0.010*s,RUBBER);
    }
}

fn limb(m:&mut Mesh,a:V3,b:V3,r:f64,end:f64,dye:Rgb) {
    let axis=(b-a).unit_or(V3::UP);
    let across=axis.cross(if axis.z.abs()<0.91 {V3::FORWARD}else{V3::UP}).unit_or(V3::RIGHT);
    let g=Frame::basis(a,across,axis,across.cross(axis));
    let len=(b-a).length();
    coat::<9>(m,g,1.,&[(-0.55*r,0.63*r,0.61*r,dye),(0.,r,0.94*r,dye),
        (len*0.57,r*0.56+end*0.48,r*0.50+end*0.51,dye),
        (len,end,end*0.95,dye),(len+end*0.45,0.61*end,0.63*end,dye)]);
}

pub(super) fn draw(m:&mut Mesh,f:&Fan,p:Pose,shoe_yaw:[f64;2]) {
    let s=f.scale;
    let body=p.body;
    let dye=f.coat;
    let yoke=dye.map(|v|v*0.56);
    let trim=if f.right==0 {INK}else{f.trim};
    let pants=if f.right==0 {[0.062,0.083,0.137]}else{[0.028,0.048,0.075]};
    coat::<14>(m,body,s,&[(-0.114,0.178,0.136,INK),(-0.065,0.212,0.16,trim),
        (0.052,0.214,0.164,dye),(0.173,0.202,0.148,dye),(0.365,0.237,0.17,dye),
        (0.425,0.246,0.162,yoke),(0.495,0.212,0.134,yoke),(0.554,0.069,0.073,yoke)]);
    let pt=|x,y,z|body.p(x*s,y*s,z*s);
    let mut pack=body;
    pack.o=pt(0.,0.225,-0.166);
    coat::<10>(m,pack,s,&[(-0.21,0.04,0.017,PACK),(-0.17,0.168,0.096,PACK),
        (-0.088,0.184,0.107,INK),(0.129,0.17,0.107,INK),(0.204,0.139,0.080,trim),(0.24,0.011,0.01,PACK)]);
    let mut last=pt(0.,-0.065,0.165);
    for (y,z) in [(0.052,0.171),(0.173,0.155),(0.365,0.177),(0.492,0.14)] {
        let a=pt(0.,y,z);
        beam(m,last,a,0.009*s,trim);
        last=a;
    }
    beam(m,pt(0.,0.41,0.165),pt(0.005,0.365,0.183),0.012*s,ZIP);
    coat::<12>(m,body,s,&[(0.454,0.138,0.138,yoke),(0.538,0.169,0.165,yoke),
        (0.575,0.145,0.148,trim),(0.59,0.108,0.12,INK)]);
    face(m,f,p.head);
    for (j,d) in [-1.,1.].into_iter().enumerate() {
        let mut strap=pt(d*0.124,0.33,-0.216);
        for (x,y,z) in [(0.143,0.51,-0.076),(0.137,0.536,0.026),(0.128,0.418,0.151),
            (0.126,0.285,0.149),(0.178,0.138,0.098),(0.171,0.084,-0.113)] {
            let to=pt(d*x,y,z);
            beam(m,strap,to,0.020*s,PACK);
            strap=to;
        }
        beam(m,pt(d*0.132,0.119,0.121),pt(d*0.068,0.044,0.167),0.009*s,trim);
        let [shoulder,elbow,palm]=p.arms[j];
        limb(m,shoulder,elbow,0.113*s,0.086*s,dye);
        limb(m,elbow,elbow.lerp(palm,0.81),0.094*s,0.075*s,dye);
        limb(m,elbow.lerp(palm,0.74),palm,0.078*s,0.059*s,PACK);
        glove(m,palm,(palm-elbow).unit_or(body.ry),s,INK);
        let (boot,knee,hip)=(p.boots[j],p.knees[j],p.hips[j]);
        limb(m,hip,knee,0.121*s,0.093*s,pants);
        limb(m,knee,boot.lerp(knee,0.21),0.096*s,0.109*s,pants);
        let shoe=Frame::yaw(boot,shoe_yaw[j]);
        fbox(m,&shoe,-0.079*s,0.079*s,-0.109*s-0.011,-0.067*s,-0.112*s,0.201*s,RUBBER,true);
        let mut toe=shoe;
        toe.o=shoe.p(0.,0.,0.042*s);
        coat::<10>(m,toe,s,&[(-0.074,0.086,0.162,INK),(-0.023,0.089,0.15,INK),
            (0.058,0.081,0.098,RUBBER),(0.119,0.079,0.093,RUBBER)]);
        for (y,z) in [(-0.01,0.188),(0.046,0.151)] {
            beam(m,shoe.p(-0.063*s,y*s,z*s),shoe.p(0.063*s,y*s,z*s),0.010*s,BUCKLE);
        }
    }
}
