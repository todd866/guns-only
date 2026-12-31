//! Public skiers and boarders. Let small features drop out separately as
//! the rider recedes. Each camera still gets the same solved skeleton,
//! running edges, pole plants and pack anchors in its colour and shadow pass.
use super::*;
use super::super::clients;
mod equipment;

// Compare a standing 1.8 m rider with the height of the pane. Holding that
// reference fixed keeps a knee flex or a pole plant from changing detail.
// Behind the eye the half-height is negative. Keep those shadows intact.
const HARDWARE:f64=0.9/0.065;
const CLOTHING:f64=0.9/0.050;
const LIMBS:f64=0.9/0.038;

pub(in super::super) fn passer(m:&mut Mesh,r:&Rider,id:usize,grade:[f64;2],time:f64,motion:Motion,half_height:f64) {
    let second=id%4>=2;
    let coat=clients::HUMAN+(id*3+4)%clients::PEOPLE;
    let clock=time+id as f64;
    if half_height<=HARDWARE {
        athlete(m,r,second,grade,clock,motion,Some(coat));
        return
    }
    let p=compute_pose(r,second,grade,clock,motion);
    let mut pal=palette(second);
    pal.client(coat);
    let fit=motion.kit.fit(&p);
    if half_height<=CLOTHING {
        draw_torso_and_hood(m,&p,&pal,Some(&fit));
        draw_backpack_and_harness(m,&p,&pal,false,&fit);
    }else{
        jacket(m,&p,&pal,&fit);
    }
    helmet(m,&p,&pal);
    if half_height<=LIMBS {
        draw_pelvis_and_legs(m,&p,&pal);
        draw_arms_and_gloves(m,&p,&pal,Some((r,motion)));
    }else{
        limbs(m,&p,&pal);
    }
    equipment::draw(m,&p,&pal,r.sport==Sport::Board);
}

fn helmet(m:&mut Mesh,p:&Pose,pal:&Palette) {
    let b=p.head_b;
    // Split the rear point at the same angles as panel 10 of the close
    // helmet. Otherwise the bright stripe jumps sideways and grows wider.
    let row=|centre,w,d| {
        let [a,c,e,f,g,h,_,j]=make_ring::<8>(centre,b.r,b.f,w,d,0.);
        let (x,z)=(PI/14.).sin_cos();
        let rear=centre.sub(b.f.mul(z*d));
        [a,c,e,f,g,h,rear.sub(b.r.mul(x*w)),rear.add(b.r.mul(x*w)),j]
    };
    let ring=|y,z,w,d|row(b.map(p.head_pos,0.,y,z),w,d);
    let neck=row(p.neck_pos.sub(p.torso_b.u.mul(0.062)),0.082,0.080);
    let brim=ring(-0.043,-0.003,0.114,0.139);
    let lens=ring(0.035,-0.002,0.128,0.155);
    let shell=ring(0.094,-0.006,0.114,0.135);
    let crown=ring(0.147,-0.009,0.055,0.068);
    surface::sew(m,&[&neck,&brim],false,|_,_|pal.gaiter);
    surface::sew(m,&[&brim,&lens,&shell,&crown],true,|row,i|match (row,i) {
        (0,1|2)=>pal.goggle_lens,
        (0,6)=>pal.goggle_strap,
        (0,_)=>pal.goggle_frame,
        (_,6)=>pal.helmet_stripe,
        _=>pal.helmet_main,
    });
    cap_ring(m,&crown,pal.helmet_main);
}

fn jacket(m:&mut Mesh,p:&Pose,pal:&Palette,fit:&load::Fit) {
    let b=p.torso_b;
    let row=|y,z,w,d|make_ring::<8>(b.map(p.pelvis_pos,0.,y,z),b.r,b.f,w,d,0.06);
    let hip=p.pelvis_b;
    let hem=make_ring::<8>(hip.map(p.pelvis_pos,0.,-0.072,-0.003),hip.r,hip.f,0.223,0.180,-0.025);
    let waist=row(0.138,-0.003,0.192,0.148);
    let chest=row(0.415,0.012,0.235,0.155);
    let yoke=row(0.518,-0.013,0.162,0.143);
    surface::sew(m,&[&hem,&waist,&chest,&yoke],false,|band,i|match (band,i) {
        (2,_)=>pal.jacket_yoke,
        (_,0|3|4|7)=>pal.jacket_side,
        _=>pal.jacket_main,
    });
    cap_ring(m,&hem,pal.pants_main);
    cap_ring(m,&yoke,pal.jacket_yoke);
    let a=fit.axes;
    let bag=|y,z,w,d|make_ring::<6>(a.map(fit.base,0.,y,z),a.r,a.f,w,d,-0.18);
    let base=bag(0.,-0.020,0.118,0.055);
    let bulge=bag(0.124,-0.044,0.163,0.095);
    let lid=bag(0.342,-0.025,0.139,0.073);
    let top=bag(0.399,-0.012,0.074,0.034);
    surface::sew(m,&[&base,&bulge,&lid,&top],false,|band,i| {
        match (band,i) {
            (1,4)=>pal.pack_trim,
            (2,3..=5)=>tint(pal.pack_trim,0.80),
            (0,_)=>tint(pal.pack_main,0.62),
            _=>pal.pack_main,
        }
    });
    cap_ring(m,&base,pal.pack_main);
    cap_ring(m,&top,pal.pack_main);
}

