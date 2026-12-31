//! Articulated sleeves and trousers. Sections pinned to the solved bones
//! ease along a circular fillet and flatten the inner fold.
use super::*;

mod mitten;
mod pattern;
mod shell_fit;
use shell_fit::{elbow_folds,sleeve_head};
#[cfg(test)]
mod study;

const KNEE_SPAN: f64 = 0.120;
const ELBOW_SPAN: f64 = 0.092;
const SHOULDER_SPAN: f64 = 0.107;
const INNER_LIMIT: f64 = 0.66;

#[derive(Clone, Copy)]
struct Section {
    s: f64,
    wx: f64,
    wy: f64,
    skew: f64,
    cap: f64,
}

const KNEE_SECTIONS: [Section; 4] = [
    Section { s: -1.0, wx: 0.086, wy: 0.090, skew: 0.06, cap: 0.002 },
    Section { s: -1.0 / 3.0, wx: 0.081, wy: 0.085, skew: 0.09, cap: 0.009 },
    Section { s: 1.0 / 3.0, wx: 0.080, wy: 0.084, skew: 0.08, cap: 0.008 },
    Section { s: 1.0, wx: 0.084, wy: 0.089, skew: -0.01, cap: 0.000 },
];

const ELBOW_SECTIONS: [Section; 3] = [
    Section { s: -1.0, wx: 0.059, wy: 0.061, skew: 0.0, cap: 0.0 },
    Section { s: 0.0, wx: 0.056, wy: 0.058, skew: 0.0, cap: 0.0 },
    Section { s: 1.0, wx: 0.054, wy: 0.056, skew: 0.0, cap: 0.0 },
];

#[derive(Clone, Copy)]
pub(super) struct Cuff {
    ring: [P; 8],
    tangent: P,
    rx: P,
    ry: P,
}

struct Bend {
    t_mid: P,
    inner: P,
    alpha: f64,
    flex: f64,
    tan_a: f64,
    cos_a: f64,
    rx0: P,
    ry0: P,
    rx1: P,
    ry1: P,
    roll: f64,
}

#[inline]
fn rot_in_plane(v: P, angle: f64, t_mid: P, inner: P) -> P {
    let a = v.dot(t_mid);
    let b = v.dot(inner);
    let (s, c) = angle.sin_cos();
    let keep = v.sub(t_mid.mul(a)).sub(inner.mul(b));
    keep.add(t_mid.mul(a * c - b * s)).add(inner.mul(a * s + b * c))
}

// Reflect across the bisector to turn a ring without twisting. When the
// palm folds all the way back there is no unique bisector. Keep its roll.
pub(super) fn transport(from: P, to: P, rx: P) -> (P, P) {
    let align=1.+from.dot(to);
    if align<=1e-5 {return ortho_frame(to,rx)}
    let x=rx.sub(from.add(to).mul(rx.dot(to)/align)).norm();
    (x,to.cross(x).norm())
}

impl Bend {
    // The thigh can line up with the boot's lateral axis when a boarder
    // falls. Use the hinge of the solved knee instead. The patch then
    // faces out even with the shins almost horizontal.
    fn knee(t0:P,t1:P,across:P)->Self {
        let axis=t0.cross(t1);
        Self::new(t0,t1,if axis.len()>1e-6 {axis}else{across})
    }

    fn new(t0: P, t1: P, hint: P) -> Self {
        let (rx0, ry0) = ortho_frame(t0, hint);
        let t_sum = t0.add(t1);
        let t_mid = if t_sum.len() > 1e-6 { t_sum.norm() } else { ry0 };
        let (rxk, _) = ortho_frame(t_mid, rx0);
        let (rx1, ry1) = ortho_frame(t1, rxk);

        let dot = t0.dot(t1).clamp(-1.0, 1.0);
        let flex = ((1.0 - dot) * 0.5).max(0.0).sqrt();
        let cos_a = ((1.0 + dot) * 0.5).max(0.0).sqrt();
        let alpha = flex.atan2(cos_a);
        let tan_a = flex / cos_a.max(0.02);
        let raw_in = t1.sub(t0);
        let inner = if flex > 1e-6 && raw_in.len() > 1e-6 { raw_in.norm() } else { P(0.0, 0.0, 0.0) };

        let rx_end = if flex > 1e-6 { rot_in_plane(rx0, 2.0 * alpha, t_mid, inner) } else { rx0 };
        let ry_end = t1.cross(rx_end).norm();
        let roll = rx1.dot(ry_end).atan2(rx1.dot(rx_end));
        Self { t_mid, inner, alpha, flex, tan_a, cos_a, rx0, ry0, rx1, ry1, roll }
    }

