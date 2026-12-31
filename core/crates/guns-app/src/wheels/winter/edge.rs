//! Snow reactions are recorded once by the rider. Keep the visible steel,
//! groove, clothing and pad response tied to the same contact.
use super::spray;
use guns_core::math::{atan2, sin_cos, smoothstep};
use guns_flight::snow::{Rider, Sport};

pub(super) struct Pressure {
    pub gain:f64,
    pub side:f64,
}

pub(super) fn pressure(r:&Rider)->Pressure {
    if !r.grounded || r.fallen {return Pressure {gain:0.,side:0.}}
    let normal=r.normal_g.clamp(0.,3.);
    let lateral=r.lateral_g;
    let gain=(1.+0.84*(normal-1.)+0.14*lateral.abs().min(1.3)).clamp(0.12,1.35);
    // Inclination into the resultant reaction, in the local snow frame.
    // Lead with the edge, then let the actual grip carry the rider inward.
    // Ease off across a skid or a crest with almost no support.
    let angle=(atan2(lateral,normal.max(0.18))/0.94).clamp(-1.,1.);
    let hold=(1.-0.63*spray::skid(r))*smoothstep(normal,0.,0.38);
    let side=0.24*r.edge.clamp(-1.,1.)+0.76*angle*hold*smoothstep(r.speed(),0.6,8.);
    Pressure {gain,side}
}

// Stations shared with the equipment meshes (longitudinal distance,
// half width, rocker above the running surface, thickness), in metres.
pub(super) const SKI: [(f64, f64, f64, f64); 9] = [
    (-0.86, 0.032, 0.071, 0.008),
    (-0.74, 0.056, 0.025, 0.011),
    (-0.56, 0.055, 0.000, 0.013),
    (-0.24, 0.048, 0.004, 0.016),
    (0.00, 0.046, 0.005, 0.017),
    (0.28, 0.049, 0.003, 0.015),
    (0.62, 0.062, 0.000, 0.012),
    (0.82, 0.056, 0.026, 0.009),
    (0.94, 0.022, 0.078, 0.007),
];
pub(super) const BOARD: [(f64, f64, f64, f64); 11] = [
    (-0.78, 0.065, 0.056, 0.009),
    (-0.72, 0.122, 0.026, 0.010),
    (-0.62, 0.145, 0.006, 0.011),
    (-0.44, 0.140, 0.000, 0.012),
    (-0.22, 0.130, 0.003, 0.013),
    (0.00, 0.126, 0.005, 0.014),
    (0.22, 0.130, 0.003, 0.013),
    (0.46, 0.142, 0.000, 0.012),
    (0.64, 0.148, 0.008, 0.011),
    (0.75, 0.125, 0.032, 0.010),
    (0.82, 0.062, 0.068, 0.009),
];

pub(super) fn bank(sport:Sport,edge:f64,pace:f64)->f64 {
    // Board steering already gives an angle in radians. Ease into that
    // angle as the feet stop pivoting and the sidecut takes over.
    let scale=if sport==Sport::Board {0.65+0.35*smoothstep(pace,0.,0.30)}else{0.34+0.44*pace};
    edge.clamp(-1.,1.)*scale
}

// Ease the deck down while it slips. Use the same filtered load as the
// hips so a momentary loss of pressure cannot snap the board flat.
pub(super) fn rolled(sport:Sport,edge:f64,pace:f64,load:f64)->f64 {
    let supported=smoothstep(load.abs()-0.215*edge.abs(),0.015,0.46);
    bank(sport,edge,pace)*if sport==Sport::Board {0.39+0.61*supported}else{1.}
}

// A rider can run straight on a lightly feathered edge. Keep that
// ankle movement separate from steering torque and centrifugal load.
#[derive(Default)]
pub(super) struct Glide {
    pub load:f64,
    side:f64,
    cant:f64,
}
impl Glide {
    pub fn step(&mut self,r:&Rider,goofy:bool,switch:bool,lean:f64) {
        if r.sport!=Sport::Board || r.fallen {
            *self=Self::default();
            return
        }
        let skid=spray::skid(r);
        let target=if r.grounded {
            // Prefer the last turn. A sustained traverse can also load
            // the uphill edge. Start on the heels in either stance.
            if r.edge.abs()>0.018 {self.side=r.edge.signum();}
            else if r.edge.abs()<0.012 && r.lateral_g.abs()>0.09 && skid<0.15 {
                self.side=r.lateral_g.signum();
            }else if self.side==0. {self.side=if goofy^switch {1.}else{-1.};}
            let support=smoothstep(r.normal_g,0.12,0.65)*smoothstep(r.speed(),2.5,8.);
            self.side*0.112*support*(1.-skid)*(1.-smoothstep(-lean,0.15,0.9))
        }else{0.};
        self.cant+=(target-self.cant)*guns_core::math::lag(super::DT,0.085);
    }