// Carry the cross section around the joint. A single bisecting ring
// bridges both bones, even when a wrist crosses the front of the chest.
fn bend([a,b,c]:[P;3],hint:P,[start,joint,end]:[f64;3])->[[P;6];3] {
    let upper=b.sub(a).norm();
    let lower=c.sub(b).norm();
    let sum=upper.add(lower);
    let mid=if sum.len()>1e-6 {sum.norm()}else{upper};
    let (u,v)=ortho_frame(upper,hint);
    let (x,y)=tailor::transport(upper,mid,u);
    let (s,t)=tailor::transport(mid,lower,x);
    [make_ring(a,u,v,start,start*1.04,0.),
     make_ring(b,x,y,joint,joint*1.08,0.),
     make_ring(c,s,t,end,end*1.04,0.)]
}

fn limbs(m:&mut Mesh,p:&Pose,pal:&Palette) {
    let h=p.pelvis_b;
    let seat=|y,w,d|make_ring::<6>(h.map(p.pelvis_pos,0.,y,-0.008),h.r,h.f,w,d,0.);
    let (belt,base)=(seat(0.018,0.184,0.139),seat(-0.139,0.151,0.115));
    surface::sew(m,&[&belt,&base],false,|_,_|pal.pants_main);
    cap_ring(m,&base,pal.pants_patch);
    for i in 0..2 {
        let leg=[p.hip[i],p.knee[i],p.ankle[i]];
        let [hip,knee,boot]=bend(leg,p.foot_b[i].r,[0.101,0.086,0.094]);
        surface::sew(m,&[&hip,&knee,&boot],false,|band,j| {
            if band==1 && j==3 {pal.pants_patch}else{pal.pants_main}
        });
        cap_ring(m,&boot,pal.pants_patch);
        let (elbow,wrist)=(p.elbow[i],p.hand[i]);
        let start=p.shoulder[i];
        let arm=[start,elbow,elbow.lerp(wrist,0.68)];
        let [shoulder,fold,cuff]=bend(arm,p.torso_b.f,[0.082,0.061,0.062]);
        let (x,y)=ortho_frame(wrist.sub(elbow),cuff[0].sub(arm[2]));
        let palm=make_ring::<6>(wrist,x,y,0.052,0.054,0.);
        let fingers=wrist.add(p.hand_b[i].f.mul(0.088));
        cap_ring(m,&shoulder,pal.jacket_yoke);
        surface::sew(m,&[&shoulder,&fold,&cuff,&palm],false,|band,_| {
            [pal.jacket_yoke,pal.jacket_main,pal.glove][band]
        });
        for k in 0..6 {tri(m,palm[k],palm[(k+1)%6],fingers,pal.glove);}
    }
}

#[test]
fn the_outline_stays_within_two_pixels_at_each_change_in_a_1080_line_view() {
    // Project the support of the actual triangle stream along directions
    // around and above the rider, including diagonals across the poles.
    let outline=|m:&Mesh| {
        let mut edges=Vec::new();
        for pitch in [-PI*0.5,-0.8,0.,0.8,PI*0.5] {
            for i in 0..16 {
                let d=V3::from_heading(PI*f64::from(i)/8.,pitch);
                let mut edge=f64::NEG_INFINITY;
                for &[[x,y,z],_,_] in m.streams()[0] {
                    let v=v3(x.into(),y.into(),z.into());
                    assert!(v.length()<3.);
                    edge=edge.max(d.dot(v));
                }
                edges.push(edge);
            }
        }
        edges
    };
    for (id,sport) in [Sport::Ski,Sport::Board,Sport::Board,Sport::Ski].into_iter().enumerate() {
        for edge in [-0.9,0.,0.9] {
            let mut r=Rider::new(sport,0.,0.,0.);
            r.edge=edge;
            r.yaw=0.68*edge;
            r.vz=12.;
            let grade=[-0.12,-0.34];
            let mut m=Mesh::default();
            let motion=Motion{tuck:0.7,..Default::default()};
            passer(&mut m,&r,id,grade,0.,motion,2.);
            let mut previous=outline(&m);
            let mut count=m.streams()[0].len();
            for limit in [HARDWARE,CLOTHING,LIMBS] {
                let mut next=Mesh::default();
                passer(&mut next,&r,id,grade,0.,motion,limit+1e-6);
                let n=next.streams()[0].len();
                assert!(n<count);
                count=n;
                let current=outline(&next);
                let change=current.iter().zip(previous).map(|(x,y)|(x-y).abs()).fold(0.,f64::max);
                let pixels=change*540./limit;
                assert!(pixels<2.,"guest {id}, edge {edge}, half height {limit}, outline changed {pixels} px");
                previous=current;
            }
            assert!(count<=540*3);
        }
    }
}

#[test]
fn the_coloured_strap_and_crown_stay_centred_on_the_back_of_the_head() {
    let r=Rider::new(Sport::Ski,0.,0.,0.);
    let p=compute_pose(&r,false,[0.23,-0.37],1.,Motion::default());
    let pal=palette(false);
    let mut m=Mesh::default();
    helmet(&mut m,&p,&pal);
    for [red,green,blue] in [pal.goggle_strap,pal.helmet_stripe] {
        let mut sides=[false;2];
        for &[[x,y,z],_,dye] in m.streams()[0] {
            if dye!=[red,green+6.,blue] {continue}
            let offset=P(x.into(),y.into(),z.into()).sub(p.head_pos);
            let side=offset.dot(p.head_b.r);
            assert!(side.abs()<0.031 && offset.dot(p.head_b.f)< -0.06);
            sides[usize::from(side>0.)]=true;
        }
        assert_eq!(sides,[true,true]);
    }
}