    fn frame(&self, s: f64) -> (P, P, P, P) {
        let phi = s * self.alpha;
        let (sp, cp) = phi.sin_cos();
        let t_s = if self.flex > 1e-6 {
            self.t_mid.mul(cp).add(self.inner.mul(sp)).norm()
        } else {
            self.t_mid
        };
        let n_in = if self.flex > 1e-6 {
            self.inner.mul(cp).sub(self.t_mid.mul(sp))
        } else {
            P(0.0, 0.0, 0.0)
        };
        let rx_p = if self.flex > 1e-6 {
            rot_in_plane(self.rx0, (s + 1.0) * self.alpha, self.t_mid, self.inner)
        } else {
            self.rx0
        };
        let ry_p = t_s.cross(rx_p).norm();
        let (sr, cr) = (0.5 * (s + 1.0) * self.roll).sin_cos();
        let rx = rx_p.mul(cr).add(ry_p.mul(sr)).norm();
        let ry = t_s.cross(rx).norm();
        (t_s, n_in, rx, ry)
    }

    // Section centre along the circular fillet tangent to both bones at +/-span.
    fn center(&self, joint: P, span: f64, s: f64) -> P {
        if self.flex<1e-6 {return joint.add(self.t_mid.mul(s*span))}
        let (sn,cs)=(s*self.alpha).sin_cos();
        let radius=span*self.cos_a/self.flex;
        let along=radius*sn;
        let inward=span/self.flex-radius*cs;
        joint.add(self.t_mid.mul(along)).add(self.inner.mul(inward))
    }

    fn ring<const N: usize>(&self, joint: P, span: f64, cap_keep: f64, sec: Section) -> [P; N] {
        let (_, n_in, rx, ry) = self.frame(sec.s);
        let c = self.center(joint, span, sec.s);
        // Smoothly bound inner-wall radius strictly below the fillet radius R_c = span / tan(alpha)
        // so consecutive rings keep positive axial separation even in a deep crouch.
        let v_max = sec.wx.max(sec.wy) * (1.0 + sec.skew.abs()) + sec.cap.abs();
        let k = (v_max / span) * self.tan_a;
        let scale = INNER_LIMIT / (INNER_LIMIT * INNER_LIMIT + k * k).sqrt();
        let bulge = 0.14 * (1.0 - scale) * (1.0 - 0.35 * sec.s * sec.s);
        let cap_arc = cap_keep * span * (self.flex/(1.+self.cos_a)) * (1.0 - sec.s * sec.s);
        let r_nom = 0.5 * (sec.wx + sec.wy);

        let mut out = [P(0.0, 0.0, 0.0); N];
        for (i, slot) in out.iter_mut().enumerate() {
            let th = 2.0 * PI * (i as f64) / (N as f64);
            let (st, ct) = th.sin_cos();
            let sy = if st >= 0.0 { sec.wy * (1.0 + sec.skew) * st } else { sec.wy * (1.0 - sec.skew) * st };
            let local = rx.mul(sec.wx * ct).add(ry.mul(sy + sec.cap));
            let v_in = local.dot(n_in);
            let lat = local.sub(n_in.mul(v_in));
            let v_new = if v_in >= 0.0 {
                v_in * scale
            } else {
                let out_w = (-v_in / r_nom).clamp(0.0, 1.0);
                v_in - cap_arc * out_w
            };
            *slot = c.add(lat.mul(1.0 + bulge)).add(n_in.mul(v_new));
        }
        out
    }