    pub fn release(&mut self) {
        self.cant*=1.-guns_core::math::lag(super::DT,0.055);
    }

    // A strong edge takes over directly. During a transfer the old
    // pressure unwinds while the new steel rolls through flat.
    pub fn offset(&self,r:&Rider)->f64 {
        if r.sport!=Sport::Board || r.fallen {return 0.}
        self.cant*(1.-smoothstep(r.edge.abs(),0.,0.21))
    }
}

pub(super) struct Contact {
    pub across:f64,
    pub up:f64,
    rail:f64,
}

// Positive roll puts the right rail down. Keep its support point fixed
// laterally and put the lowest rocker station just clear of the surface.
pub(super) fn sole(sport:Sport,angle:f64)->Contact {
    let profile=if sport==Sport::Board {&BOARD[..]}else{&SKI[..]};
    let (s,c)=sin_cos(angle);
    let mut low=f64::NEG_INFINITY;
    let mut rail=0_f64;
    let mut across=0.;
    for &(_,w,y,_) in profile {
        let depth=w*s.abs()-y*c;
        if depth>low || (depth==low && w>rail.abs()) {
            low=depth;
            rail=w*angle.signum();
            across=rail*(1.-c)-y*s;
        }
    }
    Contact {across,up:low+0.004,rail}
}

pub(super) fn cut(r:&Rider,cant:f64,load:f64)->(f64,f64) {
    let pace=smoothstep(r.speed(),1.5,25.);
    let angle=rolled(r.sport,r.edge,pace,load)+cant;
    let full=if r.sport==Sport::Board {0.13}else{0.23};
    let bite=smoothstep(angle.abs(),0.,full)*smoothstep(r.speed(),0.6,6.)*(1.-spray::skid(r));
    let narrow=if r.sport==Sport::Board {0.78}else{0.55};
    (sole(r.sport,angle).rail*bite,1.-narrow*bite)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gentle_input_can_change_the_edge_and_a_slip_releases_it() {
        let mut r=Rider::new(Sport::Board,0.,0.,0.);
        r.vz=13.;
        let mut rail=Glide::default();
        for _ in 0..90 {rail.step(&r,false,false,0.);}
        assert!(rail.offset(&r)< -0.10);
        r.edge=0.035;
        for _ in 0..90 {rail.step(&r,false,false,0.);}
        assert!(rail.offset(&r)>0.09 && cut(&r,rail.offset(&r),pressure(&r).side).0>0.11);
        r.edge=0.;
        r.skid=2.;
        for _ in 0..90 {rail.step(&r,false,false,0.);}
        assert!(rail.offset(&r).abs()<0.0001 && cut(&r,rail.offset(&r),pressure(&r).side)==(0.,1.));
    }

    #[test]
    fn contact_reverses_with_grip_and_empties_in_flight() {
        for sport in [Sport::Ski,Sport::Board] {
            let mut r=Rider::new(sport,0.,0.,0.);
            r.vz=23.;
            assert_eq!(pressure(&r).gain,1.);
            assert_eq!(cut(&r,0.,pressure(&r).side),(0.,1.));
            r.edge=0.8;r.lateral_g=0.95;
            let right=pressure(&r);
            let (x,width)=cut(&r,0.,pressure(&r).side);
            assert!(x>0.05 && width<0.5 && right.side>0.65);
            r.edge= -r.edge;r.lateral_g= -r.lateral_g;
            assert_eq!(cut(&r,0.,pressure(&r).side),(-x,width));
            assert_eq!(pressure(&r).side,-right.side);
            r.edge=0.8;
            assert!(pressure(&r).side<0.);
            r.skid=3.;
            assert_eq!(cut(&r,0.,pressure(&r).side),(0.,1.));
            r.normal_g=0.01;
            assert!(pressure(&r).side.abs()<0.25);
            r.normal_g=9.;
            assert_eq!(pressure(&r).gain,1.35);
            r.grounded=false;
            assert_eq!(pressure(&r).gain,0.);
            assert_eq!(pressure(&r).side,0.);
        }
    }
}
