mod balance;
mod brake;
mod chair;
mod distance;
mod duct;
mod equipment;
pub(super) use distance::passer;
mod glove;
mod goggles;
mod guest;
mod helmet;
mod hood;
mod indy;
mod weight;
mod impact;
mod jib;
mod load;
mod satchel;
mod ski_grab;
#[cfg(test)]
mod luff;
#[cfg(test)]
mod pendulum;
mod poles;
mod portrait;
mod skate;
#[cfg(test)]
mod spin;
mod surface;
mod tailor;
use tailor::draw_legs;
use jib::helmet_sleeves;
pub(super) use helmet::frame_grab;
pub(super) use impact::Catch;
use super::{Grip,Mesh,edge};
use guns_core::{V3, v3};
use guns_render::alpine::Fabric;
use guns_flight::snow::{Rider, Sport};

use std::f64::consts::PI;

const UPPER_ARM:f64=0.29;
const FOREARM:f64=0.26;

#[derive(Clone, Copy)]
struct P(f64, f64, f64);

impl P {
    #[inline]
    fn add(self, o: P) -> P {
        P(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
    #[inline]
    fn sub(self, o: P) -> P {
        P(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
    #[inline]
    fn mul(self, s: f64) -> P {
        P(self.0 * s, self.1 * s, self.2 * s)
    }
    #[inline]
    fn dot(self, o: P) -> f64 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    #[inline]
    fn cross(self, o: P) -> P {
        P(
            self.1 * o.2 - self.2 * o.1,
            self.2 * o.0 - self.0 * o.2,
            self.0 * o.1 - self.1 * o.0,
        )
    }
    #[inline]
    fn len(self) -> f64 {
        self.dot(self).sqrt()
    }
    #[inline]
    fn norm(self) -> P {
        let l = self.len();
        if l > 1e-9 { self.mul(1.0 / l) } else { P(0.0, 1.0, 0.0) }
    }
    #[inline]
    fn lerp(self, o: P, t: f64) -> P {
        self.add(o.sub(self).mul(t))
    }
    #[inline]
    fn v(self) -> V3 {
        v3(self.0, self.1, self.2)
    }
}

#[derive(Clone, Copy)]
struct Basis {
    r: P,
    u: P,
    f: P,
}

impl Basis {
    #[inline]
    fn map(self, origin: P, x: f64, y: f64, z: f64) -> P {
        origin.add(self.r.mul(x)).add(self.u.mul(y)).add(self.f.mul(z))
    }
    #[inline]
    fn vec(self, x: f64, y: f64, z: f64) -> P {
        self.r.mul(x).add(self.u.mul(y)).add(self.f.mul(z))
    }
    /// Roll around forward axis (+a leans +u toward +r).
    #[inline]
    fn rot_f(self, a: f64) -> Basis {
        let (s, c) = (a.sin(), a.cos());
        Basis {
            r: self.r.mul(c).sub(self.u.mul(s)),
            u: self.u.mul(c).add(self.r.mul(s)),
            f: self.f,
        }
    }
    /// Pitch around right axis (+a pitches +u forward toward +f).
    #[inline]
    fn rot_r(self, a: f64) -> Basis {
        let (s, c) = (a.sin(), a.cos());
        Basis {
            r: self.r,
            u: self.u.mul(c).add(self.f.mul(s)),
            f: self.f.mul(c).sub(self.u.mul(s)),
        }
    }
    /// Yaw around up axis (+a turns +f toward +r).
    #[inline]
    fn rot_u(self, a: f64) -> Basis {
        let (s, c) = (a.sin(), a.cos());
        Basis {
            r: self.r.mul(c).sub(self.f.mul(s)),
            u: self.u,
            f: self.f.mul(c).add(self.r.mul(s)),
        }
    }
    fn blend(self,other:Basis,t:f64)->Basis {
        if t<=0. {return self}
        if t>=1. {return other}
        Basis::from_u_hint_f(self.u.lerp(other.u,t),self.f.lerp(other.f,t))
    }
    fn from_u_hint_f(u: P, f_hint: P) -> Basis {
        let u = u.norm();
        let fp = f_hint.sub(u.mul(f_hint.dot(u)));
        let f = if fp.len() > 1e-6 {
            fp.norm()
        } else {
            let fb = if u.2.abs() < 0.9 { P(0.0, 0.0, 1.0) } else { P(1.0, 0.0, 0.0) };
            fb.sub(u.mul(fb.dot(u))).norm()
        };
        let r = u.cross(f).norm();
        Basis { r, u, f }
    }
}

#[inline]
fn smooth01(x: f64, a: f64, b: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// Half the distance between bindings on snow, also used by the wake.
pub(super) fn ski_spacing(speed_fraction:f64,edge_abs:f64)->f64 {
    0.145-0.020*speed_fraction+0.022*edge_abs
}

#[inline]
fn tri(m: &mut Mesh, a: P, b: P, c: P, rgb: [f32; 3]) {
    m.tri(a.v(), b.v(), c.v(), rgb);
}

#[inline]
fn quad(m: &mut Mesh, a: P, b: P, c: P, d: P, rgb: [f32; 3]) {
    m.tri(a.v(), b.v(), c.v(), rgb);
    m.tri(a.v(), c.v(), d.v(), rgb);
}

fn cap_ring(m: &mut Mesh, ring: &[P], rgb: [f32; 3]) {
    for i in 1..ring.len().saturating_sub(1) {
        tri(m, ring[0], ring[i], ring[i + 1], rgb);
    }
}

fn loft_band(m: &mut Mesh, a: &[P], b: &[P], mut color: impl FnMut(usize) -> [f32; 3]) {
    let n = a.len();
    for i in 0..n {
        let j = (i + 1) % n;
        quad(m, a[i], a[j], b[j], b[i], color(i));
    }
}

fn make_ring<const N: usize>(center: P, rx: P, ry: P, wx: f64, wy: f64, skew_y: f64) -> [P; N] {
    let mut out = [P(0.0, 0.0, 0.0); N];
    for (i, slot) in out.iter_mut().enumerate() {
        let th = 2.0 * PI * (i as f64) / (N as f64);
        let c = th.cos();
        let s = th.sin();
        let sy = if s >= 0.0 { wy * (1.0 + skew_y) * s } else { wy * (1.0 - skew_y) * s };
        *slot = center.add(rx.mul(wx * c)).add(ry.mul(sy));
    }
    out
}

fn ortho_frame(tangent: P, hint_r: P) -> (P, P) {
    let t = tangent.norm();
    let proj = hint_r.sub(t.mul(hint_r.dot(t)));
    let rx = if proj.len() > 1e-5 {
        proj.norm()
    } else {
        let fb = if t.1.abs() < 0.9 { P(0.0, 1.0, 0.0) } else { P(1.0, 0.0, 0.0) };
        t.cross(fb).norm()
    };
    let ry = t.cross(rx).norm();
    (rx, ry)
}

fn box_basis(m: &mut Mesh, b: Basis, c: P, hx: f64, hy: f64, hz: f64, rgb: [f32; 3]) {
    let p000 = b.map(c, -hx, -hy, -hz);
    let p100 = b.map(c, hx, -hy, -hz);
    let p110 = b.map(c, hx, hy, -hz);
    let p010 = b.map(c, -hx, hy, -hz);
    let p001 = b.map(c, -hx, -hy, hz);
    let p101 = b.map(c, hx, -hy, hz);
    let p111 = b.map(c, hx, hy, hz);
    let p011 = b.map(c, -hx, hy, hz);
    quad(m, p001, p101, p111, p011, rgb);
    quad(m, p100, p000, p010, p110, rgb);
    quad(m, p010, p110, p111, p011, rgb);
    quad(m, p000, p001, p101, p100, rgb);
    quad(m, p101, p100, p110, p111, rgb);
    quad(m, p000, p001, p011, p010, rgb);
}

fn ribbon_line(m: &mut Mesh, a: P, b: P, half_w: f64, rgb: [f32; 3]) {
    let d = b.sub(a);
    if d.len() < 1e-5 {
        return;
    }
    let (u, v) = ortho_frame(d, P(1.0, 0.0, 0.0));
    let du = u.mul(half_w);
    let dv = v.mul(half_w);
    quad(m, a.sub(du), a.add(du), b.add(du), b.sub(du), rgb);
    quad(m, a.sub(dv), a.add(dv), b.add(dv), b.sub(dv), rgb);
}

fn solve_ik(root: P, target: P, l1: f64, l2: f64, pole_hint: P) -> (P, P) {
    let diff = target.sub(root);
    let raw_d = diff.len();
    let max_d = (l1 + l2) * 0.995;
    let min_d = (l1 - l2).abs().max(0.05);
    let d = raw_d.clamp(min_d, max_d);
    let dir = if raw_d > 1e-6 { diff.mul(1.0 / raw_d) } else { P(0.0, -1.0, 0.0) };
    let end = root.add(dir.mul(d));
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let along = l1 * cos_a;
    let perp_len = (l1 * l1 - along * along).max(0.0).sqrt();
    let proj = pole_hint.sub(dir.mul(pole_hint.dot(dir)));
    let bend_dir = if proj.len() > 1e-6 {
        proj.norm()
    } else {
        let fb = if dir.1.abs() < 0.9 { P(0.0, 1.0, 0.0) } else { P(1.0, 0.0, 0.0) };
        dir.cross(fb).norm()
    };
    let mid = root.add(dir.mul(along)).add(bend_dir.mul(perp_len));
    (mid, end)
}

#[derive(Clone, Copy)]
struct Palette {
    profile: portrait::Profile,
    jacket_main: [f32; 3],
    jacket_yoke: [f32; 3],
    jacket_accent: [f32; 3],
    jacket_side: [f32; 3],
    pants_main: [f32; 3],
    pants_patch: [f32; 3],
    helmet_main: [f32; 3],
    helmet_stripe: [f32; 3],
    goggle_frame: [f32; 3],
    goggle_lens: [f32; 3],
    goggle_strap: [f32; 3],
    pack_main: [f32; 3],
    pack_trim: [f32; 3],
    boot_shell: [f32; 3],
    boot_cuff: [f32; 3],
    glove: [f32; 3],
    skin: [f32; 3],
    gaiter: [f32; 3],
    metal: [f32; 3],
    dark_metal: [f32; 3],
    ski_primary: [f32; 3],
    ski_secondary: [f32; 3],
    ski_base: [f32; 3],
    wing_main: [f32; 3],
    wing_band: [f32; 3],
    wing_tip: [f32; 3],
    wing_under: [f32; 3],
    wing_mouth: [f32; 3],
    line_col: [f32; 3],
    toggle_col: [f32; 3],
}

impl Palette {
    fn client(&mut self,id:usize) {
        let coat=super::clients::CLIENTS[id].coat;
        self.jacket_main=coat;
        self.jacket_yoke=coat.map(|v|v*0.55);
        self.helmet_main=coat;
    }
}

fn palette(second: bool) -> Palette {
    if !second {
        Palette {
            profile: portrait::Profile::Long,
            jacket_main: [0.027, 0.183, 0.397],
            jacket_yoke: [0.022, 0.071, 0.126],
            jacket_accent: [0.91, 0.374, 0.038],
            jacket_side: [0.018, 0.050, 0.081],
            pants_main: [0.052, 0.061, 0.069],
            pants_patch: [0.018, 0.025, 0.034],
            helmet_main: [0.026, 0.102, 0.188],
            helmet_stripe: [0.076, 0.204, 0.334],
            goggle_frame: [0.012, 0.013, 0.016],
            goggle_lens: [0.010, 0.42, 0.93],
            goggle_strap: [0.85, 0.328, 0.024],
            pack_main: [0.035, 0.048, 0.061],
            pack_trim: [0.64, 0.222, 0.036],
            boot_shell: [0.032, 0.052, 0.105],
            boot_cuff: [0.105, 0.196, 0.254],
            glove: [0.016, 0.018, 0.024],
            skin: [0.64, 0.34, 0.21],
            gaiter: [0.014, 0.018, 0.028],
            metal: [0.46, 0.51, 0.57],
            dark_metal: [0.055, 0.062, 0.075],
            ski_primary: [0.022, 0.175, 0.66],
            ski_secondary: [0.90, 0.50, 0.024],
            ski_base: [0.014, 0.015, 0.018],
            wing_main: [0.024, 0.185, 0.72],
            wing_band: [0.92, 0.52, 0.024],
            wing_tip: [0.78, 0.84, 0.90],
            wing_under: [0.075, 0.29, 0.74],
            wing_mouth: [0.008, 0.012, 0.022],
            line_col: [0.032, 0.038, 0.048],
            toggle_col: [0.96, 0.44, 0.016],
        }
    } else {
        Palette {
            profile: portrait::Profile::Round,
            jacket_main: [0.84, 0.319, 0.036],
            jacket_yoke: [0.035, 0.103, 0.191],
            jacket_accent: [0.069, 0.272, 0.405],
            jacket_side: [0.014, 0.028, 0.075],
            pants_main: [0.028, 0.050, 0.086],
            pants_patch: [0.009, 0.015, 0.032],
            helmet_main: [0.74, 0.78, 0.82],
            helmet_stripe: [0.022, 0.17, 0.65],
            goggle_frame: [0.012, 0.014, 0.020],
            goggle_lens: [0.99, 0.245, 0.016],
            goggle_strap: [0.022, 0.16, 0.62],
            pack_main: [0.014, 0.032, 0.088],
            pack_trim: [0.384, 0.146, 0.044],
            boot_shell: [0.020, 0.024, 0.034],
            boot_cuff: [0.024, 0.185, 0.68],
            glove: [0.015, 0.019, 0.028],
            skin: [0.60, 0.31, 0.19],
            gaiter: [0.012, 0.022, 0.055],
            metal: [0.46, 0.51, 0.57],
            dark_metal: [0.055, 0.062, 0.075],
            ski_primary: [0.88, 0.46, 0.020],
            ski_secondary: [0.020, 0.16, 0.64],
            ski_base: [0.014, 0.015, 0.018],
            wing_main: [0.88, 0.46, 0.020],
            wing_band: [0.018, 0.145, 0.64],
            wing_tip: [0.78, 0.84, 0.90],
            wing_under: [0.82, 0.52, 0.095],
            wing_mouth: [0.008, 0.012, 0.022],
            line_col: [0.032, 0.038, 0.048],
            toggle_col: [0.96, 0.44, 0.016],
        }
    }
}

struct Pose {
    slope_b: Basis,
    horiz_b: Basis,
    pelvis_pos: P,
    pelvis_b: Basis,
    torso_b: Basis,
    shoulder_c: P,
    neck_pos: P,
    head_pos: P,
    head_b: Basis,
    hip: [P; 2],
    knee: [P; 2],
    ankle: [P; 2],
    foot_b: [Basis; 2],
    shoulder: [P; 2],
    elbow: [P; 2],
    hand: [P; 2],
    hand_b: [Basis; 2],
    pole_tip: [P; 2],
    ski_origin: [P; 2],
    ski_b: [Basis; 2],
    board_origin: P,
    board_b: Basis,
    stance_sign: f64,
    brake_pull: [f64; 2],
    indy:indy::Hold,
    nose:f64,
}

// Adapt the apron pilot's damped tracking to continuous edge pressure.
// Integrate on the rider clock, once per tick even in split screen. The
// bindings respond first, then pelvis, sternum, and finally the free arms.
#[derive(Default)]
pub(super) struct Balance {
    pub kit:load::Suspension,
    pub pose:[f64;4],
    pub speed:f64,
    rate:[f64;4],
    settle:f64,
}

pub(super) fn landing(r:&Rider)->f64 {
    (r.touchdown/8.).min(1.)
}

impl Balance {
    pub fn step(&mut self,r:&Rider,compression:f64) {
        // A collision changes velocity immediately. Only the posture driven
        // by speed settles over a few frames, independently of the impulse.
        self.speed+=(r.speed()-self.speed)*0.11;
        let [hip,chest,_,_]=self.pose;
        let edge=if r.grounded && r.sport!=Sport::Wing {
            edge::pressure(r).side
        }else{r.edge.clamp(-1.,1.)};
        // Legs yield under extra support and reach for the snow over rolls.
        // Keep the larger of landing and terrain compression, never stack
        // the two or let the far side of a roll cancel a fresh touchdown.
        let travel=(0.36*r.support_delta).clamp(-0.24,0.65);
        let flex=compression.max(travel)+travel.min(0.)*(1.-smooth01(compression,0.,0.15));
        let targets=[edge,0.65*hip+0.35*edge,0.75*chest+0.25*hip,
            if r.grounded {flex}else{0.}];
        for (i,w) in [31.,23.,19.,29.].into_iter().enumerate() {
            self.rate[i]+=super::DT*(w*w*(targets[i]-self.pose[i])-1.66*w*self.rate[i]);
            self.pose[i]+=super::DT*self.rate[i];
        }
        // Follow the impact, never terrain chatter or a steering change.
        let target=if r.grounded && !r.fallen {compression}else{0.};
        self.settle+=(target-self.settle)*0.092;
        self.kit.step(r,self.rate);
    }
}

// Each binding defines a ball of reachable pelvis positions. On very
// steep traverses bring the hips toward the midpoint of those balls until
// both legs fit. Leave a little knee flexion even on the downhill leg.
fn planted(desired:P,basis:Basis,boots:[P;2],reach:f64)->P {
    let left=boots[0].sub(basis.vec(-0.105,-0.02,0.));
    let right=boots[1].sub(basis.vec(0.105,-0.02,0.));
    let limit=reach*0.98;
    if desired.sub(left).len().max(desired.sub(right).len())<=limit {return desired}
    let centre=left.lerp(right,0.5);
    let half=right.sub(centre);
    let ray=desired.sub(centre).norm();
    let along=ray.dot(half).abs();
    let span=(limit*limit-half.dot(half)+along*along).max(0.).sqrt()-along;
    centre.add(ray.mul(span))
}

// The pole of each knee points over the toe. In the plane of that
// hinge, a forward limit on the shin fixes the furthest-forward hip
// that still leaves a full thigh to the knee. Sit back over the heels
// before solving either knee. Both feet keep their binding sockets.
fn sit_back(mut seat:P,hips:Basis,ankles:[P;2],feet:[Basis;2],back:P)->P {
    for _ in 0..2 {
        let mut retreat=0_f64;
        for i in 0..2 {
            let h=hips.map(seat,if i==0 {-0.105}else{0.105},-0.02,0.).sub(ankles[i]);
            let front=h.dot(feet[i].f);
            let height=h.sub(feet[i].f.mul(front)).len();
            let rise=(height-0.28).clamp(0.,0.415);
            let limit=0.328-(0.44*0.44-rise*rise).sqrt();
            retreat=retreat.max(front-limit);
        }
        seat=seat.add(back.mul(retreat*0.76*smooth01(retreat,0.,0.040)));
    }
    seat
}

#[derive(Default,Clone,Copy)]
pub(super) struct Motion {
    pub guest:Option<super::clients::Reaction>,
    pub drone:Option<super::powered::Wing>,
    pub kit:load::Load,
    pub balance:Option<[f64;4]>,
    pub ride_out:[f64;2],
    pub cant:f64,
    pub ramp:Option<f64>,
    // Box contact, downhill press and travel-right balance.
    pub jib:[f64;3],
    // Signed pivot across the runout, braking load, rise after the stop.
    pub stop:[f64;3],
    pub recovery:f64,
    pub salute:f64,
    pub wave:[f64;3],
    pub wire:f64,
    pub rail:V3,
    pub saddle:f64,
    pub correcting:f64,
    pub posture:Option<(f64,f64)>,
    pub speed:Option<f64>,
    pub local:usize,
    pub reverse:f64,
    // Stance at the lip stays fixed while the rider rotates.
    pub switch_entry:bool,
    pub twist:Option<super::park::Twist>,
    pub rise:f64,
    pub catch:Option<Catch>,
    pub pitch:Option<(V3,f64)>,
    pub helmet:Option<(guns_render::Camera,f64)>,
    pub pull:f64,
    pub sail:[f64;5],
    pub hang:super::wing::Hang,
    pub luff:super::breeze::Luff,
    pub load:[f64;2],
    pub toggle:f64,
    pub reach:f64,
    pub held:Option<u32>,
    pub indy_fold:Option<f64>,
    pub grip:Grip,
    pub compression:f64,
    pub skate:Option<super::traverse::Skate>,
    pub plant:Option<super::traverse::Plant>,
    pub press:f64,
    pub tuck:f64,
    // A soft course obstacle has just brushed the pilot. The first value is
    // the signed lateral side struck, already weighted by strength. The
    // second value is the full brace strength used to compress the body.
    pub brace:[f64;2],
}

// Weight the twist by the angle of the bindings relative to travel. The
// spin folds into stance plus residual yaw at touchdown, without a pose cut.
pub(super) fn reverse(rotation:f64)->f64 {
    smooth01(-rotation.cos(),-0.8,0.8)
}

fn compute_pose(r: &Rider, second: bool, grade: [f64; 2], time: f64, motion: Motion) -> Pose {
    if r.fallen && r.grounded && (r.sport!=Sport::Wing || motion.drone.is_some()) && let Some(hit)=motion.catch {
        // The slide starts and ends on this frame's normal stance. This
        // keeps the same bindings, pressure, body size and riding controls.
        let mut riding=*r;
        riding.fallen=false;
        let mut pose=base_pose(&riding,second,grade,time,motion);
        impact::brace(&mut pose,r,motion.rise,hit);
        return pose
    }
    base_pose(r,second,grade,time,motion)
}

fn base_pose(r: &Rider, second: bool, grade: [f64; 2], time: f64, motion: Motion) -> Pose {
    let slide=jib::Slide::new(r,motion);
    let stop=brake::Stop::new(r,motion,second);
    let end:f64=match motion.grip {Grip::Standard=>0.,Grip::Front=>1.,Grip::Back=>-1.};
    let (air,load)=motion.posture.unwrap_or((if r.grounded {0.}else{1.},0.));
    let grab=if r.sport==Sport::Board && matches!(motion.grip,Grip::Front) {
        glove::catch_nose(air,motion.reach)
    }else{smooth01(motion.reach,0.,1.)*air};
    let hook=grab;
    // The launch and landing already ease the legs. Multiplying by
    // another falling curve here would straighten them in two frames.
    let grab=motion.indy_fold.map_or(grab,|fold|fold.min(air));
    let press=motion.press*(1.-air)*(1.-slide.on);
    let tuck=motion.tuck*(1.-air)*(1.-slide.on);
    let [hip_load,chest_load,arm_load,flex]=motion.balance.unwrap_or([r.edge,r.edge,r.edge,motion.compression]);
    // The kicker preload already bends the knees on the approach.
    let brace=if r.sport==Sport::Wing {motion.brace[1].clamp(0.,1.)}else{0.};
    let absorb=(flex*(1.-air)*(1.-load)+0.78*press+0.53*tuck+0.72*load+0.34*brace).min(1.);
    let feet = P(r.x, r.y, r.z);
    let gx = grade[0];
    let gz = grade[1];
    let (sy, cy) = (r.yaw.sin(), r.yaw.cos());
    let fwd_h = P(sy, 0.0, cy);
    let right_h = P(cy, 0.0, -sy);
    let world_up = P(0.0, 1.0, 0.0);
    let horiz_b = Basis { r: right_h, u: world_up, f: fwd_h };

    let slope_n = P(-gx, 1.0, -gz).norm();
    let slope_fwd = P(fwd_h.0, fwd_h.0 * gx + fwd_h.2 * gz, fwd_h.2).norm();
    let slope_right = slope_n.cross(slope_fwd).norm();
    let slope_b = Basis { r: slope_right, u: slope_n, f: slope_fwd };

    // The simulation expresses edge in travel space. An uphill-facing
    // nose has its right edge on the rider's travel-left side.
    let turn=motion.twist.unwrap_or(super::park::Twist{stance:motion.reverse,..Default::default()});
    let switch=turn.stance;
    // Unwind the chest as soon as the hand leaves the pole. Waiting
    // for the knees to tuck forces the neck round in a few frames.
    let reverse=switch.min(1.-motion.indy_fold.unwrap_or(motion.reach));
    let coil=turn.chest*(1.-grab);
    let sweep=turn.arms*(1.-grab);
    let edge = r.edge.clamp(-1.0, 1.0)*(1.-2.*motion.reverse)*(1.-slide.on);
    let travel=1.-2.*motion.reverse;
    // The touchdown impulse is signed along travel, so the other end
    // of the equipment takes the load when riding switch.
    let [drive,spread]=motion.ride_out;
    let rock=drive*travel;
    let swing_out=spread*travel;
    let hip_load=hip_load.clamp(-1.,1.)*travel*(1.-slide.on);
    let chest_load=chest_load.clamp(-1.,1.)*travel*(1.-slide.on);
    // The box takes over the old edge load for every joint. Leaving
    // arm lag at full strength would wind the shoulders on a flat deck.
    let recovery=(hip_load-arm_load*travel*(1.-slide.on)).clamp(-1.,1.);
    let edge_abs = edge.abs();
    let spd_t = smooth01(motion.speed.unwrap_or_else(||r.speed()), 1.5, 25.0);
    let wing = r.wing.clamp(0.0, 1.0);
    let stance_sign = if second { -1.0 } else { 1.0 };

    let l_thigh = 0.44;
    let l_shin = 0.43;
    let l_uarm = UPPER_ARM;
    let l_farm = FOREARM;

    let brake_pull=super::wing::brakes(motion.pull,motion.toggle).map(|v|0.14+0.86*v);

    if r.fallen {
        let dir_s = if second { -1.0 } else { 1.0 };
        // Pull the equipment under the hips, brace on the snow and
        // unfold into a low stance. Solve knees and elbows at every step.
        let gather=smooth01(motion.rise,0.,0.65);
        let lift=smooth01(motion.rise,0.18,1.);
        let board=r.sport==Sport::Board;
        let tumble_b = slope_b.rot_u(dir_s * 0.78);
        let pelvis_pos = slope_b.map(feet,0.,0.16+0.48*lift,-0.05+0.07*lift);
        let pelvis_b = slope_b.rot_u(dir_s*(0.78*(1.-lift)+if board {1.24*lift}else{0.}))
            .rot_r(1.32-1.12*lift).rot_f(dir_s*0.35*(1.-lift));
        let torso_b = pelvis_b.rot_r(0.12+0.26*lift).rot_u(-dir_s*(0.18+0.04*lift));
        let shoulder_c = torso_b.map(pelvis_pos, 0.0, 0.48, 0.0);
        let neck_pos = torso_b.map(shoulder_c, 0.0, 0.07, 0.01);
        let head_b = torso_b.rot_r(-0.28-0.30*lift).rot_u(dir_s*(0.45*(1.-lift)-if board {1.02*lift}else{0.}));
        let head_pos = head_b.map(neck_pos, 0.0, 0.12, 0.02);

        let hip = [
            pelvis_b.map(pelvis_pos, -0.105, -0.02, 0.0),
            pelvis_b.map(pelvis_pos, 0.105, -0.02, 0.0),
        ];
        let loose=1.-gather;
        let ski_origin = [
            slope_b.map(feet, -0.14-0.20*loose, 0.015, -0.26*loose),
            slope_b.map(feet, 0.14+0.12*loose, 0.015, -0.14*loose),
        ];
        let ski_b = [slope_b.rot_u(-0.55*loose).rot_f(-0.22*loose), slope_b.rot_u(0.46*loose).rot_f(0.18*loose)];
        let board_origin = slope_b.map(feet, 0.0, 0.016, -0.16*loose);
        let board_b = slope_b.rot_u(dir_s * 0.95*loose).rot_f(0.16*loose);

        let foot_b = match r.sport {
            Sport::Board => [
                board_b.rot_u(stance_sign * (PI*0.5+if second {0.15}else{-0.26})),
                board_b.rot_u(stance_sign * (PI*0.5+if second {-0.26}else{0.15})),
            ],
            Sport::Ski | Sport::Wing => [ski_b[0], ski_b[1]],
        };
        let ankle_tgt = match r.sport {
            Sport::Board => [
                board_b.map(board_origin, 0.0, 0.105, stance_sign * 0.265),
                board_b.map(board_origin, 0.0, 0.105, -stance_sign * 0.265),
            ],
            Sport::Ski | Sport::Wing => [
                ski_b[0].map(ski_origin[0], 0.0, 0.105, -0.02),
                ski_b[1].map(ski_origin[1], 0.0, 0.105, -0.02),
            ],
        };
        let knee=|i:usize,side:f64| {
            let hint=slope_b.u.add(tumble_b.r.mul(side*0.4)).lerp(foot_b[i].f,gather);
            solve_ik(hip[i],ankle_tgt[i],l_thigh,l_shin,hint)
        };
        let (k0,a0)=knee(0,-1.);
        let (k1,a1)=knee(1,1.);

        let shoulder = [
            torso_b.map(shoulder_c, -0.205, -0.02, 0.0),
            torso_b.map(shoulder_c, 0.205, -0.02, 0.0),
        ];
        let hand_tgt = [
            tumble_b.map(feet, -0.58, 0.12, 0.42).lerp(torso_b.map(shoulder_c,-0.42,-0.24,0.25),lift),
            tumble_b.map(feet, 0.54, 0.14, 0.56).lerp(torso_b.map(shoulder_c,0.42,-0.24,0.25),lift),
        ];
        let (e0, h0) = solve_ik(shoulder[0], hand_tgt[0], l_uarm, l_farm, slope_b.u.sub(tumble_b.r));
        let (e1, h1) = solve_ik(shoulder[1], hand_tgt[1], l_uarm, l_farm, slope_b.u.add(tumble_b.r));
        let hand_b = [
            Basis::from_u_hint_f(slope_b.u, h0.sub(e0)),
            Basis::from_u_hint_f(slope_b.u, h1.sub(e1)),
        ];
        let pole_tip = [
            tumble_b.map(h0, -0.78, -0.07, -0.62),
            tumble_b.map(h1, 0.82, -0.08, -0.45),
        ];

        return Pose {
            slope_b,
            horiz_b,
            pelvis_pos,
            pelvis_b,
            torso_b,
            shoulder_c,
            neck_pos,
            head_pos,
            head_b,
            hip,
            knee: [k0, k1],
            ankle: [a0, a1],
            foot_b,
            shoulder,
            elbow: [e0, e1],
            hand: [h0, h1],
            hand_b,
            pole_tip,
            ski_origin,
            ski_b,
            board_origin,
            board_b,
            stance_sign,
            brake_pull,
            indy:Default::default(),
            nose:0.,
        };
    }

    // Unweight through the crossover. The knees extend as the pelvis
    // passes between the feet, then shorten on the new inside leg.
    let on_blades=if r.sport==Sport::Wing {0.}else{(1.-air)*spd_t};
    let exchange=recovery.abs()*(1.-hip_load.abs())*on_blades;
    let pump=0.005*(time*2.4).sin()*(1.-spd_t)+0.054*exchange
        -0.042*recovery.abs()*(spd_t-on_blades);
    // The measured reaction already carries the uphill component on a
    // traverse. Gradually remove that component from the upright reference.
    let vertical=world_up.sub(slope_right.mul(world_up.dot(slope_right)*on_blades));
    let upright=vertical.mul(0.52).add(slope_n.mul(0.48)).norm();
    let body_ref=Basis::from_u_hint_f(upright,slope_fwd).blend(horiz_b,air);

    match r.sport {
        Sport::Ski | Sport::Wing => {
            let is_wing = matches!(r.sport, Sport::Wing);
            let brace_side=if is_wing {motion.brace[0].clamp(-1.,1.)}else{0.};
            let tension=if is_wing {smooth01(wing,0.05,0.75)}else{0.};
            // As the sail drops aft the legs pendulum forward. On refill
            // let them trail again, with both boots locked to the skis.
            let swing=motion.luff.swing;
            let surge=motion.luff.surge;
            let fold=motion.luff.depth();
            let slip=motion.luff.fold[1]-motion.luff.fold[0];
            let wire=motion.wire;
            let balance=(edge/0.65).clamp(-1.,1.);

            // Orient the rigid equipment first. The ankle targets and both
            // leg solves then follow the same bindings throughout the arc.
            let width=ski_spacing(spd_t,edge_abs);
            let lead=r.edge.clamp(-1.,1.)*(0.06+0.06*spd_t+0.05*reverse)*(1.-slide.on);
            let bank=edge::bank(r.sport,edge,spd_t);
            let sole=edge::sole(r.sport,bank);
            let (on_snow,shift)=slide.contact(slope_b.rot_f(bank),slope_n,&edge::SKI);
            let hold=ski_grab::Hold::new(if is_wing {0.}else{grab},end,horiz_b,
                !is_wing && motion.switch_entry,air*motion.reach);
            let free=hold.axis.rot_u(edge*0.24).rot_f(edge*0.28);
            // Reach down together for a landing or the cable. Under load
            // the inside knee leads, with a little toe-out for clearance.
            let room=smooth01(air,0.22,0.9)*(1.-wire);
            let knee=motion.hang.lead*room;
            let across=motion.hang.across*room;
            let ahead=motion.hang.ahead*room;
            let mut ski_b=[-1.,1.].map(|side|{
                let boot=horiz_b.rot_u(across*0.48+side*0.048*knee.abs())
                    .rot_f(edge*0.24+side*0.072*knee)
                    .rot_r(-0.30-0.24*swing+0.11*surge-0.088*side*knee-0.50*ahead);
                on_snow.blend(hold.blade(free,side).blend(boot,tension),air)
            });
            let mut ski_origin=[-1.,1.].map(|side|{
                let down=slope_b.map(feet,side*width+sole.across,sole.up,side*lead).add(shift);
                let free=hold.boot(feet,side);
                let hanging=horiz_b.map(feet,side*(0.145+0.035*fold)+across,
                    0.05+0.14*fold+0.044*side*slip+0.046*knee.abs()+0.056*side*knee,
                    0.22+0.16*swing-0.09*surge+0.036*side*slip+0.095*side*knee+ahead);
                down.lerp(free.lerp(hanging,tension),air)
            });
            if wire>0. {
                // Put one base on the crown of the wire, in its tangent
                // frame. Keep the opposite ski outboard and clear of it.
                let support=usize::from(second);
                let other=1-support;
                let side=stance_sign;
                let rail=Basis::from_u_hint_f(P(0.,1.,-motion.rail.y),P(motion.rail.x,motion.rail.y,1.));
                ski_b[support]=ski_b[support].blend(rail,wire);
                ski_origin[support]=ski_origin[support].lerp(rail.map(feet,0.,0.029,0.),wire);
                let raised=rail.map(feet,side*0.32-0.09*balance,0.22+0.06*balance.abs()+0.08*motion.saddle,-0.18);
                ski_origin[other]=ski_origin[other].lerp(raised,wire);
                ski_b[other]=ski_b[other].blend(rail.rot_u(side*0.22).rot_r(-0.24).rot_f(-0.28*balance),wire);
            }

            if let Some(c)=motion.guest {guest::blades(c,slope_b,&mut ski_b,&mut ski_origin);}
            let foot_b = ski_b;
            let ankle_tgt = [
                ski_b[0].map(ski_origin[0], 0.0, 0.105, -0.02),
                ski_b[1].map(ski_origin[1], 0.0, 0.105, -0.02),
            ];

            let (down,hips,chest)={
                let wing_lift = if is_wing { wing * 0.06 } else { 0.0 };
                let lean = hip_load * (0.26 + 0.40 * spd_t);
                let flex=edge_abs+on_blades*(hip_load.abs()-edge_abs);
                let hip_h=0.84-0.11*spd_t-0.09*flex+wing_lift+pump-0.20*absorb;
                let hip_lat = hip_h * lean.sin() * 0.90;
                let hip_up = hip_h * lean.cos() + 0.04;
                let hip_fwd = 0.03 + 0.06 * spd_t - wing_lift * 0.5 - 0.13*reverse;
                let p_pos=body_ref.map(feet,hip_lat,hip_up,hip_fwd+0.043*exchange*travel)
                    .add(slope_n.mul(sole.up-0.012));
                let pb = body_ref
                    .rot_f(lean*(0.76+0.18*on_blades))
                    .rot_r(0.20 + 0.24 * spd_t + 0.08 * edge_abs - wing_lift * 1.4)
                    .rot_u(-0.10 * edge);
                let tb = slide.lean(body_ref,false)
                    .rot_f(chest_load*(0.078+0.12*spd_t))
                    .rot_r(0.32 + 0.34 * spd_t + 0.08 * edge_abs - wing_lift * 2.2 + 0.24*absorb)
                    .rot_u(-0.18*chest_load-0.16*recovery);
                (p_pos,pb,tb)
            };
            let (mut pelvis_pos,mut pelvis_b,mut torso_b)=(down,hips,chest);
            if air>0. {
                let bank=edge*0.22;
                let (up,pb,tb)=hold.body(feet,bank);
                let sway=hip_load*0.30+motion.sail[0]*0.48+0.18*slip;
                let seat=horiz_b.map(feet,sway*0.18,0.78+pump*0.4-0.065*fold,-0.10+0.055*swing);
                let hung=horiz_b.rot_f(sway).rot_r(-0.18-0.11*swing+0.065*surge);
                let back=hung.rot_r(-0.04+0.30*motion.sail[1]-0.10*swing+0.11*surge).rot_f(0.18*(chest_load-hip_load));
                pelvis_pos=down.lerp(up.lerp(seat,tension),air);
                pelvis_b=hips.blend(pb.blend(hung.rot_u(-0.095*knee),tension),air);
                torso_b=chest.blend(tb.blend(back,tension),air);
            }
            if wire>0. {
                // The hips move over the support foot while the chest and
                // arms counter the roll. Absorb a saddle through the knee.
                let load=motion.saddle;
                let lateral=0.13*balance+0.032*stance_sign+0.042*motion.correcting;
                let crouch=body_ref.map(feet,lateral,0.76-0.09*balance.abs()-0.19*load,-0.04-0.05*load);
                pelvis_pos=pelvis_pos.lerp(crouch,wire);
                let hips=body_ref.rot_f(0.27*balance).rot_r(0.22+0.12*load).rot_u(0.26*stance_sign);
                let chest=body_ref.rot_f(-0.30*balance-0.10*motion.correcting)
                    .rot_r(0.32+0.23*load).rot_u(-0.22*stance_sign-0.14*balance);
                pelvis_b=pelvis_b.blend(hips,wire);
                torso_b=torso_b.blend(chest,wire);
            }
            if is_wing && brace>0. {
                // Yield through the bindings and turn the sternum away from
                // the struck side. The small lateral retreat keeps the near
                // shoulder clear while the legs absorb the brush.
                pelvis_pos=pelvis_pos
                    .add(body_ref.r.mul(-0.045*brace_side))
                    .add(body_ref.u.mul(-0.11*brace));
                pelvis_b=pelvis_b.rot_r(0.13*brace).rot_f(-0.08*brace_side);
                torso_b=torso_b.rot_r(0.19*brace).rot_f(-0.25*brace_side)
                    .rot_u(0.12*brace_side);
            }

            if drive!=0. {
                // Move back over the toes or heels while yielding into the
                // landing. Solve the knees again from the fixed bindings.
                pelvis_pos=body_ref.map(pelvis_pos,0.,-0.060*drive.abs(),0.072*rock);
                torso_b=torso_b.rot_r(0.16*rock);
            }

            // Open the uphill hip and bring the downhill shoulder round.
            // Keep the chest upright so the neck need not undo a racing tuck.
            let twist=stance_sign*reverse;
            let pelvis_b=pelvis_b.rot_r(-0.20*reverse).rot_u(0.43*twist+0.35*coil);
            let torso_b=torso_b.rot_r(-reverse*guns_core::math::lerp(0.21+0.29*spd_t+0.19*absorb,0.22,air*(1.-tension)))
                .rot_u(1.28*twist+coil);
            let pelvis_pos=slide.seat(pelvis_pos,feet,slope_b,false);
            let (pelvis_pos,pelvis_b,torso_b)=stop.body(slope_b,ankle_tgt,(pelvis_pos,pelvis_b,torso_b));
            let [look,wave,sweep_hand]=motion.wave;
            // Rise out of the tuck before lifting the far glove. Sweep
            // in the plane of the skis so the forearm clears the helmet.
            let torso_b=torso_b.rot_r(-0.203*wave.abs()).rot_u(0.51*wave).rot_f(0.05*wave);
            let (torso_b,pelvis_pos)=if let Some(c)=motion.guest {
                let shift=0.11*c.alarm;
                (guest::chest(c,torso_b),body_ref.map(pelvis_pos,0.46*shift,-shift-0.04*c.nerves,-shift))
            }else{(torso_b,pelvis_pos)};
            let seated=sit_back(pelvis_pos,pelvis_b,ankle_tgt,foot_b,slope_b.vec(0.,0.045,-1.));
            // Guests have their own wedge, raised heel and startled
            // landing. Their hips follow the wedge before the ski turns.
            let adjust=if motion.guest.is_some() {0.}else{(1.-slide.on)*(1.-stop.amount)*(1.-wire)*(1.-tension)*(1.-grab)};
            let pelvis_pos=planted(pelvis_pos.lerp(seated,adjust).add(slope_b.r.mul(0.038*wave)),pelvis_b,ankle_tgt,l_thigh+l_shin);
            let shoulder_c = torso_b.map(pelvis_pos, 0.0, 0.49, 0.01);
            let neck_pos = torso_b.map(shoulder_c, 0.0, 0.06, 0.01);
            let head_pitch=guns_core::math::lerp(-0.26-0.18*spd_t,0.14,air*tension);
            let yaw=1.28*twist+coil;
            let eye=edge*0.22*(1.-switch)+2.52*stance_sign*switch+turn.gaze;
            let head_b = body_ref
                .rot_u(stop.look(eye.clamp(yaw-1.28,yaw+1.28))+1.12*look)
                .rot_f(edge * 0.07)
                .rot_r((0.06 + head_pitch * 0.15).clamp(-0.18, 0.22));
            let head_b=if let Some(c)=motion.guest {
                head_b.rot_u(c.side*0.88*c.glance-0.26*c.alarm)
                    .rot_r(0.27*c.alarm+0.09*c.answer*c.beat)
            }else if is_wing && brace>0. {
                // Keep the gaze on the exit line while the shoulders recoil.
                head_b.rot_u(-0.10*brace_side).rot_r(0.07*brace)
            }else{head_b};
            let head_pos = head_b.map(neck_pos, 0.0, 0.135, 0.02);

            let hip = [
                pelvis_b.map(pelvis_pos, -0.105, -0.02, 0.0),
                pelvis_b.map(pelvis_pos, 0.105, -0.02, 0.0),
            ];
            let knee_pole_0=hold.knee(ski_b[0],slope_b,edge,-1.);
            let knee_pole_1=hold.knee(ski_b[1],slope_b,edge,1.);
            let (k0, a0) = solve_ik(hip[0], ankle_tgt[0], l_thigh, l_shin, knee_pole_0);
            let (k1, a1) = solve_ik(hip[1], ankle_tgt[1], l_thigh, l_shin, knee_pole_1);

            let shoulder = [
                torso_b.map(shoulder_c, -0.205, -0.02, 0.0),
                torso_b.map(shoulder_c, 0.205, -0.02, 0.0),
            ];

            let mut hand_tgt:[P;2]={
                let swing=(time*3.1).cos()*0.012*(1.-spd_t);
                std::array::from_fn(|i|{
                    let sign=if i==0 {-1.}else{1.};
                    let arms=torso_b.rot_u(sweep);
                    let down=arms.map(shoulder_c,
                        sign*(0.31-0.055*spd_t-0.085*tuck),
                        -0.25+0.05*spd_t+sign*(0.05*edge-swing)-0.08*load,
                        0.32+0.07*spd_t+sign*(0.04*edge-0.10*chest_load*on_blades)-0.54*press-0.26*load);
                    let free=arms.map(shoulder_c,sign*0.45,-0.08-sign*0.08*edge,0.26);
                    let target=if end==0. {hold.double_grip(ski_b[i],ski_origin[i],sign)}
                        else if sign== -end {ski_b[i].map(ski_origin[i],sign*0.04,0.045,0.82)}
                        else {horiz_b.map(shoulder_c,sign*0.68,0.12,-0.32)};
                    let grip=down.lerp(free,air).lerp(target,grab);
                    if !is_wing {return grip}
                    let roll=0.26*balance+0.14*motion.correcting;
                    let reach=0.62+0.05*sign*stance_sign;
                    let wide=body_ref.map(shoulder_c,sign*reach,0.03-sign*roll-0.16*motion.saddle,
                        0.1+sign*stance_sign*0.19+0.12*motion.saddle);
                    let toggle=torso_b.map(shoulder_c,sign*0.37+motion.sail[0]*0.36,
                        0.20-0.34*brake_pull[i]+0.046*surge,0.16+0.11*surge);
                    grip.lerp(wide,wire).lerp(toggle,smooth01(wing,0.05,0.65))
                })
            };

            if let Some(c)=motion.guest {guest::hands(c,&mut hand_tgt,shoulder,slope_b);}
            if is_wing && brace_side!=0. {
                let side=brace_side.signum();
                let near=usize::from(side>0.);
                let guard=torso_b.map(shoulder_c,side*0.12,0.03,0.24);
                hand_tgt[near]=hand_tgt[near].lerp(guard,0.72*brace_side.abs());
            }

            if motion.salute>0. {
                for (i,hand) in hand_tgt.iter_mut().enumerate() {
                    let side=if i==0 {-1.}else{1.};
                    let fist=horiz_b.map(shoulder[i],side*0.21,0.45,0.10);
                    *hand=hand.lerp(fist,motion.salute);
                }
            }
            if wave!=0. {
                for (i,hand) in hand_tgt.iter_mut().enumerate() {
                    let side=if i==0 {-1.}else{1.};
                    let goal=if side*wave>0. {
                        horiz_b.map(shoulder[i],side*(0.252+0.179*sweep_hand),0.505-0.05*sweep_hand*sweep_hand,0.185)
                    }else{
                        torso_b.map(shoulder[i],side*0.16,-0.385,0.20)
                    };
                    *hand=hand.lerp(goal,wave.abs());
                }
            }
            // A twisted chest turns both grips towards one ski. Open
            // the arms along the stance to keep each basket outboard.
            if reverse>0. {
                for (i,target) in hand_tgt.iter_mut().enumerate() {
                    let side=if i==0 {-1.}else{1.};
                    let balance=body_ref.rot_u(sweep).map(shoulder_c,side*0.36,-0.25+side*0.07*edge,-side*stance_sign*0.38);
                    *target=target.lerp(balance,reverse);
                }
            }
            if spread!=0. {
                for (i,target) in hand_tgt.iter_mut().enumerate() {
                    let side=if i==0 {-1.}else{1.};
                    *target=body_ref.map(*target,side*0.21*spread.abs(),0.22*spread.abs(),-0.14*swing_out);
                }
            }
            slide.arms(&mut hand_tgt,shoulder,slope_b,None);
            stop.arms(&mut hand_tgt,shoulder,slope_b,torso_b);
            let mut contact=[None;2];
            if let Some(plant)=motion.plant && slide.on==0. && stop.amount==0. {
                for i in 0..2 {
                    let Some((p,weight))=plant.at(i) else{continue};
                    let tip=P(p.x,p.y,p.z);
                    let w=weight*(1.-air)*(1.-reverse)*(1.-motion.salute);
                    if matches!(plant,super::traverse::Plant::Touch{..}) {
                        let side=if i==0 {-1.}else{1.};
                        hand_tgt[i]=slope_b.map(hand_tgt[i],side*0.042*w,-0.022*w,0.078*w);
                    }
                    let (grip,w)=poles::plant(shoulder[i],tip,hand_tgt[i],w);
                    hand_tgt[i]=hand_tgt[i].lerp(grip,w);
                    contact[i]=Some((tip,w));
                }
            }
            let ep0 = torso_b.vec(-0.55, -0.35, -0.85);
            let ep1 = torso_b.vec(0.55, -0.35, -0.85);
            let (e0, h0) = solve_ik(shoulder[0], hand_tgt[0], l_uarm, l_farm, ep0);
            let (e1, h1) = solve_ik(shoulder[1], hand_tgt[1], l_uarm, l_farm, ep1);

            let hand_b = [
                Basis::from_u_hint_f(torso_b.u, h0.sub(e0)),
                Basis::from_u_hint_f(torso_b.u, h1.sub(e1)),
            ];
            let mut pole_tip = [
                body_ref.map(h0, -0.16 - 0.06 * spd_t, -0.78 + 0.20 * spd_t, -0.72 - 0.16 * spd_t),
                body_ref.map(h1, 0.16 + 0.06 * spd_t, -0.78 + 0.20 * spd_t, -0.72 - 0.16 * spd_t),
            ];

            // Swing the baskets outside the legs, then trail them uphill.
            for (i,tip) in pole_tip.iter_mut().enumerate() {
                let side=if i==0 {-1.}else{1.};
                let hand=[h0,h1][i];
                let trail=body_ref.rot_u(-side*PI*switch);
                let free=trail.map(hand,0.,-0.58,-0.88).add(body_ref.r.mul(side*0.26));
                *tip=tip.lerp(free,smooth01(switch,0.,0.24));
                *tip=tip.lerp(slope_b.map(hand,side*0.32,-0.46,-0.88*travel),slide.on);
                *tip=stop.basket(*tip,hand,slope_b,side);
            }
            for (i,tip) in pole_tip.iter_mut().enumerate() {
                let hand=[h0,h1][i];
                // Move the support plane to the measured contact as we
                // load the pole, including on the crest of a roll.
                let mut support=feet;
                if let Some((anchor,w))=contact[i] {
                    *tip=tip.lerp(anchor,w);
                    support=feet.lerp(anchor,w);
                }
                *tip=poles::trail(hand,*tip,support,slope_n);
            }
            Pose {
                slope_b,
                horiz_b,
                pelvis_pos,
                pelvis_b,
                torso_b,
                shoulder_c,
                neck_pos,
                head_pos,
                head_b,
                hip,
                knee: [k0, k1],
                ankle: [a0, a1],
                foot_b,
                shoulder,
                elbow: [e0, e1],
                hand: [h0, h1],
                hand_b,
                pole_tip,
                ski_origin,
                ski_b,
                board_origin: feet,
                board_b: slope_b,
                stance_sign,
                brake_pull,
                indy:Default::default(),
            nose:0.,
            }
        }
        Sport::Board => {
            let cant=motion.cant*travel*(1.-slide.on)*(1.-stop.amount);
            let toeside=(edge+0.48*on_blades*(hip_load-edge)+cant*(1.-air))*stance_sign;
            let bank=edge::rolled(r.sport,edge,spd_t,hip_load)+cant;
            let sole=edge::sole(r.sport,bank);
            let (down,shift)=slide.contact(slope_b.rot_f(bank),slope_n,&edge::BOARD);
            let board_origin=slope_b.map(feet,sole.across,sole.up,0.).add(shift)
                .lerp(horiz_b.map(feet,0.,0.16,0.),air)
                .add(world_up.mul(0.23*if motion.indy_fold.is_some() {grab}else{grab*air}));
            let tweak_yaw=stance_sign*(0.18+0.16*edge_abs);
            let tilted=horiz_b.rot_u(tweak_yaw).rot_f(edge*0.36);
            let up=tilted.rot_r(-0.18+(0.18*end.abs()-0.58*end)*grab);
            let board_b=down.blend(up,air);

            // Regular (stance_sign > 0): Left foot (0) forward, Right foot (1) back.
            // Goofy   (stance_sign < 0): Right foot (1) forward, Left foot (0) back.
            let front_idx = if stance_sign > 0.0 { 0usize } else { 1usize };
            let back_idx = 1 - front_idx;
            let front_yaw = stance_sign * (PI * 0.5 - 0.26);
            let back_yaw = stance_sign * (PI * 0.5 + 0.15);

            let mut foot_b = [board_b; 2];
            foot_b[front_idx] = board_b.rot_u(front_yaw);
            foot_b[back_idx] = board_b.rot_u(back_yaw);

            let mut ankle_tgt = [feet; 2];
            ankle_tgt[front_idx] = board_b.map(board_origin, 0.0, 0.105, 0.265);
            ankle_tgt[back_idx] = board_b.map(board_origin, 0.0, 0.105, -0.265);

            let mut step=0.;
            if let Some(stride)=motion.skate && slide.on==0. && stop.amount==0. {
                let weight=(1.-air)*(1.-reverse)*(1.-smooth01(edge_abs,0.18,0.53));
                (ankle_tgt[back_idx],foot_b[back_idx],step)=skate::push(
                    stride,second,weight,ankle_tgt[back_idx],foot_b[back_idx],slope_b);
            }
            let mix=|down,up|guns_core::math::lerp(down,up,air);
            let lean=mix(hip_load,edge)*(0.30+0.38*spd_t)+0.53*cant*(1.-air);
            let heel_drop=(-toeside).max(0.)*0.025;
            let flex=edge_abs+on_blades*(hip_load.abs()-edge_abs);
            let hip_h=0.80-0.08*spd_t-0.10*flex-heel_drop+pump-0.20*absorb;
            // Give the raised boot room to fold under the seat. As the
            // rider pulls one end up, sit back across the heel edge.
            let lift=end.abs()*grab;
            // Ease into the tuck after the catch. As the gaze turns
            // downhill again, raise the lead shoulder to spot the snow.
            let set=smooth01(f64::from(motion.held.unwrap_or(0)),21.,68.);
            let check=set*(turn.stance-0.42);
            let gather=if motion.indy_fold.is_some() {grab*(1.-set+1.45*check.abs())}else{0.};
            let hip_lat=mix(hip_h*lean.sin()*0.92,edge*(0.18-0.13*lift)-stance_sign*(0.11*grab+0.08*lift));
            let hip_up=mix(hip_h*lean.cos()+0.04,0.78-0.12*grab+0.10*lift)-0.065*drive.abs();
            let pelvis_pos = body_ref.map(feet, hip_lat+stance_sign*0.09*step, hip_up,
                0.01+(0.05+0.10*end-0.065*end.max(0.))*grab+0.11*step+0.058*exchange*travel+0.084*rock)
                .add(slope_n.mul((sole.up-0.011)*(1.-air)));

            let pelvis_b = body_ref
                .rot_f(lean * 0.65)
                .rot_u(stance_sign * (1.24+0.54*reverse-0.43*step)+0.35*coil)
                .rot_r(0.14 + 0.14 * (-toeside).max(0.0) - 0.08 * toeside.max(0.0));
            // Open the uphill shoulder as the heels take the load. The hips
            // stay across the board while the chest and hands lead the arc.
            let planted_turn=(1.-air)*(1.-slide.on)*(1.-step)*(1.-stop.amount);
            let pressure= -stance_sign*(0.70*chest_load+0.30*arm_load*travel);
            let heel=planted_turn*smooth01(pressure,-0.11,0.69)*smooth01(spd_t,0.03,0.48);
            // Let the hips turn the board while the chest stays open
            // to the landing. Leave space between the chin and the tip.
            let nose=end.max(0.)*grab;
            let yaw=stance_sign*(1.02+0.23*grab-0.29*nose+1.08*reverse-0.42*step-0.12*travel*heel)-edge*0.12+coil;
            let chest=if rock==0. {body_ref}else{body_ref.rot_r(0.21*rock)};
            let torso_b = slide.lean(chest,true)
                .rot_f(mix(chest_load*(0.102+0.1292*spd_t),lean*0.34))
                .rot_u(yaw)
                .rot_r(0.18+0.16*pressure.max(0.)*planted_turn+0.08*spd_t+0.17*heel+(0.78-0.38*end.abs())*grab-0.125*gather+0.24*absorb)
                .rot_f(stance_sign*((0.58*(1.-end.abs())-end*0.87)*grab+0.43*nose));

            let pelvis_pos=slide.seat(pelvis_pos,feet,slope_b,true);
            let (pelvis_pos,pelvis_b,torso_b)=stop.body(slope_b,ankle_tgt,(pelvis_pos,pelvis_b,torso_b));
            // The heel drops as the board rolls. Keep the seat from
            // following the tipped deck down into the slope as well.
            let rise=(0.28*(-bank*stance_sign).max(0.)+0.18*heel)*(1.-absorb.max(0.));
            let back=board_b.vec(-stance_sign,0.09+0.32*edge_abs+rise,0.);
            let seated=sit_back(pelvis_pos,pelvis_b,ankle_tgt,foot_b,back);
            let pelvis_pos=planted(pelvis_pos.lerp(seated,planted_turn),pelvis_b,ankle_tgt,l_thigh+l_shin);
            let shoulder_c = torso_b.map(pelvis_pos, 0.0, 0.49, 0.01);
            let neck_pos = torso_b.map(shoulder_c, 0.0, 0.06, 0.01);
            // The feet already turned through a half turn. Look into
            // the carve in travel space, fading the steering cue as
            // the board passes through broadside in an airborne spin.
            let eye=stance_sign*PI*switch+edge*travel*0.20+turn.gaze;
            let head_b = body_ref.rot_u(stop.look(eye.clamp(yaw-1.3,yaw+1.3))).rot_f(edge * 0.08).rot_r(0.04);
            let head_pos = head_b.map(neck_pos, 0.0, 0.135, 0.02);

            let hip = [
                pelvis_b.map(pelvis_pos, -0.105, -0.02, 0.0),
                pelvis_b.map(pelvis_pos, 0.105, -0.02, 0.0),
            ];
            // Flex into the spread of the bindings. Relax the knees
            // when tucking for a grab or pushing off with one foot.
            let apart=0.11*planted_turn+0.10*heel;
            let (k0,a0)=solve_ik(hip[0],ankle_tgt[0],l_thigh,l_shin,foot_b[0].vec(-apart,1.35*grab,1.));
            let (k1,a1)=solve_ik(hip[1],ankle_tgt[1],l_thigh,l_shin,foot_b[1].vec( apart,1.35*grab,1.));

            // In a half turn the leading arm becomes the trailing arm.
            // Keep the sockets on the chest, but swing the hands in the
            // frame of the deck so bending at the waist can't lift an elbow.
            let shoulder = [
                torso_b.map(shoulder_c, -0.205, -0.02, 0.0),
                torso_b.map(shoulder_c, 0.205, -0.02, 0.0),
            ];
            let arms=body_ref.rot_u(0.70*coil+sweep);
            let open=(0.63*spd_t+0.57*hip_load.abs()+0.64*air+0.31*load+0.34*step).min(1.);
            let mut hand_tgt=[1.,-1.].map(|side|{
                let nose=side*stance_sign;
                let lead=nose*travel;
                let fan=0.5*(1.-lead);
                let trail=fan*(0.10+0.24*open+0.09*toeside);
                let across=0.18+0.04*absorb-trail+0.065*toeside*lead-0.30*nose*step;
                let high=0.090*toeside*lead+nose*(0.12*recovery*stance_sign-0.105*press-0.110*load)
                    +0.074*fan*open;
                // Reach along the arc with the leading hand. Drop the
                // other behind the hip, following the shoulders rather
                // than snapping across as soon as the new edge bites.
                let across=across+(0.12+0.129*lead-across)*heel;
                let high=high+(0.139*lead+0.013)*heel;
                let reach=0.322+0.256*open+0.067*step-0.04*tuck+(0.033+0.034*lead)*heel;
                arms.map(shoulder_c,stance_sign*across,-0.462+0.187*open+0.06*absorb+high,
                    nose*(reach+0.046*fan*open))
            });
            // Spread the arms along the deck, lifting the one over the
            // end that touched first. A switch landing swaps the high hand.
            if spread!=0. {
                for (i,hand) in hand_tgt.iter_mut().enumerate() {
                    let lead=if i==front_idx {1.}else{-1.};
                    *hand=body_ref.map(*hand,0.,0.21*spread.abs()-0.18*lead*swing_out,lead*0.11*spread.abs());
                }
            }
            slide.arms(&mut hand_tgt,shoulder,slope_b,Some(stance_sign));
            stop.arms(&mut hand_tgt,shoulder,slope_b,torso_b);
            let leading=body_ref.map(shoulder_c,-stance_sign*0.14,0.20,0.44);
            let hook=hook.min(grab);
            let indy=indy::Hold::new(hook,motion);
            let trailing=indy.target(board_b,board_origin,stance_sign);
            let (leading,trailing)=match motion.grip {
                Grip::Standard=>{
                    // Reach away from the loaded hip with the free arm.
                    // Leave daylight between the elbow and the jacket.
                    // Catch with the arm high, settle into the tuck and
                    // spread it again as the shoulders check the turn.
                    let counter=body_ref.map(shoulder[front_idx],
                        -stance_sign*0.12-0.24*turn.arms,0.156-0.134*set+0.21*check,0.486+0.09*set);
                    (counter,trailing)
                }
                Grip::Front=>{
                    // Meet the rising tip instead of chasing it down
                    // toward the boots and doubling back past the knee.
                    let raised=glove::nose_grip(tilted.rot_r(-0.58),horiz_b.map(feet,0.,0.39,0.));
                    let tip=glove::nose_grip(board_b,board_origin);
                    let aim=raised.lerp(tip,smooth01(grab,0.60,1.));
                    let counter=body_ref.map(shoulder[back_idx],
                        stance_sign*(0.14+0.11*set),0.060-0.16*set,-0.45+0.048*set);
                    (aim,counter)
                }
                Grip::Back=>(leading,board_b.map(board_origin,0.,0.065,-0.765)),
            };
            hand_tgt[front_idx]=hand_tgt[front_idx].lerp(leading,grab);
            // One interpolation, so the glove never races ahead of the elbow.
            let reach=if matches!(motion.grip,Grip::Standard) {(hook/0.95).min(1.)}else{hook};
            hand_tgt[back_idx]=hand_tgt[back_idx].lerp(trailing,reach);

            let free=(1.-slide.on)*(1.-stop.amount);
            let joints=[0,1].map(|i|{
                let side=if i==0 {-1.}else{1.};
                let lead= -side*stance_sign*travel;
                let roll=lead*toeside+0.6*side*recovery;
                let nose=if i==front_idx && matches!(motion.grip,Grip::Front) {grab}else{0.};
                let arm=balance::Arm{chest:torso_b,up:body_ref.u,side,open,roll,lead,nose};
                let hold=if (i==front_idx)==matches!(motion.grip,Grip::Front) {grab}else{0.};
                let joint=arm.swing(shoulder[i],hand_tgt[i],hip[i],[k0,k1][i],free*(1.-grab),hold);
                if i==back_idx {indy.reach(joint,board_b,stance_sign)}else{joint}
            });
            let [(s0,e0,h0,b0),(s1,e1,h1,b1)]=joints;
            let shoulder=[s0,s1];
            let hand_b=[b0,b1];

            Pose {
                slope_b,
                horiz_b,
                pelvis_pos,
                pelvis_b,
                torso_b,
                shoulder_c,
                neck_pos,
                head_pos,
                head_b,
                hip,
                knee: [k0, k1],
                ankle: [a0, a1],
                foot_b,
                shoulder,
                elbow: [e0, e1],
                hand: [h0, h1],
                hand_b,
                indy,
                nose:0.,
                pole_tip: [h0, h1],
                ski_origin: [feet, feet],
                ski_b: [slope_b, slope_b],
                board_origin,
                board_b,
                stance_sign,
                brake_pull,
            }
        }
    }
}

fn draw_torso_and_hood(m: &mut Mesh, p: &Pose, pal: &Palette, pack:Option<&load::Fit>) {
    // The snow skirt stays on the pelvis, the shoulder yoke on the spine.
    // Blend at the waist so turning to look across the board doesn't twist
    // the front zip through the seat.
    let [gait,hem,lower,waist]=tailor::skirt(p);
    let mid=tailor::body_row(p,4);
    let [shoulder,yoke]=tailor::yoke(p);
    let top=tailor::body_row(p,7);
    surface::fitted(m,[&gait,&hem,&lower,&waist,&mid,&shoulder,&yoke,&top],
        [0.,0.034,0.20,0.37,0.60,0.87,0.95,1.],|band,i|(Fabric::Jacket,match (band,i) {
        (_,2)|(4,0|4|5|9)=>pal.jacket_accent,
        (0,_)=>tint(pal.jacket_side,0.74),
        (1..=3,0|4|5|9)=>pal.jacket_side,
        (1,_)=>tint(pal.jacket_main,0.93),
        (2|3,_)=>pal.jacket_main,
        _=>pal.jacket_yoke,
    }));
    cap_ring(m,&top,pal.jacket_yoke);

    hood::draw(m,p,pal,pack);
}

fn draw_head_helmet_goggles(m: &mut Mesh, p: &Pose, pal: &Palette) {
    let hb = p.head_b;
    let seal=goggles::draw(m,p,pal);
    portrait::draw(m,p,pal,&seal);

    // Rounded crown with a low brim at the nape. Keep the strap and the
    // visor on their original anchors, including when looking uphill.
    let dome=|h,z,w,d,k|make_ring::<14>(hb.map(p.head_pos,0.,h,z),hb.r,hb.f,w,d,k);
    let mut brim=dome(-0.021,-0.016,0.118,0.131,-0.08);
    for v in &mut brim {
        let rear=-v.sub(p.head_pos).dot(hb.f);
        *v=v.sub(hb.u.mul(0.027*smooth01(rear,0.,0.151)));
    }
    // Turn the liner in under the rim. Close the opening above the nape
    // when the passenger tucks the chin to look down the slope.
    let liner=brim.map(|v|v.lerp(p.head_pos,0.26).sub(hb.u.mul(0.008)));
    surface::sew(m,&[&liner,&brim],false,|_,_|pal.goggle_frame);
    cap_ring(m,&liner,pal.gaiter);
    let band=dome(0.035,-0.008,0.126,0.145,-0.02);
    let shell=dome(0.092,-0.005,0.114,0.134,0.);
    let crown=dome(0.134,-0.008,0.076,0.092,0.);
    let peak=dome(0.152,-0.010,0.032,0.040,0.);
    surface::sew(m,&[&brim,&band,&shell,&crown,&peak],true,|row,i|match i {
        3|10=>pal.helmet_stripe,
        _ if row==0=>tint(pal.helmet_main,0.68),
        _=>pal.helmet_main,
    });
    // Continue the shell's normals across the highlight at the summit.
    let cap=surface::station(&[&crown,&peak],1);
    let top=(hb.map(p.head_pos,0.,0.155,-0.010).v(),hb.u.v());
    for i in 0..cap.len() {
        m.outerwear([cap[i],top,cap[(i+1)%cap.len()]],pal.helmet_stripe,true);
    }

    // Each soft ear cup seats under the shell and rolls inward around
    // the jaw. A smaller inset pad covers the ear on the outside.
    for side in [-1.,1.] {
        let pad=|x,y,z,w,d|{
            let c=hb.map(p.head_pos,side*x,y,z);
            let mut row=make_ring::<8>(c,hb.f,hb.u,w,d,0.);
            for pt in &mut row {
                let lower=pt.sub(c).dot(hb.u).min(0.);
                *pt=pt.add(hb.r.mul(side*lower*0.45)).sub(hb.f.mul(lower*0.20));
            }
            row
        };
        let inset=pad(0.073,-0.040,-0.010,0.058,0.066);
        let edge=pad(0.122,-0.039,-0.010,0.054,0.061);
        let face=pad(0.129,-0.040,-0.010,0.040,0.045);
        surface::sew(m,&[&inset,&edge,&face],false,|band,_|
            if band==0 {pal.goggle_frame}else{tint(pal.gaiter,1.74)});
        cap_ring(m,&face,pal.gaiter);
    }

    // The exhaust sits flush against the rear of the shell.
    let vent=|x,y,z|hb.map(p.head_pos,x,y,z);
    for side in [-1.,1.] {
        let outer=side*0.048;
        let inner=side*0.009;
        quad(m,vent(inner,0.070,-0.150),vent(outer,0.066,-0.141),
            vent(outer,0.080,-0.138),vent(inner,0.085,-0.144),pal.goggle_frame);
    }
}

fn draw_backpack_and_harness(m:&mut Mesh,p:&Pose,pal:&Palette,is_wing:bool,fit:&load::Fit) {
    let tb=p.torso_b;
    satchel::draw(m,pal,fit.base,fit.axes,fit.tails);
    // Only the back anchors travel with the load. Cross the yoke and
    // the fullest part of the chest before returning to the hip belt.
    for side in [-1.,1.] {
        let path=fit.webbing(p,side);
        let pads:[_;7]=std::array::from_fn(|i|{
            let w=tb.r.mul([0.019,0.021,0.022,0.023,0.026,0.026,0.019][i]);
            let tangent=path[(i+1).min(6)].sub(path[i.saturating_sub(1)]);
            let roll=tangent.cross(tb.r).norm().mul(0.005);
            [path[i].sub(w),path[i].add(roll),path[i].add(w)]
        });
        for ab in pads.windows(2) {
            let [a,c,b]=ab[0];
            let [d,f,e]=ab[1];
            quad(m,a,c,f,d,pal.goggle_frame);
            quad(m,c,b,e,f,tint(pal.goggle_frame,1.18));
        }
        let [rear,flank,front]=fit.belt(p,side);
        let hu=tb.u.mul(0.032);
        quad(m,rear.sub(hu),flank.sub(hu),flank.add(hu),rear.add(hu),pal.pack_main);
        quad(m,flank.sub(hu),front.sub(hu),front.add(hu),flank.add(hu),pal.pack_trim);
    }

    // Speed-flying harness extras: leg-loop webbing, main carabiners, and brake toggles in hands
    if is_wing {
        for si in 0..2 {
            let side = if si == 0 { -1.0 } else { 1.0 };
            let cara = tb.map(p.shoulder_c, side * 0.195, -0.10, 0.095);
            box_basis(m, tb, cara, 0.018, 0.032, 0.016, pal.metal);

            // Leg-loop strap around upper thigh
            let thigh_mid = p.hip[si].lerp(p.knee[si], 0.30);
            let (rx, ry) = ortho_frame(p.knee[si].sub(p.hip[si]), p.pelvis_b.r);
            let l0 = make_ring::<6>(thigh_mid.sub(p.pelvis_b.u.mul(0.025)), rx, ry, 0.102, 0.104, 0.0);
            let l1 = make_ring::<6>(thigh_mid.add(p.pelvis_b.u.mul(0.025)), rx, ry, 0.102, 0.104, 0.0);
            loft_band(m, &l0, &l1, |_| pal.goggle_frame);


        }
    }
}

fn draw_pelvis_and_legs(m: &mut Mesh, p: &Pose, pal: &Palette) {
    // Pelvis / ski pants seat (2 bands x 8 sides)
    let pb = p.pelvis_b;
    let p_top = make_ring::<8>(pb.map(p.pelvis_pos, 0.0, 0.04, 0.0), pb.r, pb.f, 0.178, 0.127, 0.0);
    let p_mid = make_ring::<8>(pb.map(p.pelvis_pos, 0.0, -0.06, -0.008), pb.r, pb.f, 0.187, 0.133, -0.04);
    let p_bot = make_ring::<8>(pb.map(p.pelvis_pos, 0.0, -0.14, 0.0), pb.r, pb.f, 0.145, 0.110, 0.0);
    surface::sew(m,&[&p_top,&p_mid,&p_bot],false,|_,_|pal.pants_main);
    cap_ring(m, &p_bot, pal.pants_patch);

    draw_legs(m,p,pal);
}

fn draw_arms_and_gloves(m:&mut Mesh,p:&Pose,pal:&Palette,ride:Option<(&Rider,Motion)>) {
    for si in 0..2 {
        if let Some((r,motion))=ride && let Some((cam,_))=motion.helmet {
            let v=cam.att.right();
            tailor::shell(m,p,pal,si,P(v.x,v.y,v.z));
            glove::draw(m,p,pal,si,r,motion);
            continue
        }
        let side=if si==0 {-1.}else{1.};
        let curl=ride.map_or(0.30,|(r,motion)|glove::wrap(side*p.stance_sign<0.,r.sport==Sport::Board,motion));
        tailor::arm(m,p,pal,si,curl);
    }
}

// The snowboard baseplate ends 34 mm above the running plane. Keep the
// sole on that plate and use the same ankle height when skating free.
const BOARD_ANKLE:f64=0.105-0.034;
const BOARD_TOE:f64=0.166;

fn draw_boots(m:&mut Mesh,p:&Pose,pal:&Palette,board:bool) {
    equipment::boots(m,p,pal,board);
}

fn draw_skis_and_bindings(m:&mut Mesh,p:&Pose,pal:&Palette) {
    equipment::draw(m,p,pal,false);
}

fn draw_ski_poles(m:&mut Mesh,p:&Pose,pal:&Palette,grips:[P;2]) {
    draw_pole_pair(m,pal,p.torso_b.r,[0,1].map(|i|(grips[i],p.pole_tip[i])));
}

fn draw_pole_pair(m:&mut Mesh,pal:&Palette,right:P,pair:[(P,P);2]) {
    for (hand,target) in pair {
        let tip = poles::rigid(hand,target);
        let axis = tip.sub(hand).norm();
        let (rx, ry) = ortho_frame(axis, right);

        // Grip & pommel
        let g_top = hand.sub(axis.mul(0.065));
        let g_bot = hand.add(axis.mul(0.075));
        let gr0 = make_ring::<4>(g_top, rx, ry, 0.016, 0.016, 0.0);
        let gr1 = make_ring::<4>(g_bot, rx, ry, 0.014, 0.014, 0.0);
        loft_band(m, &gr0, &gr1, |_| pal.goggle_frame);
        cap_ring(m, &gr0, pal.ski_secondary);

        // Shaft
        let sh_end = tip.sub(axis.mul(0.04));
        let sr0 = make_ring::<4>(g_bot, rx, ry, 0.0085, 0.0085, 0.0);
        let sr1 = make_ring::<4>(sh_end, rx, ry, 0.0065, 0.0065, 0.0);
        loft_band(m, &sr0, &sr1, |_| pal.metal);

        // Snow basket disc + carbide tip
        let b_pos = tip.sub(axis.mul(0.075));
        let br_in = make_ring::<6>(b_pos.sub(axis.mul(0.008)), rx, ry, 0.012, 0.012, 0.0);
        let br_out = make_ring::<6>(b_pos.add(axis.mul(0.006)), rx, ry, 0.044, 0.044, 0.0);
        loft_band(m, &br_in, &br_out, |_| pal.ski_secondary);
        for k in 0..4 {
            tri(m, sr1[k], sr1[(k + 1) % 4], tip, pal.dark_metal);
        }
    }
}

fn draw_snowboard_and_bindings(m:&mut Mesh,p:&Pose,pal:&Palette) {
    equipment::draw(m,p,pal,true);
}

#[inline]
fn tint(rgb: [f32; 3], k: f32) -> [f32; 3] {
    [(rgb[0] * k).clamp(0.0, 1.0), (rgb[1] * k).clamp(0.0, 1.0), (rgb[2] * k).clamp(0.0, 1.0)]
}

// A small resting bend keeps the elbow loose but puts no tension on
// the trailing edge. Both brakes share the centre of the fan.
fn brake_fan(brake:[f64;2],u:f64)->f64 {
    let side=usize::from(u>0.);
    let mid=0.22*brake[0].min(brake[1]);
    mid+(brake[side]-mid)*smooth01(u.abs(),0.12,0.90)
}

// The outer cells lose pressure first. Fold each rib into a pleat
// behind the shoulder blades, carrying its line attachments with it.
// Running the same path backwards lets the centre cells lead a pull.
fn gather_rib(p:&Pose,ring:&mut [P;8],w:f64,rib:usize,u:f64) {
    let open=smooth01(w,0.02,0.44+0.12*u*u);
    if open>=1. {return}
    let tb=p.torso_b;
    let fold=if rib.is_multiple_of(2) {1.}else{-1.};
    let loose=open*(1.-open)*4.;
    let tuck=tb.map(p.pelvis_pos,0.102*u,0.335+fold*0.013,-0.178);
    let billow=tb.vec(-0.10*u,0.058*fold,-0.16-0.08*u*u).mul(loose);
    for (k,point) in ring.iter_mut().enumerate() {
        let aft=(k.min(8-k) as f64)*0.015;
        let packed=tuck.sub(tb.u.mul(aft));
        *point=packed.lerp(*point,open).add(billow);
    }
}

// One attachment for the centre of the visible toggle and the end
// of its control line. In the close view the line exits the upper end.
fn toggle_handle(p:&Pose,side:usize,near:bool)->(P,P) {
    let b=p.hand_b[side];
    if near {
        let centre=helmet::grip(p,side);
        (centre,centre.add(b.u.mul(0.069)))
    } else {
        let centre=b.map(p.hand[side],0.,0.025,0.035);
        (centre,centre)
    }
}

const N_CELLS:usize=16;
const N_SPAN:usize=N_CELLS*2+1;

struct Canopy {
    wing_b:Basis,
    prof:[[P;8];N_SPAN],
    angles:[f64;N_SPAN],
    cell_p:[f64;N_SPAN],
    brk_map:[f64;N_SPAN],
}

// Solve the surface first so that line tabs, stabilisers and cell skins
// all follow the same moving ribs, including the loose outermost cells.
fn canopy(r:&Rider,p:&Pose,motion:Motion,time:f64,anchor_mid:P)->Canopy {
    let w_raw=r.wing.clamp(0.,1.);
    let w=if r.fallen {w_raw*0.28}else{w_raw};
    let sail=motion.sail;
    let luff=motion.luff;
    let active=if r.fallen {0.}else{smooth01(w,0.30,0.80)};
    let surge=luff.surge*active;
    let press_off = sail[2].clamp(-0.45, 0.20);
    let tip_flex = sail[3].clamp(-0.20, 0.20);
    let turb = sail[4].clamp(0.0, 1.0);
    let press = (1.0 + press_off).clamp(0.55, 1.20);

    let brake=p.brake_pull.map(|v|((v-0.14)/0.86).clamp(0.,1.));
    let brake_diff = brake[1] - brake[0]; // >0 right pull -> yaw right (+rot_u)
    let brake_sym = brake[0].min(brake[1]);

    // Wing basis & canopy apex position
    let (wing_b, apex) = if r.fallen {
        let wb = p.slope_b.rot_r(-0.35).rot_f(0.18);
        let ap = p.slope_b.map(anchor_mid, 0.15, 0.42, -2.05);
        (wb, ap)
    } else {
        let super::breeze::Rig{bank,lag,boom,glide}=super::breeze::rig(r.edge,w,sail,brake_sym,luff);
        let air=motion.posture.map_or(if r.grounded {0.}else{1.},|p|p.0);
        let base=Basis::from_u_hint_f(p.horiz_b.u.lerp(p.slope_b.u,0.25*(1.-air)),p.horiz_b.f);
        let boom_b = base.rot_f(bank).rot_r(lag);
        let ap = boom_b.map(anchor_mid, 0.0, boom, 0.0);
        let yaw = (brake_diff * 0.075 + tip_flex * 0.12) * w;
        let wb = base.rot_f(bank).rot_u(yaw).rot_r(glide);
        (wb, ap)
    };

    // 16 billowing ram-air cells (33 span stations: even = rib, odd = cell ridge)
    const C_TOP: [f64; 5] = [0.00, 0.16, 0.40, 0.70, 1.00];
    const H_TOP: [f64; 5] = [0.022, 0.122, 0.136, 0.080, 0.000];
    const C_BOT: [f64; 3] = [0.68, 0.30, 0.05];
    const H_BOT: [f64; 3] = [0.012, -0.005, -0.024];

    let phi_max = 0.60 + 0.18 * w + 0.05 * (press - 1.0);
    let arch_r = 2.98 * (0.30 + 0.70 * w) * (0.94 + 0.06 * press);
    let unload = (-press_off).max(0.0);
    let t1 = time * 9.5;
    let t2 = time * 15.3;
    let mut prof = [[P(0.0, 0.0, 0.0); 8]; N_SPAN];
    let mut angles=[0.;N_SPAN];
    let mut cell_p = [0.0f64; N_SPAN];
    let mut brk_map = [0.0f64; N_SPAN];

    for s in 0..N_SPAN {
        let u = (s as f64 / N_CELLS as f64) - 1.0; // -1.0 (left) .. 1.0 (right)
        let au = u.abs();
        let u2 = u * u;
        let is_mid = (s & 1) == 1;
        let tip_mask = smooth01(au, 0.42, 1.0);

        // Progressive center-out inflation & tip-in pressure softening
        let local_w = smooth01(w, 0.26 * u2, 0.56 + 0.42 * u2);
        // A gust loads the outer ribs before it reaches the other tip.
        // Share the displacement across each half-span without a centre seam.
        let load=motion.load[usize::from(u>0.)].clamp(-0.40,0.30)*smooth01(au,0.,1.)*local_w;
        // Keep an open centre while the unloaded end folds. Blend the
        // two pressure histories across the crown, not across a single rib.
        let [left,right]=luff.fold;
        let loose=(left+(right-left)*smooth01(u,-0.34,0.34))*active;
        let fold=loose*smooth01(au,0.12,1.);
        let tuck=super::breeze::Fold(fold);
        let pressure=local_w*(press-unload*0.40*u2)+load;
        let cell_inf = (pressure*(1.-0.30*loose-0.56*fold)+0.08*surge).clamp(0.08, 1.20);
        cell_p[s] = cell_inf;

        // Arch + differential crosswind tip flex (+tip_flex pushes tips toward +r)
        let phi = u * phi_max * (0.72 + 0.28 * local_w) + tip_flex * 0.85 * tip_mask * w;
        angles[s]=phi+u*0.53*fold;
        let (sp, cp) = phi.sin_cos();
        let ax = arch_r * sp*tuck.width();
        let ay = 0.46*load-arch_r * (1.0 - cp) - (1.0 - local_w) * 0.32 * u2-tuck.drop();
        let (sp,cp)=if fold>0. {angles[s].sin_cos()}else{(sp,cp)};

        // Sleeker elliptical speed-wing planform with crescent sweep
        let ell = (1.0 - 0.89 * u2).max(0.055).sqrt();
        let chord = (0.34 + 1.32 * ell) * (0.44 + 0.56 * local_w);
        let sweep = (0.6408 - 0.1608 * local_w) * u2;
        let le_z = 0.44 * chord - sweep - tip_flex * u * 0.14 * tip_mask * w-tuck.sweep();

        // Traveling luff/turbulence wave (strongest at deflated cells, tips, and trailing edge)
        let luff = ((1.0 - cell_inf).max(0.0) * 0.085 + turb * (0.018 + 0.038 * tip_mask)+0.066*fold)
            * (0.35 + 0.65 * w);
        let flutter = luff * ((t1 + u * 8.2).sin() * 0.65 + (t2 - u * 13.7).sin() * 0.35);

        // Hinged brake curl with rib scalloping & inward tip tuck
        let te_pull=brake_fan(brake,u);
        let te_eff = te_pull * (if is_mid { 0.88 } else { 1.0 }) * (0.30 + 0.70 * local_w);
        brk_map[s] = te_eff;

        let (bs, bc) = (0.72 * te_eff).sin_cos();
        let cn = wing_b.u.mul(cp).add(wing_b.r.mul(sp));
        let rib_le = wing_b.map(apex, ax, ay, le_z).add(cn.mul(flutter * 0.40));
        let thick = 0.24 + 0.76 * cell_inf;
        let billow_top = if is_mid { 0.036 * cell_inf * ell } else { 0.0 };
        let billow_bot = if is_mid { -0.022 * cell_inf * ell } else { 0.0 };
        let tip_twist = tip_flex * u * 0.22 * tip_mask * w-0.32*load-0.20*fold;
        let te_inward = wing_b.r.mul(-u.signum() * 0.05 * te_eff * tip_mask * local_w);

        let ring = &mut prof[s];
        for k in 0..5 {
            let cf = C_TOP[k];
            let (fwd, drop) = if cf > 0.62 {
                let df = (cf - 0.62) * chord;
                (df * (1.0 - bc), -df * bs)
            } else {
                (0.0, 0.0)
            };
            let bf = if k > 0 && k < 4 { billow_top } else { 0.0 };
            let h = H_TOP[k] * chord * thick + bf + drop - tip_twist * (cf - 0.30) * chord
                + flutter * (0.25 + 0.75 * cf * cf);
            let aft = cf * chord - fwd;
            let tuck = if k == 4 { te_inward } else { P(0.0, 0.0, 0.0) };
            ring[k] = rib_le.sub(wing_b.f.mul(aft)).add(cn.mul(h)).add(tuck);
        }
        for k in 0..3 {
            let cf = C_BOT[k];
            let (fwd, drop) = if cf > 0.62 {
                let df = (cf - 0.62) * chord;
                (df * (1.0 - bc), -df * bs)
            } else {
                (0.0, 0.0)
            };
            let bf = if k < 2 { billow_bot } else { 0.0 };
            let h = H_BOT[k] * chord * thick + bf + drop - tip_twist * (cf - 0.30) * chord
                + flutter * (0.25 + 0.75 * cf * cf);
            ring[5 + k] = rib_le.sub(wing_b.f.mul(cf * chord - fwd)).add(cn.mul(h));
        }
        gather_rib(p,ring,w_raw,s,u);
    }

    Canopy{wing_b,prof,angles,cell_p,brk_map}
}

// With no ram pressure, the front galleries droop downwind. Keep the
// back row and brake fan straight under the load from the toggles.
fn gallery(m:&mut Mesh,a:P,b:P,bow:P,radius:f64,col:[f32;3]) {
    if bow.dot(bow)<0.000001 {return ribbon_line(m,a,b,radius,col)}
    let mut last=a;
    for i in 1..=3 {
        let t=f64::from(i)/3.;
        let at=a.lerp(b,t).add(bow.mul(4.*t*(1.-t)));
        ribbon_line(m,last,at,radius,col);
        last=at;
    }
}

fn draw_speed_wing(
    m: &mut Mesh,
    r: &Rider,
    p: &Pose,
    pal: &Palette,
    time: f64,
    motion: Motion,
) {
    let helmet=motion.helmet.is_some();
    let sail=motion.sail;
    let w_raw = r.wing.clamp(0.0, 1.0);
    if w_raw <= 0.02 {
        return;
    }
    let w = if r.fallen { w_raw * 0.28 } else { w_raw };
    let tip_flex = sail[3].clamp(-0.20, 0.20);
    let turb = sail[4].clamp(0.0, 1.0);

    // Unified harness/shoulder anchors drive both canopy apex and risers
    let anchor = if let Some((cam,_))=motion.helmet {
        // The risers stay on the harness as each arm pulls independently.
        [-0.195,0.195].map(|x|{
            let q=cam.eye+cam.att.rotate(v3(x,-0.29,-0.14));
            P(q.x,q.y,q.z)
        })
    } else {
        [
            p.torso_b.map(p.shoulder_c, -0.195, -0.10, 0.095),
            p.torso_b.map(p.shoulder_c, 0.195, -0.10, 0.095),
        ]
    };
    let anchor_mid = anchor[0].lerp(anchor[1], 0.5);
    let Canopy{wing_b,prof,angles,cell_p,brk_map}=canopy(r,p,motion,time,anchor_mid);

    // Emit billowing canopy cells (512 tris) with anti-moiré chevron livery & lobe shading
    for s in 0..(N_SPAN - 1) {
        let cell = s / 2;
        let dist_c = if cell < N_CELLS / 2 { (N_CELLS / 2 - 1) - cell } else { cell - N_CELLS / 2 };
        let half_shade = if (s & 1) == 0 { 1.045f32 } else { 0.955f32 };
        let p_mid = (0.5 * (cell_p[s] + cell_p[s + 1])) as f32;
        let lobe = 1.0 + (half_shade - 1.0) * p_mid;
        let brk_s = (0.5 * (brk_map[s] + brk_map[s + 1])) as f32;
        let a = &prof[s];
        let b = &prof[s + 1];

        // Upper surface: crisp LE band + swept forward V-chevron + high-vis tips
        for k in 0..4 {
            let base = if dist_c >= 6 {
                pal.wing_tip
            } else if k == 0
                || (k == 1 && (dist_c == 2 || dist_c == 3))
                || (k == 2 && (dist_c == 3 || dist_c == 4))
                || (k == 3 && (dist_c <= 1 || dist_c == 5))
            {
                pal.wing_band
            } else {
                pal.wing_main
            };
            quad(m, a[k], b[k], b[k + 1], a[k + 1], tint(base, lobe));
        }

        // Lower surface (hero chase view): clean bright base + bold swept chevron, zero zebra stripes
        for k in 0..3 {
            let i0 = 4 + k;
            let i1 = 5 + k;
            let base = if dist_c >= 6 {
                pal.wing_tip
            } else if (k == 2 && dist_c <= 1)
                || (k == 1 && (dist_c == 2 || dist_c == 3))
                || (k == 0 && (dist_c == 4 || dist_c == 5))
            {
                pal.wing_main
            } else if (k == 2 && (dist_c == 2 || dist_c == 3)) || (k == 1 && dist_c == 4) {
                pal.wing_band
            } else {
                pal.wing_under
            };
            // Subtle shadow inside cupped brake pocket on trailing panel (k == 0)
            let crease = if k == 0 { 1.0 - 0.14 * brk_s } else { 1.0 };
            quad(m, a[i0], b[i0], b[i1], a[i1], tint(base, lobe * crease));
        }

        // Ram-air intake mouth (darkens deeper when pressurized)
        let mouth_col = tint(pal.wing_mouth, (1.15 - 0.25 * p_mid).clamp(0.75, 1.15));
        quad(m, a[7], b[7], b[0], a[0], mouth_col);
    }

    // Tip end-caps (fixed outward winding on right tip) + flexing stabilizer winglets
    cap_ring(m, &prof[0], pal.wing_tip);
    for i in 1..(prof[N_SPAN - 1].len() - 1) {
        tri(m, prof[N_SPAN - 1][0], prof[N_SPAN - 1][i + 1], prof[N_SPAN - 1][i], pal.wing_tip);
    }
    for si in 0..2 {
        let side = if si == 0 { -1.0 } else { 1.0 };
        let tip_s = if si == 0 { 0 } else { N_SPAN - 1 };
        let tip_phi = angles[tip_s];
        let (sp, cp) = tip_phi.sin_cos();
        let tang = wing_b.r.mul(cp * side).sub(wing_b.u.mul(sp.abs()));
        let fin_flut = turb * 0.12 * (time * 13.0 + side * 2.1).sin();
        let fin_bend = wing_b.r.mul((tip_flex * 1.45 + fin_flut) * 0.24 * w);
        let fin_drop = tang.mul(0.24 * (0.35 + 0.65 * w)).sub(wing_b.f.mul(0.16 * w))
            .add(fin_bend).mul(smooth01(w_raw,0.02,0.56));

        let p_le = prof[tip_s][1].lerp(prof[tip_s][6], 0.42);
        let p_te = prof[tip_s][4];
        let f_le = p_le.add(fin_drop.mul(0.85));
        let f_te = p_te.add(fin_drop).sub(wing_b.f.mul(0.08 * w));
        let wcol = tint(pal.wing_tip, 0.92);
        if si == 0 {
            quad(m, p_le, p_te, f_te, f_le, wcol);
        } else {
            quad(m, p_le, f_le, f_te, p_te, wcol);
        }
    }

    // Anchored A/C webbing risers, inner/outer gallery cascades, stabilo, and brake toggles
    const INNER_OFF: [usize; 2] = [2, 6];
    const OUTER_OFF: [usize; 2] = [10, 14];
    const BRAKE_OFF: [usize; 3] = [8, 12, 16];

    let out=smooth01(w_raw,0.02,0.32);
    for (si,&anchor) in anchor.iter().enumerate() {
        let spool=p.torso_b.map(p.pelvis_pos,if si==0 {-0.09}else{0.09},0.34,-0.175);
        let mount=spool.lerp(anchor,out);
        let center_idx = N_CELLS;
        let side_sign: isize = if si == 0 { -1 } else { 1 };
        let rib = |off: usize| (center_idx as isize + side_sign * (off as isize)) as usize;
        let a_tab = |idx: usize| prof[idx][7].lerp(prof[idx][6], 0.28); // flush 12% chord on lower skin

        let mid_idx = rib(8);
        let a_mid = a_tab(mid_idx);
        let c_mid = prof[mid_idx][5];
        let span_d = mount.sub(prof[mid_idx][6]).len();
        let riser_len = (0.44 * (0.55 + 0.45 * w)).min(span_d * 0.34);

        let riser_a = mount.add(a_mid.sub(mount).norm().mul(riser_len));
        let riser_c = mount.add(c_mid.sub(mount).norm().mul(riser_len));

        // Dual front/rear webbing risers anchored cleanly at carabiner/shoulder
        ribbon_line(m, mount, riser_a, 0.013, pal.goggle_frame);
        ribbon_line(m, mount, riser_c, 0.012, pal.goggle_frame);

        let slack=motion.luff.fold[si]*smooth01(w,0.4,0.9);
        let bow=wing_b.vec(0.,-0.074,-0.155).mul(slack);
        // Inner (ribs 2,6) and outer (ribs 10,14) gallery forks
        for &(fork_rib, offs) in &[(4usize, INNER_OFF), (12usize, OUTER_OFF)] {
            let fi = rib(fork_rib);
            let ja = riser_a.lerp(a_tab(fi), 0.46);
            let jbc = riser_c.lerp(prof[fi][6].lerp(prof[fi][5], 0.55), 0.46);
            gallery(m,riser_a,ja,bow,0.0052,pal.line_col);
            ribbon_line(m, riser_c, jbc, 0.0052, pal.line_col);
            for &off in &offs {
                let idx = rib(off);
                gallery(m,ja,a_tab(idx),bow.mul(0.65),0.0036,pal.line_col);
                gallery(m,jbc,prof[idx][6],bow.mul(0.33),0.0034,pal.line_col); // B-row (30% chord)
                ribbon_line(m, jbc, prof[idx][5], 0.0034, pal.line_col); // C-row (68% chord)
            }
            if fork_rib == 12 {
                // Dedicated tip stabilo line to outer rib
                ribbon_line(m, jbc, prof[rib(16)][6], 0.0032, pal.line_col);
            }
        }

        // Brake toggle at hand -> pulley mounted on rear C-riser -> trailing-edge brake fan
        let pulley = mount.lerp(riser_c, 0.88);
        let brake_fork = pulley.lerp(prof[rib(12)][4], 0.58);
        let (_,lead)=toggle_handle(p,si,helmet);
        ribbon_line(m,spool.lerp(lead,out),pulley,0.0044,pal.toggle_col);
        ribbon_line(m, pulley, brake_fork, 0.0038, pal.toggle_col);
        for &off in &BRAKE_OFF {
            ribbon_line(m, brake_fork, prof[rib(off)][4], 0.0032, pal.line_col);
        }
    }
}

pub(super) fn athlete(m: &mut Mesh, r: &Rider, second: bool, grade: [f64; 2], time: f64, motion: Motion, client: Option<usize>) {
    let mut pal = palette(second);
    if motion.local!=0 {
        let (coat,trim)=match motion.local {
            1=>([0.025,0.42,0.26],[0.96,0.68,0.11]),
            2=>([0.75,0.034,0.26],[0.96,0.68,0.82]),
            _=>([0.95,0.075,0.014],[0.87,0.92,0.95]),
        };
        pal.jacket_main=coat;
        pal.jacket_yoke=coat.map(|v|v*0.42);
        pal.jacket_accent=trim;
        pal.helmet_main=coat;
        pal.helmet_stripe=trim;
        pal.pack_main=coat;
        pal.pack_trim=trim;
        pal.ski_primary=coat;
        pal.ski_secondary=trim;
        pal.ski_base=coat;
        pal.wing_main=coat;
        pal.wing_tip=coat.map(|v|v*0.38);
        pal.wing_under=coat.map(|v|v*0.64);
        pal.wing_band=trim;
    }
    let mut pose = compute_pose(r, second, grade, time, motion);
    if let Some((axis,pitch))=motion.pitch {impact::support(&mut pose,r,axis,pitch);}
    let lift=motion.ramp.map_or(0.,|lip|impact::ramp(&mut pose,r,lip));
    if let Some(d)=motion.drone {duct::pose(&mut pose,d.open,d.bank,d.pitch);}
    else if let Some((cam,aspect))=motion.helmet {
        // Keep the pole baskets on the same plane as the corrected boots.
        let mut fitted=*r;
        fitted.y+=lift;
        helmet_sleeves(&mut pose,cam,aspect,&fitted,motion);
    }
    else if r.sport==Sport::Board && matches!(motion.grip,Grip::Front) && motion.reach>0. {
        glove::outside_nose(&mut pose,motion);
    }
    let is_board = matches!(r.sport, Sport::Board);
    let is_wing = matches!(r.sport, Sport::Wing);

    if let Some(id)=client {
        pal.client(id);
        for side in [-1.,1.] {
            let head=|x:f64,y,z|pose.head_b.map(pose.head_pos,x*side,y,z);
            if id==2 || id==3 {
                let wing=|x:f64,y,z|pose.torso_b.map(pose.shoulder_c,x*side,y,z);
                let root=wing(0.08,-0.14,-0.22);
                let tip=wing(0.59,0.26,-0.32);
                let elbow=wing(0.35,0.22,-0.36);
                let color=if id==2 {[0.29,0.91,1.]}else{[0.76,0.28,0.12]};
                tri(m,root,tip,elbow,color);
                tri(m,root,tip,wing(0.41,-0.14,-0.38),color.map(|v|v*0.68));
                tri(m,root,wing(0.39,-0.17,-0.36),wing(0.29,-0.29,-0.35),color);
            }
            if id<super::clients::HUMAN && id!=2 {
                let tip=match id {0=>head(0.35,0.15,-0.15),1=>head(0.24,0.28,0.),_=>head(0.19,0.32,-0.25)};
                let base=head(0.085,0.02,0.);
                let back=head(0.12,0.08,-0.105);
                let front=head(0.09,0.13,0.015);
                let c=if id==0 {[0.94,0.52,0.27]}else{[0.96,0.81,0.5]};
                tri(m,base,back,tip,c);
                tri(m,back,front,tip,c.map(|x|x*0.72));
                tri(m,front,base,tip,c);
            }
        }
    }
    if motion.helmet.is_none() {
        let fit=motion.kit.fit(&pose);
        draw_torso_and_hood(m, &pose, &pal,Some(&fit));
        draw_head_helmet_goggles(m, &pose, &pal);
        if motion.drone.is_none() {draw_backpack_and_harness(m, &pose, &pal, is_wing,&fit);}
        draw_pelvis_and_legs(m, &pose, &pal);
    }else{
        draw_legs(m,&pose,&pal);
    }
    if is_wing && motion.drone.is_none() {
        for si in 0..2 {
            // Brake toggle handle in athlete's hand
            let b=pose.hand_b[si];
            let near=motion.helmet.is_some();
            let (centre,_)=toggle_handle(&pose,si,near);
            if near {box_basis(m,b,centre,0.014,0.069,0.014,pal.toggle_col);}
            else {box_basis(m,b,centre,0.052,0.014,0.014,pal.toggle_col);}
        }
    }
    // The shaft meets the centre of the palm, even as the wrist rolls
    // outboard to put the fingers under the lip of the ski.
    let grips=pose.hand;
    if r.sport==Sport::Ski && motion.helmet.is_none() && motion.reach>0. {
        ski_grab::wrists(&mut pose,motion);
    }
    draw_arms_and_gloves(m,&pose,&pal,Some((r,motion)));
    draw_boots(m, &pose, &pal, is_board);
    equipment::contact::shade(m,&pose,r,motion);

    match r.sport {
        Sport::Ski => {
            if motion.reach>0. {
                for i in 0..2 {
                    if matches!(motion.grip,Grip::Standard) || (i==0)==matches!(motion.grip,Grip::Front) {
                        m.ski_palm(helmet::grip(&pose,i).v(),smooth01(motion.reach,0.,1.) as f32);
                    }
                }
            }
            draw_skis_and_bindings(m, &pose, &pal);
            let hands=if motion.helmet.is_some() {[0,1].map(|i|helmet::grip(&pose,i))}else{grips};
            draw_ski_poles(m,&pose,&pal,hands);
        }
        Sport::Board => {
            draw_snowboard_and_bindings(m, &pose, &pal);
        }
        Sport::Wing => {
            draw_skis_and_bindings(m, &pose, &pal);
            if let Some(d)=motion.drone {
                if motion.helmet.is_none() {duct::rig(m,&pose,&pal,d.open,d.power,d.rotor);}
            }else{draw_speed_wing(m, r, &pose, &pal, time, motion);}
        }
    }
}

pub(super) fn passenger(m:&mut Mesh,r:&Rider,second:bool,tram:bool,time:f64,sway:super::lift::Sway) {
    let p=chair::pose(r,second,tram,time,sway);
    let pal=palette(second);
    let board=r.sport==Sport::Board && !tram;
    let pack=tram.then(||load::Load::default().fit(&p));
    draw_torso_and_hood(m,&p,&pal,pack.as_ref());
    if let Some(fit)=pack {
        draw_backpack_and_harness(m,&p,&pal,false,&fit);
    }else{
        let (base,b)=chair::bag(&p);
        satchel::draw(m,&pal,base,b,[[-0.10,0.05],[0.10,0.05]]);
    }
    draw_head_helmet_goggles(m,&p,&pal);
    draw_pelvis_and_legs(m,&p,&pal);
    draw_arms_and_gloves(m,&p,&pal,None);
    draw_boots(m,&p,&pal,board);
    if !tram {
        if board {draw_snowboard_and_bindings(m,&p,&pal);}
        else {draw_skis_and_bindings(m,&p,&pal);}
        if r.sport==Sport::Ski {chair::stow(m,&p,&pal);}
    }
}

#[test]
fn tucked_grabs_meet_the_equipment_in_both_stances() {
    for second in [false,true] {
        for sport in [Sport::Ski,Sport::Board] {
            let mut r=Rider::new(sport,0.,3.,0.);
            r.grounded=false;
            r.vz=19.;
            let p=compute_pose(&r,second,[0.,-0.34],0.,Motion{reach:1.,..Default::default()});
            for side in 0..2 {
                let sign=if side==0 {-1.}else{1.};
                let target=if sport==Sport::Ski {p.ski_b[side].map(p.ski_origin[side],sign*0.04,0.026,0.33)}
                    else if second==(side==0) {p.board_b.map(p.board_origin,sign*0.125,0.04,-0.14)}
                    else {continue};
                let gap=target.sub(p.hand[side]).len();
                assert!(gap<0.035,"{sport:?} stance {second} hand {side} gap {gap}");
            }
        }
    }
}

#[test]
fn speed_wing_brace_yields_through_the_hips_and_protects_the_struck_side() {
    for grounded in [true,false] {
        for side in [-1.,1.] {
            let mut r=Rider::new(Sport::Wing,0.,3.,0.);
            r.grounded=grounded;
            r.wing=if grounded {0.}else{1.};
            r.vz=if grounded {12.}else{18.};
            let neutral=compute_pose(&r,false,[0.,-0.34],0.,Motion::default());
            let braced=compute_pose(&r,false,[0.,-0.34],0.,Motion{brace:[side,1.],..Default::default()});
            assert!(neutral.pelvis_pos.1-braced.pelvis_pos.1>0.035,"grounded {grounded} side {side}");
            assert!(side*(braced.pelvis_pos.0-neutral.pelvis_pos.0)< -0.01,"grounded {grounded} side {side}");
            assert!(braced.head_b.f.dot(neutral.head_b.f)<0.9999,"grounded {grounded} side {side}");
            let near=usize::from(side>0.);
            assert!(side*(braced.hand[near].0-neutral.hand[near].0)<0.,"guard hand grounded {grounded} side {side}");
        }
    }
}

#[test]
fn extended_grabs_touch_the_tip_with_the_correct_hand() {
    for second in [false,true] {
        for sport in [Sport::Ski,Sport::Board] {
            for (grip,edge) in [Grip::Front,Grip::Back].into_iter().flat_map(|g|[-0.8,0.,0.8].map(|e|(g,e))) {
                let mut r=Rider::new(sport,0.,3.,0.);
                r.grounded=false;
                r.vz=19.;r.edge=edge;
                let p=compute_pose(&r,second,[0.,-0.34],0.,Motion{reach:1.,grip,..Default::default()});
                let nose=matches!(grip,Grip::Front);
                let (hand,target)=if sport==Sport::Ski {
                    let i=usize::from(!nose);
                    (i,p.ski_b[i].map(p.ski_origin[i],if nose {-0.04}else{0.04},0.045,0.82))
                }else{
                    let target=if nose {p.board_b.map(p.board_origin,0.,0.07,0.80)}
                        else {p.board_b.map(p.board_origin,0.,0.065,-0.765)};
                    (usize::from(second==nose),target)
                };
                let gap=target.sub(p.hand[hand]).len();
                assert!(gap<0.035,"{sport:?} {grip:?} edge {edge} stance {second} hand {hand} gap {gap}");
            }
        }
    }
}

#[test]
fn helmet_keeps_the_tips_and_the_line_ahead_in_frame() {
    use super::{RUNS,Seat,surface,height};
    for gear in 0..=1 {
        for run in 0..RUNS.len() {
            let mut s=Seat::new(gear,0.);
            s.run=run;s.ready();s.begin();s.first_person=true;
            for _ in 0..300 {s.tick(false);}
            let r=&s.rider;
            let snow=surface(r.x,r.z,false);
            let ahead=v3(r.x,r.y,r.z)+V3::from_heading(r.yaw,0.)*24.;
            let target=v3(ahead.x,height(ahead.x,ahead.z),ahead.z);
            for second in [false,true] {
                let p=compute_pose(r,second,[snow.dx,snow.dz],0.,Motion::default());
                for aspect in [0.46,0.89,1.78] {
                    let cam=s.camera(aspect);
                    let (x,y)=cam.project(aspect,target).unwrap();
                    assert!(x.abs()<0.9 && y.abs()<0.82,"line {run} at {x}, {y}");
                    for i in 0..2 {
                        let tip=if gear==1 {p.board_b.map(p.board_origin,0.,0.068,0.82)}
                            else {p.ski_b[i].map(p.ski_origin[i],0.,0.078,0.94)};
                        let (x,y)=cam.project(aspect,tip.v()).unwrap();
                        assert!(x.abs()<0.98 && y.abs()<0.98,"gear {gear} run {run} aspect {aspect} at {x}, {y}");
                    }
                }
            }
        }
    }
}

#[test]
fn brake_hands_follow_the_limited_flare_and_release() {
    let mut s=super::Seat::new(2,0.);
    s.rider.grounded=false;s.rider.wing=1.;
    let hands=|s:&super::Seat|compute_pose(&s.rider,false,[0.;2],0.,Motion{pull:s.flight.pull,..Default::default()}).hand;
    let high=hands(&s);
    for (ticks,expected) in [(60,0.45),(100,1.),(30,0.)] {
        for _ in 0..ticks {
            let mut input=super::Input{lean:if expected==0. {0.}else{-1.},..Default::default()};
            s.flight.controls(&s.rider,&mut input,5000.);
        }
        assert!((s.flight.pull-expected).abs()<0.001);
        for (up,now) in high.into_iter().zip(hands(&s)) {
            if expected>0. {assert!(up.1-now.1>0.2*expected);}else{assert!(up.sub(now).len()<0.001);}
        }
    }
}

#[test]
fn wing_controls_stay_in_their_own_half_of_the_helmet_view() {
    let mut s=super::Seat::new(2,0.);
    s.begin();s.first_person=true;
    s.rider.grounded=false;s.rider.wing=1.;s.rider.y+=25.;
    for aspect in [0.46,0.89,1.78] {
        for edge in [-0.65,0.,0.65] {
            s.rider.edge=edge;
            let cam=s.camera(aspect);
            let hands=|pull|{
                let motion=Motion{helmet:Some((cam,aspect)),pull,..Default::default()};
                let mut p=compute_pose(&s.rider,false,[0.;2],0.,motion);
                helmet_sleeves(&mut p,cam,aspect,&s.rider,motion);
                p.hand.map(|h|cam.project(aspect,h.v()).unwrap())
            };
            let high=hands(0.);
            let low=hands(1.);
            for i in 0..2 {
                let sign=if i==0 {-1.}else{1.};
                for (x,y) in [high[i],low[i]] {
                    assert!((0.25..0.9).contains(&(sign*x)) && y.abs()<0.6);
                }
                assert!(high[i].1>low[i].1+0.12);
            }
        }
    }
}

#[test]
fn switch_faces_downhill_and_loads_the_travel_edge() {
    for second in [false,true] {
        for sport in [Sport::Ski,Sport::Board] {
            for edge in [-0.65,0.65] {
                let mut r=Rider::new(sport,0.,0.,0.);
                r.vz=17.;r.edge=edge;r.yaw=PI;
                let p=compute_pose(&r,second,[0.,-0.34],0.,Motion{reverse:reverse(PI),..Default::default()});
                assert!(p.head_b.f.2>0.68,"gaze {}",p.head_b.f.2);
                assert!(p.pelvis_pos.0*edge>0.10);
                if sport==Sport::Ski {
                    assert!((p.ski_origin[0].2-p.ski_origin[1].2)*edge>0.);
                }else{
                    let front=usize::from(second);
                    assert!(p.ankle[front].2<p.ankle[1-front].2);
                }
                assert!(p.head_b.f.dot(p.torso_b.f)>0.10,"neck {}",p.head_b.f.dot(p.torso_b.f));
                for i in 0..2 {
                    let base=if sport==Sport::Ski {p.ski_b[i]}else{p.board_b};
                    assert!(base.u.0*edge>0.15 && base.f.2< -0.85);
                    if sport==Sport::Ski {
                        assert!(p.pole_tip[i].2<p.hand[i].2-0.45);
                        let out=if i==0 {1.}else{-1.};
                        assert!((p.pole_tip[i].0-p.shoulder_c.0)*out>0.47);
                        assert!(p.ankle[i].sub(p.ski_origin[i]).len()<0.15);
                    }
                }
            }
        }
    }
}

#[test]
fn switch_is_continuous_when_the_scored_spin_resets() {
    for halves in -4..=4 {
        for old in [0.,PI] {
            for residual in [-0.58,0.,0.53] {
                let before=old+f64::from(halves)*PI+residual;
                let after=old+if halves%2==0 {0.}else{PI}+residual;
                assert!((reverse(before)-reverse(after)).abs()<1e-9);
            }
        }
    }
}

#[test]
fn bindings_remain_fixed_through_traverses_and_edge_changes() {
    for sport in [Sport::Board,Sport::Ski,Sport::Wing] {
        for second in [false,true] {
            for yaw in [0.,PI,PI*0.5] {
                for grade in [[0.8,-0.55],[-0.75,-0.8],[0.,-0.25]] {
                    let mut r=Rider::new(sport,0.,0.,0.);
                    r.yaw=yaw;
                    let mut balance=Balance::default();
                    for i in 0..160 {
                        r.vz=if i<40 {0.}else{22.};
                        r.edge=if i<40 {0.}else if i<100 {1.}else{-1.};
                        balance.step(&r,if (60..85).contains(&i) {1.}else{0.});
                        let p=compute_pose(&r,second,grade,0.,Motion{reverse:reverse(yaw),balance:Some(balance.pose),..Default::default()});
                        for j in 0..2 {
                            let boot=if sport==Sport::Board {
                                let front=j==usize::from(second);
                                p.board_b.map(p.board_origin,0.,0.105,if front {0.265}else{-0.265})
                            }else{p.ski_b[j].map(p.ski_origin[j],0.,0.105,-0.02)};
                            assert!(p.ankle[j].sub(boot).len()<1e-7);
                            assert!((p.knee[j].sub(p.hip[j]).len()-0.44).abs()<1e-7);
                            assert!((p.ankle[j].sub(p.knee[j]).len()-0.43).abs()<1e-7);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn legs_absorb_a_trough_and_reach_over_a_crest_without_moving_boots() {
    for sport in [Sport::Ski,Sport::Board,Sport::Wing] {
        for second in [false,true] {
            let mut r=Rider::new(sport,0.,0.,0.);
            r.vz=19.;
            let mut b=Balance::default();
            let mut pose=|support,ticks| {
                r.support_delta=support;
                for _ in 0..ticks {b.step(&r,0.);}
                compute_pose(&r,second,[0.;2],0.,Motion{balance:Some(b.pose),..Default::default()})
            };
            let level=pose(0.,120);
            let trough=pose(1.5,30);
            let crest=pose(-0.7,30);
            let settled=pose(0.,100);
            assert!(trough.pelvis_pos.1<level.pelvis_pos.1-0.09);
            assert!(crest.pelvis_pos.1>level.pelvis_pos.1+0.025);
            assert!(settled.pelvis_pos.sub(level.pelvis_pos).len()<0.001);
            for p in [trough,crest] {
                for j in 0..2 {
                    assert!(p.ankle[j].sub(level.ankle[j]).len()<1e-7);
                    assert!((p.knee[j].sub(p.hip[j]).len()-0.44).abs()<1e-7);
                    assert!((p.ankle[j].sub(p.knee[j]).len()-0.43).abs()<1e-7);
                }
            }
        }
    }
}

#[test]
fn edge_changes_propagate_up_the_body_and_landings_settle() {
    let mut r=Rider::new(Sport::Board,0.,0.,0.);
    r.edge=1.;
    let mut b=Balance::default();
    for _ in 0..9 {b.step(&r,1.);}
    let [hips,chest,arms,flex]=b.pose;
    assert!(hips>chest && chest>arms && arms>0. && flex>0.5 && flex<1.);
    r.edge=0.;
    for _ in 0..120 {b.step(&r,0.);}
    assert!(b.pose.iter().all(|x|x.abs()<0.001));
}

#[test]
fn crossing_either_shoulder_keeps_the_rig_with_the_snow() {
    use super::{Seat,PARK,surface,hill,DT};
    for gear in 0..2 {
        for lip in hill::JUMPS {
            for offset in [-13.5,-11.5,-9.5,-7.5,-6.5,0.,6.5,7.5,9.5,11.5,13.5] {
                let mut s=Seat::new(gear,-1.6);
                s.run=PARK;s.ready();s.begin();
                let r=&mut s.rider;
                r.x=-205.+offset;r.z=lip-0.001;r.y=hill::height(r.x,r.z);
                let here=surface(r.x,r.z,false);
                let slope=|vz| {
                    let mut ski=*r;ski.vz=vz;
                    let mut g=[here.dx,here.dz];
                    s.line.posture(&ski,0,true,&mut g);
                    g[1]
                };
                assert!((slope(1.99)-slope(2.01)).abs()<0.0001);
                r.vz=17.;r.z=lip-1.21;r.y=hill::height(r.x,r.z);
                r.vy=r.vz*surface(r.x,r.z,false).dz;
                let mut previous=None::<f64>;
                for _ in 0..42 {
                    let r=&s.rider;
                    let plane=surface(r.x,r.z,false);
                    let mut g=[plane.dx,plane.dz];
                    let posture=s.line.posture(r,s.air,true,&mut g);
                    let motion=Motion{posture:Some(posture),speed:Some(s.balance.speed),balance:Some(s.balance.pose),
                        cant:s.wake.glide.offset(r),..Default::default()};
                    let mut rig=compute_pose(r,false,g,f64::from(s.ticks)*DT,motion);
                    let dy=if !r.fallen && (r.grounded || r.y-plane.height<0.9) {impact::ramp(&mut rig,r,lip)}else{0.};
                    if let Some(last)=previous {
                        assert!((dy-last).abs()<0.025,"gear {gear} lip {lip} offset {offset} lift {last} to {dy}");
                    }
                    previous=Some(dy);
                    s.tick(false);
                }
            }
        }
    }
}

#[test]
fn takeoffs_and_touchdowns_keep_bindings_attached_through_four_kickers() {
    use super::{Seat,Phase,PARK,surface,DT};
    for gear in 0..2 {
        for second in [false,true] {
            let mut s=Seat::new(gear,if second {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();
            let mut previous:Option<(bool,[P;5])>=None;
            let mut peak_load=0_f64;
            let mut launches=0;
            let mut contacts=0;
            let mut max_step=0_f64;
            for _ in 0..10000 {
                let r=&s.rider;
                let plane=surface(r.x,r.z,false);
                let mut grade=[plane.dx,plane.dz];
                let posture=s.line.posture(r,s.air,true,&mut grade);
                peak_load=peak_load.max(posture.1);
                let p=compute_pose(r,second,grade,f64::from(s.ticks)*DT,Motion{
                    posture:Some(posture),speed:Some(s.balance.speed),balance:Some(s.balance.pose),reach:s.line.reach,..Default::default()
                });
                for j in 0..2 {
                    let boot=if gear==0 {p.ski_b[j].map(p.ski_origin[j],0.,0.105,-0.02)}
                        else {p.board_b.map(p.board_origin,0.,0.105,if j==usize::from(second) {0.265}else{-0.265})};
                    assert!(boot.sub(p.ankle[j]).len()<1e-7);
                    assert!((p.knee[j].sub(p.hip[j]).len()-0.44).abs()<1e-7);
                    assert!((p.knee[j].sub(p.ankle[j]).len()-0.43).abs()<1e-7);
                }
                let origin=P(r.x,r.y,r.z);
                let tips=if gear==0 {p.ski_b[0].map(p.ski_origin[0],0.,0.,1.)}
                    else{p.board_b.map(p.board_origin,0.,0.,0.8)};
                let relative=[tips,p.pelvis_pos,p.head_pos,p.hand[0],p.hand[1]].map(|q|q.sub(origin));
                if let Some((grounded,last))=previous && grounded!=r.grounded {
                    for (q,before) in relative.into_iter().zip(last) {
                        max_step=max_step.max(q.sub(before).len());
                    }
                    if r.grounded {contacts+=1;}else{
                        assert!(peak_load>0.9,"{gear} {} {peak_load}",r.z);
                        peak_load=0.;
                        launches+=1;
                    }
                }
                previous=Some((r.grounded,relative));
                s.grab= !r.grounded;
                s.tick(false);
                if s.phase!=Phase::Riding {break}
            }
            assert_eq!((launches,contacts,s.points),(4,4,400));
            assert!(max_step<0.01,"gear {gear} second {second} step {max_step}");
            println!("park transition gear {gear}, second {second}, max {max_step:.5} m");
        }
    }
}

#[test]
fn bypass_and_stationary_riders_do_not_pump_for_a_kicker() {
    let line=super::park::Line::default();
    for (x,vz) in [(-205.,0.),(-205.,-20.),(-185.,20.)] {
        let mut r=Rider::new(Sport::Ski,x,0.,1675.);
        r.vz=vz;
        assert_eq!(line.posture(&r,0,true,&mut [0.;2]),(0.,0.));
    }
}

#[test]
fn harness_releases_before_snow_and_ski_follows_the_wire() {
    use super::{Seat,Phase,PARK,surface,DT};
    for second in [false,true] {
        for event in [false,true] {
            let mut s=Seat::new(2,if second {1.6}else{-1.6});
            s.run=PARK;s.event.active=event;s.ready();s.begin();
            let mut previous:Option<(bool,[P;5])>=None;
            let mut peak=0_f64;
            let mut contacts=0;
            let mut grinding=0;
            let mut raised=false;
            for i in 0..42000 {
                let z=s.rider.z;
                let jump=if event {z>=1812. && !raised}else{i==1};
                raised|=jump;
                s.input=super::Input{turn:0.,lean:if event && z<1090. {1.}else{0.},jump};
                s.tick(false);
                let r=&s.rider;
                let snow=surface(r.x,r.z,false);
                let mut grade=[snow.dx,snow.dz];
                let (air,wire)=s.flight.posture(r,&mut grade);
                let motion=Motion{wire,rail:s.flight.rail,saddle:s.event.tow.bend,correcting:s.event.tow.roll_rate/3.,
                    posture:Some((air,0.)),pull:s.flight.pull,sail:s.flight.sail.shape,toggle:s.flight.toggle,
                    hang:s.flight.harness.sample,luff:s.flight.sail.luff,load:s.flight.sail.load,
                    speed:Some(s.balance.speed),balance:Some(s.balance.pose),..Default::default()};
                let pose=compute_pose(r,second,grade,s.ticks as f64*DT,motion);
                let origin=P(r.x,r.y,r.z);
                let q=[pose.pelvis_pos,pose.head_pos,pose.ski_origin[0],pose.hand[0],pose.hand[1]].map(|p|p.sub(origin));
                if let Some((ground,last))=previous && ground!=r.grounded {
                    for (a,b) in q.into_iter().zip(last) {peak=peak.max(a.sub(b).len());}
                    if r.grounded {contacts+=1;}
                }
                previous=Some((r.grounded,q));
                if s.event.riding && s.event.cable_metres>10. {
                    grinding+=1;
                    let support=usize::from(second);
                    let base=pose.ski_origin[support];
                    let top=s.event.tow.point(base.2);
                    assert!((base.0-top.x).abs()<0.01);
                    assert!((base.1-top.y-0.028).abs()<0.01);
                    let rail=s.event.tow.direction(r.z).unit();
                    assert!(pose.ski_b[support].f.dot(P(rail.x,rail.y,rail.z))>0.999);
                    assert!(pose.ski_origin[1-support].1>base.1+0.15);
                    assert!(pose.hand[1].sub(pose.hand[0]).len()>1.);
                }
                if s.phase!=Phase::Riding {break}
            }
            assert_eq!(s.phase,Phase::Finish);
            assert!(contacts>0 && (!event || grinding>500));
            println!("wing {event} seat {second} peak {peak} contacts {contacts} grind {grinding}");
            assert!(peak<0.05);
        }
    }
}

#[test]
fn steering_changes_hands_before_the_bank_and_full_flare_is_symmetric() {
    let mut s=super::Seat::new(2,0.);
    s.rider.grounded=false;
    s.rider.wing=1.;
    let pose=|s:&super::Seat|compute_pose(&s.rider,false,[0.;2],0.,Motion{
        pull:s.flight.pull,toggle:s.flight.toggle,..Default::default()
    });
    let rest=pose(&s);
    for (turn,ticks,low) in [(1.,15,1),(-1.,30,0)] {
        // Keep the bank on the previous side throughout the reversal.
        s.rider.edge= -turn*0.35;
        for _ in 0..ticks {
            s.flight.controls(&s.rider,&mut super::Input{turn,..Default::default()},5000.);
        }
        let p=pose(&s);
        assert!(p.brake_pull[low]>0.8 && p.brake_pull[1-low]==rest.brake_pull[1-low]);
        assert!(p.hand[low].1<p.hand[1-low].1);
    }
    for _ in 0..170 {
        s.flight.controls(&s.rider,&mut super::Input{lean:-1.,turn:1.,jump:false},5000.);
    }
    assert_eq!(pose(&s).brake_pull,[1.;2]);
    let mut previous=0.;
    for i in 0..=32 {
        let u=f64::from(i)/32.;
        let curl=brake_fan([1.;2],u);
        assert!(curl>=previous && curl==brake_fan([1.;2],-u));
        assert_eq!(brake_fan([0.,1.],u),brake_fan([1.,0.],-u));
        assert_eq!(brake_fan([0.;2],u),0.);
        previous=curl;
    }
}

#[test]
fn wing_tips_fold_first_and_the_last_ribs_fit_inside_the_pack() {
    let r=Rider::new(Sport::Wing,0.,0.,0.);
    for second in [false,true] {
        let p=compute_pose(&r,second,[0.,-0.31],0.,Motion::default());
        let pack=p.torso_b.map(p.pelvis_pos,0.,0.305,-0.178);
        let high=p.torso_b.map(pack,0.,2.,-1.);
        let folded=|w,rib| {
            let mut ring=[high;8];
            gather_rib(&p,&mut ring,w,rib,(rib as f64-16.)/16.);
            ring
        };
        assert!(folded(0.32,0)[0].sub(pack).len()<folded(0.32,16)[0].sub(pack).len());
        for rib in 0..=32 {
            let mut prev=folded(1.,rib);
            assert_eq!(prev[0].sub(high).len(),0.);
            for tick in 1..=74 {
                let ring=folded(1.-tick as f64*1.6*super::DT,rib);
                for (a,b) in ring.into_iter().zip(prev) {
                    assert!(a.sub(b).len()<0.15);
                }
                prev=ring;
            }
            for point in prev {assert!(point.sub(pack).len()<0.118);}
        }
    }
}

#[test]
fn running_steel_stays_on_the_local_plane_forward_and_switch() {
    for sport in [Sport::Board,Sport::Ski] {
        for second in [false,true] {
            for yaw in [0.,PI] {
                for grade in [[0.,0.],[0.68,-0.51],[-0.75,-0.63]] {
                    let mut r=Rider::new(sport,11.,40.,-12.);
                    r.vz=26.;r.yaw=yaw;
                    let feet=P(r.x,r.y,r.z);
                    for step in -24..=24 {
                        r.edge=f64::from(step)/24.;
                        let p=compute_pose(&r,second,grade,0.,Motion{reverse:reverse(yaw),..Default::default()});
                        let check=|b:Basis,o:P,stations:&[(f64,f64,f64,f64)]| {
                            let mut low=f64::INFINITY;
                            for &(z,w,y,_) in stations {
                                for x in [-w,w] {
                                    let h=b.map(o,x,y,z).sub(feet).dot(p.slope_b.u);
                                    low=low.min(h);
                                }
                            }
                            assert!((low-0.004).abs()<1e-8,"{sport:?} {grade:?} edge {} low {low}",r.edge);
                        };
                        if sport==Sport::Board {
                            check(p.board_b,p.board_origin,&edge::BOARD);
                            for i in 0..2 {
                                let b=p.foot_b[i];
                                for x in [-0.0448,0.0448] {
                                    let toe=b.map(p.ankle[i],x,0.006-BOARD_ANKLE,BOARD_TOE);
                                    assert!(toe.sub(feet).dot(p.slope_b.u)>0.);
                                }
                            }
                        }else{
                            for i in 0..2 {check(p.ski_b[i],p.ski_origin[i],&edge::SKI);}
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_loaded_turn_extends_the_outside_leg_and_unloads_on_release() {
    for gear in [Sport::Ski,Sport::Board] {
        for second in [true,false] {
            for sign in [-1.,1.] {
                let ride=|force:f64,skid:f64| {
                    let mut r=Rider::new(gear,0.,0.,0.);
                    r.edge=0.89*sign;r.vz=22.;r.skid=skid;r.lateral_g=sign*force;
                    let mut b=Balance::default();
                    for _ in 0..100 {b.step(&r,0.);}
                    compute_pose(&r,second,[0.,0.],0.,Motion{balance:Some(b.pose),..Default::default()})
                };
                let bite=ride(1.05,0.);
                let slip=ride(1.05,2.);
                let loose=ride(0.,0.);
                let hip=|p:&Pose|p.pelvis_pos.0*sign;
                assert!(hip(&bite)>hip(&slip)+0.06 && hip(&slip)>hip(&loose)+0.03);
                assert!(bite.pelvis_pos.1+0.06<loose.pelvis_pos.1);
                if gear==Sport::Ski {
                    let outside=usize::from(sign<0.);
                    let leg=|i:usize|bite.hip[i].sub(bite.ankle[i]).len();
                    assert!(leg(outside)>leg(1-outside)+0.04 && leg(outside)<0.86);
                }
            }
        }
    }
}

#[test]
fn the_free_rail_lifts_in_a_straight_glide_without_steering_or_losing_the_bindings() {
    for second in [false,true] {
        for switch in [false,true] {
            let mut r=Rider::new(Sport::Board,0.,0.,0.);
            let mut glide=edge::Glide::default();
            glide.step(&r,second,switch,0.);
            assert_eq!(glide.offset(&r),0.);
            r.vz=14.;
            let straight=r;
            for _ in 0..90 {glide.step(&r,second,switch,0.);}
            assert_eq!(r,straight);
            let cant=glide.offset(&r);
            let angle=if switch {PI}else{0.};
            r.yaw=angle;
            let motion=Motion{cant,reverse:reverse(angle),..Default::default()};
            let p=compute_pose(&r,second,[0.,-0.342],0.,motion);
            let heel=if second {1.}else{-1.};
            let height=|x|p.board_b.map(p.board_origin,x,0.,0.46).dot(p.slope_b.u);
            let loaded=height(heel*0.142);
            let free=height(-heel*0.142);
            assert!((loaded-0.004).abs()<1e-7 && (0.033..0.038).contains(&free),"{second} {switch} {loaded} {free}");
            let (shift,width)=edge::cut(&r,cant,0.);
            assert!(cant*shift>0. && shift.abs()>0.12 && width<0.35);
            for i in 0..2 {
                let z=if (i==0)^second {0.265}else{-0.265};
                let socket=p.board_b.map(p.board_origin,0.,0.105,z);
                assert!(socket.sub(p.ankle[i]).len()<1e-7);
            }
            // Sustained lateral support takes the other rail. Releasing
            // the thumb keeps that rail engaged until the rider stops.
            r.lateral_g= -cant.signum()*0.16;
            for _ in 0..90 {glide.step(&r,second,switch,0.);}
            r.lateral_g=0.;
            for _ in 0..180 {glide.step(&r,second,switch,0.);}
            assert!(glide.offset(&r)*cant< -0.01);
            r.vz=0.;
            for _ in 0..120 {glide.step(&r,second,switch,0.);}
            assert!(glide.offset(&r).abs()<0.00001);
        }
    }
}

#[test]
fn linked_park_turns_transfer_load_without_an_ankle_or_head_snap() {
    use super::{Seat,Phase,PARK,surface,key,DeviceInput,Device};
    for gear in [0,1] {
        for pad in [false,true] {
            let mut s=Seat::new(gear,if pad {1.6}else{-1.6});
            s.run=PARK;s.ready();s.begin();
            let mut previous:Option<[P;4]>=None;
            let mut loaded=[false;3];
            let mut largest=0_f64;
            let mut last_roll=0_f64;
            let mut crossings=vec![];
            let mut shin_min=[1_f64;2];
            let mut anterior=[0_f64;2];
            let mut carving=[0_f64;3];
            for tick in 0..1165 {
                let segment=match tick {788..863=>Some(0),863..1013=>Some(1),1013..1095=>Some(2),_=>None};
                let turn=match segment {Some(1)=> -1.,Some(_)=>1.,_=>0.};
                s.read(if pad {
                    DeviceInput{device:Device::Pad as u32,left:[turn,0.],..Default::default()}
                }else{
                    let keys=if turn<0. {key::LEFT}else if turn>0. {key::RIGHT}else{0};
                    DeviceInput{device:Device::Keyboard as u32,keys,..Default::default()}
                });
                s.tick(false);
                if tick<735 {continue}
                let r=&s.rider;
                assert!(s.phase==Phase::Riding && r.grounded,"{gear} {pad} {tick}");
                if let Some(i)=segment {
                    let sign=f64::from(turn);
                    loaded[i]|=sign*r.lateral_g>0.3 && sign*s.balance.pose[0]>0.38;
                }
                let plane=surface(r.x,r.z,false);
                let cant=s.wake.glide.offset(r);
                let motion=Motion{balance:Some(s.balance.pose),speed:Some(s.balance.speed),cant,..Default::default()};
                let p=compute_pose(r,pad,[plane.dx,plane.dz],0.,motion);
                for i in 0..2 {
                    let up=p.knee[i].sub(p.ankle[i]).norm();
                    shin_min[i]=shin_min[i].min(up.dot(p.foot_b[i].u));
                    anterior[i]=anterior[i].max(up.dot(p.foot_b[i].f));
                }
                if gear==1 {
                    let roll=(-p.board_b.r.dot(p.slope_b.u)).atan2(p.board_b.u.dot(p.slope_b.u));
                    if (735..788).contains(&tick) {
                        let (shift,width)=edge::cut(r,cant,s.balance.pose[0]);
                        assert!(roll.abs()>0.090 && shift*roll>0. && width<0.5,"{tick} {roll} {shift} {width}");
                    }
                    if let Some(i)=segment {carving[i]=carving[i].max(f64::from(turn)*roll);}
                    if last_roll*roll<0. {crossings.push(tick+1);}
                    if tick>735 {assert!((roll-last_roll).abs()<0.10,"{tick} {last_roll} {roll}");}
                    last_roll=roll;
                }else{assert_eq!(cant,0.);}

                let feet=P(r.x,r.y,r.z);
                let pose=[p.ankle[0],p.ankle[1],p.pelvis_pos,p.head_pos].map(|v|v.sub(feet));
                if let Some(before)=previous {
                    for (a,b) in before.into_iter().zip(pose) {largest=largest.max(a.sub(b).len());}
                }
                previous=Some(pose);
            }
            eprintln!("Park shin {gear} {pad} {shin_min:?} front {anterior:?}");
            assert!(shin_min.into_iter().all(|a|a>0.60));
            assert!(anterior.into_iter().all(|a|a<0.80));
            if gear==1 {
                println!("pad={pad} peak banks {carving:?} changes at {crossings:?}");
                assert!(carving.into_iter().all(|a|a>0.82));
                assert_eq!(crossings.len(),if pad {2}else{3});
                let passes=&crossings[crossings.len()-2..];
                assert!((875..=882).contains(&passes[0]) && (1025..=1032).contains(&passes[1]));
            }
            assert!(loaded.into_iter().all(|v|v),"{gear} {pad} {loaded:?}");
            assert!(largest<0.065,"{gear} {pad} {largest}");
        }
    }
}

#[test]
fn finish_wave_leads_with_the_head_and_keeps_both_bindings_planted() {
    let mut r=Rider::new(Sport::Wing,0.,3.,0.);
    r.grounded=true;
    for side in [-1.,1.] {
        let mut e=super::skyline::Event::default();
        let hand=usize::from(side>0.);
        let at=|wave|compute_pose(&r,side<0.,[0.02,-0.08],0.,Motion{wave,..Default::default()});
        let rest=at([0.;3]);
        let mut prev=rest.hand;
        let mut extent=[f64::INFINITY,f64::NEG_INFINITY];
        for t in 1..=395 {
            e.wave=t;
            let p=at(e.wave_motion(side));
            if t==13 {
                assert!(p.head_b.f.dot(rest.head_b.f)<0.99);
                assert!(p.hand[hand].sub(rest.hand[hand]).len()<1e-7);
            }
            for (i,old) in prev.iter_mut().enumerate() {
                assert!(p.ankle[i].sub(rest.ankle[i]).len()<1e-7);
                assert!((p.knee[i].sub(p.ankle[i]).len()-0.43).abs()<1e-7);
                assert!((p.hip[i].sub(p.knee[i]).len()-0.44).abs()<1e-7);
                assert!((p.hand[i].sub(p.elbow[i]).len()-FOREARM).abs()<1e-7);
                assert!((p.elbow[i].sub(p.shoulder[i]).len()-UPPER_ARM).abs()<1e-7);
                assert!(p.hand[i].sub(*old).len()<0.046,"hand {i} jumped at {t}");
                *old=p.hand[i];
            }
            if (64..=146).contains(&t) {
                let glove=p.hand[hand];
                assert!(glove.1>p.head_pos.1+0.16 && p.hand[1-hand].1<p.shoulder_c.1);
                assert!(p.head_b.f.0*side>0.75 && p.torso_b.f.0*side>0.35);
                extent[0]=extent[0].min(glove.0);
                extent[1]=extent[1].max(glove.0);
            }
            if t>237 {
                assert!(p.hand[hand].sub(rest.hand[hand]).len()<1e-7);
                assert!(p.head_pos.sub(rest.head_pos).len()<1e-7);
            }
        }
        assert!(extent[1]-extent[0]>0.27);
    }
}