    // Darken the gathered inside of a bend and brighten the taut outer cap slightly.
    fn shade(&self, base: [f32; 3], s_mid: f64, band_w: f64, face: usize, n: usize) -> [f32; 3] {
        let bend_w = smooth01(self.flex, 0.06, 0.85) * band_w;
        if bend_w <= 0.0 {
            return base;
        }
        // The bend takes the normal and the cloth around the same
        // arc. Their relative angle changes only by the seam twist.
        let inward=self.inner.mul(self.cos_a).add(self.t_mid.mul(self.flex));
        let th=2.*PI*(face as f64+0.5)/n as f64+0.5*(s_mid+1.)*self.roll;
        let (st,ct)=th.sin_cos();
        let facing=self.rx0.mul(ct).add(self.ry0.mul(st)).dot(inward);
        let comp = facing.max(0.0);
        let stretch = (-facing).max(0.0);
        let k = (1.0 - 0.34 * bend_w * comp + 0.06 * bend_w * stretch).clamp(0.58, 1.08);
        tint(base, k as f32)
    }
}

// The outer corners rise independently as an arm comes up. Keep the
// placket, back and the fabric under the two shoulder straps on the spine.
pub(super) fn yoke(p:&Pose)->[[P;10];2] {
    let b=p.torso_b;
    let pull=[0,1].map(|i|{
        let arm=p.elbow[i].sub(p.shoulder[i]).norm();
        let rest=b.map(p.shoulder_c,if i==0 {-0.205}else{0.205},-0.02,0.);
        let shift=p.shoulder[i].sub(rest);
        let lift=smooth01(arm.dot(b.u),-0.96,0.52);
        b.vec(0.,0.014*(lift-smooth01(0.,-0.96,0.52)),0.012*arm.dot(b.f)).add(shift.mul(0.48))
    });
    let row=|index,weight:f64| {
        let mut ring=body_row(p,index);
        for pt in &mut ring {
            let x=pt.sub(p.pelvis_pos).dot(b.r);
            let side=usize::from(x>0.);
            *pt=pt.add(pull[side].mul(weight*smooth01(x.abs(),0.135,0.202)));
        }
        ring
    };
    [row(5,0.55),row(6,1.)]
}

// Artist space is right, forward, up in millimetres. Keep each dart and
// asymmetry in the rest shape when the body turns inside the shell.
fn local([x,y,z]:[i16;3])->[f64;3] {
    [x,y,z].map(|v|f64::from(v)*0.001)
}

pub(super) fn body_row(p:&Pose,row:usize)->[P;10] {
    pattern::BODY[row].map(|v|{
        let [x,y,z]=local(v);
        p.torso_b.map(p.pelvis_pos,x,z,y)
    })
}

// A longer tail covers the seat. Lift the front locally as each thigh
// comes up instead of shortening the whole jacket on a compressed turn.
pub(super) fn skirt(p:&Pose)->[[P;10];4] {
    let b=p.pelvis_b;
    let lift=[0,1].map(|i|{
        let leg=p.knee[i].sub(p.hip[i]).norm();
        smooth01(leg.dot(b.u),-0.90,0.20)
    });
    let row=|index:usize,d:f64,w:f64,blend,fold|{
        let frame=b.blend(p.torso_b,blend);
        pattern::BODY[index].map(|v|{
            let [x,y,z]=local(v);
            let side=(0.5+0.5*x/w).clamp(0.,1.);
            let front=((y+0.003)/d).clamp(0.,1.);
            let knee=lift[0]+(lift[1]-lift[0])*side;
            frame.map(p.pelvis_pos,x,z+0.097*knee*front*fold,y)
        })
    };
    let gait=row(0,0.167,0.207,0.,1.);
    let hem=row(1,0.183,0.222,0.,1.);
    let mut lower=row(2,0.161,0.209,0.33,0.58);
    let mut waist=row(3,0.141,0.184,0.82,0.18);
    // In a tuck the spine can fold far enough for the front of the
    // belt to move below the raised hem. Stack the folds along the bisector.
    let gather=|prev:&[P;10],next:&mut [P;10],t|{
        let up=b.u.lerp(p.torso_b.u,t).norm();
        for (a,v) in prev.iter().zip(next) {
            *v=v.add(up.mul((0.016-v.sub(*a).dot(up)).max(0.)));
        }
    };
    gather(&hem,&mut lower,0.17);
    gather(&lower,&mut waist,0.58);
    [gait,hem,lower,waist]
}

// The inner liner and outer snow gaiter turn together. The tongue
// resists forward flex near the ankle but yields farther up the shin.
// A twisted leg in a fall must never drag the sole off its mount.
pub(super) fn collar(foot:Basis,shin:P)->P {
    let down=foot.rot_r(0.16).u.mul(-1.);
    let weight=0.72*smooth01(shin.dot(down),0.30,0.92);
    shin.lerp(down,weight).norm()
}

fn trouser_cuff(ankle:P,foot:Basis,shin:P,across:P)->[[P;8];3] {
    let axis=collar(foot,shin);
    let flex=smooth01(1.-shin.dot(foot.u.mul(-1.)),0.01,0.38);
    let ring=|h:f64,follow:f64,w:f64,d:f64,fold:f64,roll:f64|{
        let normal=shin.lerp(axis,follow).norm();
        let centre=ankle.sub(normal.mul(h));
        let (x,y)=transport(shin,normal,across);
        let mut row=make_ring::<8>(centre,x,y,w,d,0.);
        // The outside falls over the heel. The front stacks on the
        // tongue in a squat. Alternate the bias across the two folds.
        for pt in &mut row {
            let radial=pt.sub(centre);
            let side=radial.dot(foot.r)/w;
            let front=radial.dot(foot.f)/d;
            let pull=fold*side+roll*front+0.004*side*front;
            *pt=pt.add(normal.mul(pull))
                .add(radial.mul(roll*(2.4*side-3.2*flex*front)));
        }
        row
    };
    [ring(0.166,0.25,0.084,0.088,-0.006,0.005),
     ring(0.103,0.66,0.098,0.101,0.010,0.005+0.007*flex),
     ring(0.042,0.90,0.092,0.095,0.003,-0.008-0.006*flex)]
}

pub(super) fn draw_legs(m: &mut Mesh, p: &Pose, pal: &Palette) {
    for si in 0..2 {
        let hip = p.hip[si];
        let knee = p.knee[si];
        let ankle = p.ankle[si];
        let t_thigh = knee.sub(hip).norm();
        let t_shin = ankle.sub(knee).norm();
        let bend = Bend::knee(t_thigh, t_shin, p.foot_b[si].r);

        let r0 = make_ring::<8>(hip, bend.rx0, bend.ry0, 0.094, 0.102, 0.05);
        let r1 = make_ring::<8>(hip.lerp(knee, 0.50), bend.rx0, bend.ry0, 0.094, 0.098, 0.06);
        let [k0,k1,k2,k3]=KNEE_SECTIONS.map(|sec|bend.ring::<8>(knee,KNEE_SPAN,0.66,sec));
        let r4 = make_ring::<8>(knee.lerp(ankle, 0.45), bend.rx1, bend.ry1, 0.086, 0.092, -0.05);
        let [r5,r6,r7]=trouser_cuff(ankle,p.foot_b[si],t_shin,bend.rx1);

        surface::fitted(m,[&r0,&r1,&k0,&k1,&k2,&k3,&r4,&r5,&r6,&r7],
            [0.,0.26,0.38,0.47,0.56,0.65,0.74,0.84,0.92,1.],|band,i|(Fabric::Trousers,match band {
            0=>pal.pants_main,
            1=>bend.shade(pal.pants_main,-1.,0.38,i,8),
            2=>bend.shade(pal.pants_main,-2./3.,0.72,i,8),
            3=>{
                let pad=if i==1 || i==2 {pal.pants_patch}else{pal.pants_main};
                bend.shade(pad,0.,1.,i,8)
            }
            4=>bend.shade(pal.pants_main,2./3.,0.72,i,8),
            5=>bend.shade(pal.pants_main,1.,0.38,i,8),
            _=>{
                let inner=if si==0 {i==0 || i==7}else{i==3 || i==4};
                let dye=if inner {pal.pants_patch}else{pal.pants_main};
                tint(dye,[0.98,1.02,0.94][band-6])
            }
        }));
        cap_ring(m, &r7, pal.pants_patch);
    }
}

// Only the local helmet can put the wrist within a few centimetres of
// the lens. The shoulder stays behind the eye, anchored to the same two
// solved bones as the chase sleeve. Each cross section has a stitched edge.
pub(super) fn shell(m:&mut Mesh,p:&Pose,pal:&Palette,si:usize,hint:P) {
    let (sh,el,ha)=(p.shoulder[si],p.elbow[si],p.hand[si]);
    let upper=el.sub(sh).norm();
    let fore=ha.sub(el).norm();
    let bend=Bend::new(upper,fore,hint);
    let shoulder=make_ring::<12>(sh.sub(upper.mul(0.02)),bend.rx0,bend.ry0,0.072,0.074,0.);
    let bicep=make_ring::<12>(sh.lerp(el,0.48),bend.rx0,bend.ry0,0.064,0.066,0.02);
    let [e0,e1,e2]=ELBOW_SECTIONS.map(|sec|bend.ring::<12>(el,ELBOW_SPAN,0.56,sec));
    let fold=|z:f64,r:f64,pinch:f64| {
        let centre=ha.add(fore.mul(z));
        let mut ring=make_ring::<12>(centre,bend.rx1,bend.ry1,r,r*1.035,0.025);
        // A bias fold, deepest on the inside of the bend. Its crest
        // travels with the elbow as the shell compresses against the cuff.
        for pt in &mut ring {
            let radial=pt.sub(centre);
            let seam=radial.dot(bend.rx1)/r;
            let pressure=bend.flex*(0.5+0.5*radial.dot(bend.inner)/r);
            let scale=1.+pinch*(0.02+0.105*pressure+0.022*seam);
            *pt=centre.add(radial.mul(scale)).add(fore.mul(seam*0.007+pressure*0.004));
        }
        ring
    };
    let belly=fold(-0.148,0.056,0.6);
    let pleat=fold(-0.132,0.053,-0.86);
    let hem=fold(-0.109,0.054,0.52);
    cap_ring(m,&shoulder,pal.jacket_yoke);
    surface::fitted(m,[&shoulder,&bicep,&e0,&e1,&e2,&belly,&pleat,&hem],
        [0.,0.29,0.44,0.62,0.82,0.88,0.93,1.],|band,i|{
            let side=matches!(i,0|5|6|11);
            let dye=match band {
                0=>pal.jacket_yoke,
                1|2 if i==0 || i==6=>pal.jacket_accent,
                _ if side=>tint(pal.jacket_main,0.67),
                _=>pal.jacket_main,
            };
            let c=match band {
                1..=4=>bend.shade(dye,[-1.,-0.5,0.5,1.][band-1],0.92,i,12),
                5=>tint(dye,0.76),
                _=>dye,
            };
            (Fabric::Shell,c)
        });

    // Turn the bound hem back into the sleeve. The lining continues under
    // the flared glove, so neither side opens as the hand rolls on a pole.
    let cuff=|z,r|make_ring::<12>(ha.add(fore.mul(z)),bend.rx1,bend.ry1,r,r*1.015,0.);
    let inner=cuff(-0.127,0.042);
    let welt=cuff(-0.118,0.064);
    let tape=cuff(-0.113,0.064);
    let edge=cuff(-0.073,0.057);
    let liner=cuff(-0.025,0.048);
    surface::fitted(m,[&inner,&welt,&tape,&edge,&liner],[0.,0.07,0.13,0.56,1.],|band,i|{
        let colour=match band {
            0=>pal.glove,
            1 if !matches!(i,6..=9)=>tint(pal.jacket_accent,0.78),
            2=>[0.032,0.041,0.056],
            _=>pal.glove,
        };
        (Fabric::Gauntlet,colour)
    });
}

fn draw_sleeve(m:&mut Mesh,p:&Pose,pal:&Palette,si:usize)->Cuff {
    let (sh,el,ha)=(p.shoulder[si],p.elbow[si],p.hand[si]);
    let upper=el.sub(sh).norm();
    let fore=ha.sub(el).norm();
    // Swing the pattern from an outstretched arm. Projecting the chest
    // forward vector onto the arm flips the seam as the hand reaches ahead.
    let out=p.torso_b.r.mul(if si==0 {-1.}else{1.});
    let (across,_)=transport(out,upper,p.torso_b.f);
    let bend=Bend::new(upper,fore,across);
    let hand=shell_fit::hand(out,p.torso_b);
    let (shoulder,[mut top,cap,round,r1])=sleeve_head(sh,upper,out,p.torso_b);
    // The inner seam is sewn to the chest. Scapular motion lifts the
    // outer cap, but must not pull this hidden edge out through the yoke.
    let seam=p.pelvis_pos.add(p.torso_b.u.mul(0.470)).add(out.mul(0.205));
    for pt in &mut top { *pt=pt.add(seam.sub(sh)); }
    let [e0,e1,e2]=elbow_folds(&bend,el,hand);
    let r3=shell_fit::forearm(&bend,el,ha,hand);
    cap_ring(m,&top,pal.jacket_yoke);
    surface::panels(m,&[&top,&cap,&round,&r1,&e0,&e1,&e2],
        &[0.,0.09,0.18,0.266,0.50,0.75,1.],hand<0.,|band,i|{
            if band<3 {
                let s=(shell_fit::CAP[band]+shell_fit::CAP[band+1])*0.5;
                return (Fabric::Shell,shoulder.shade(pal.jacket_yoke,s,0.82,i,8))
            }
            let panel=if hand<0. {7-i}else{i};
            let dye=if band<=4 && matches!(panel,0|4) {pal.jacket_accent}else{pal.jacket_main};
            let (s,w)=[(-1.,0.38),(-0.5,0.92),(0.5,0.92)][band-3];
            (Fabric::Shell,bend.shade(dye,s,w,i,8))
        });
    // Spend the extra ring over the shoulder. The gauntlet's webbing and
    // binding already come from its length coordinate in the material.
    let ring=make_ring::<8>(ha.sub(fore.mul(0.025)),bend.rx1,bend.ry1,0.054,0.054,0.);
    surface::panels(m,&[&e2,&r3,&ring],&[0.,0.44,1.],hand<0.,|band,i|{
        let panel=if hand<0. {7-i}else{i};
        let dye=match (band,panel) {
            (0,_)=>bend.shade(pal.jacket_main,1.,0.38,i,8),
            (1,0|1|7)=>tint(pal.jacket_accent,0.84),
            _=>pal.glove,
        };
        (Fabric::Gauntlet,dye)
    });
    Cuff{ring,tangent:fore,rx:bend.rx1,ry:bend.ry1}
}

pub(super) fn arm(m:&mut Mesh,p:&Pose,pal:&Palette,si:usize,wrap:f64) {
    let cuff=draw_sleeve(m,p,pal,si);
    mitten::draw(m,p,pal,si,cuff,wrap);
}

#[cfg(test)]
pub(super) fn held_mitten(hand:&mut Mesh,p:&Pose,pal:&Palette,si:usize) {
    let cuff=draw_sleeve(&mut Mesh::default(),p,pal,si);
    mitten::draw(hand,p,pal,si,cuff,1.);
}

#[cfg(test)]
mod tests;
