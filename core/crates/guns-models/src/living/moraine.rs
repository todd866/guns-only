//! Tracked coast rover and its mechanical shore party. Metres, nose along z.
use super::{Joint, Solid, Ink, Stuff, ink, own, BODY, BLACK, IRON};

const DARK: Ink = own(0.42,Stuff::Paint);
const LIGHT: Ink = ink([0.85,0.74,0.42],Stuff::Paint);
const EYE: Ink = ink([0.16,0.86,1.0],Stuff::Tube);
const RED: Ink = ink([1.,0.08,0.02],Stuff::Tube);
const STEEL: Ink = ink([0.27,0.29,0.28],Stuff::Brushed);

pub fn hull(near:bool) -> Solid {
    let mut s = Solid::default();
    s.tube(&[[-3.19,0.94,1.05,0.45],[-2.8,0.92,1.43,0.67],[1.94,0.92,1.43,0.67],
        [3.29,0.88,1.28,0.20]],8,|_,y|if y>0. { BODY } else { DARK });
    for sign in [-1.,1.] {
        let x = sign*1.33;
        s.block([x-0.30,0.,-2.74],[x+0.30,0.11,2.74],&BLACK);
        s.block([x-0.30,0.72,-3.07],[x+0.30,0.91,3.07],&BLACK);
        s.block([x-0.36,0.94,-3.15],[x+0.36,1.22,3.15],&DARK);
        for i in 0..6 {
            let z = -2.94+i as f32*0.98;
            s.block([x-0.34,0.84,z],[x+0.34,1.38,z+0.94],if i==4 { &LIGHT } else { &BODY });
        }
        for end in [-1.,1.] {
            let z = end*2.85;
            s.block([x-0.29,0.24,z-0.19],[x+0.29,0.8,z+0.19],&BLACK);
            s.block([x-0.22,1.03,end*3.16-0.04],[x+0.22,1.16,end*3.16+0.04],if end<0. { &RED } else { &EYE });
        }
        if near {
            for i in 0..6 {
                let z = -2.8+i as f32*0.16;
                s.block([x*0.45-0.35,1.54,z],[x*0.45+0.35,1.59,z+0.08],&IRON);
            }
            s.block([x*0.66-0.1,0.68,-3.31],[x*0.66+0.1,1.18,-3.19],&STEEL);
        }
    }
    s
}

pub fn bogies(near:bool) -> Solid {
    let mut s = Solid::default();
    s.wheels(&[-2.34,-1.56,-0.78,0.,0.78,1.56,2.34],0.39,1.56,0.48,if near { 12 } else { 6 });
    s
}

// One run per side. Move the belt by one link pitch before wrapping.
pub fn links() -> Solid {
    let mut s = Solid::default();
    for i in 0..28 {
        let z = -2.61+i as f32*0.19;
        s.block([-0.32,0.03,z],[0.32,0.14,z+0.08],&IRON);
    }
    s
}

pub fn turret(near:bool) -> Solid {
    let mut s = Solid::default();
    s.tube(&[[-1.75,0.54,0.86,0.32],[-1.3,0.55,1.30,0.55],[0.44,0.55,1.25,0.55],
        [1.25,0.52,0.56,0.33]],8,|_,y| if y>0. { BODY } else { DARK });
    s.block([-0.84,0.95,-0.8],[-0.29,1.4,-0.24],&IRON);
    s.block([-0.79,1.08,-0.23],[-0.34,1.32,-0.21],&EYE);
    s.block([-0.8,0.32,-1.85],[0.8,0.76,-1.74],&BLACK);
    s.block([-0.6,0.49,-1.86],[0.6,0.58,-1.85],&EYE);
    for sign in [-1.,1.] {
        let x = sign*1.11;
        s.block([x-0.19,0.22,-1.21],[x+0.19,0.79,0.37],&BODY);
        s.block([x-0.2,0.21,-0.17],[x+0.2,0.80,0.03],&LIGHT);
        if near {
            s.block([x*0.68-0.013,0.9,-1.19],[x*0.68+0.013,2.02+sign*0.27,-1.16],&IRON);
            for i in 0..5 {
                let z = -1.24+i as f32*0.2;
                s.block([x-0.12,0.8,z],[x+0.12,0.91,z+0.14],&STEEL);
            }
        }
    }
    s
}

pub fn barrel(near:bool) -> Solid {
    let mut s = Solid::default();
    for (z,end,r,paint) in [(-0.3,0.62,0.27,BODY),(0.62,2.85,0.115,IRON),(1.14,1.6,0.16,DARK),
            (2.85,3.32,0.17,BODY),(3.32,3.4,0.17,LIGHT),(3.4,3.41,0.12,BLACK)] {
        s.tube(&[[z,0.,r,r],[end,0.,r,r]],if near { 12 } else { 6 },|_,_|paint);
    }
    s
}

pub fn drone(near:bool) -> Solid {
    let mut s = Solid::default();
    s.tube(&[[-0.64,0.,0.16,0.12],[0.,0.,0.42,0.28],[0.54,0.,0.27,0.19]],8,|_,_|BODY);
    s.block([-0.2,-0.08,0.54],[0.2,0.08,0.56],&RED);
    for z in [-0.42,0.42] {
        s.block([-0.89,-0.03,z-0.07],[0.89,0.06,z+0.07],&IRON);
        for x in [-0.87,0.87] {
            s.block([x-0.1,-0.12,z-0.1],[x+0.1,0.13,z+0.1],&BODY);
            s.block([x-0.36,0.14,z-0.04],[x+0.36,0.16,z+0.04],&BLACK);
            if near { s.block([x-0.04,0.14,z-0.36],[x+0.04,0.16,z+0.36],&BLACK); }
        }
    }
    s
}

pub fn marine(near:bool) -> Solid {
    let mut s = Solid::default();
    s.block([-0.29,0.86,-0.17],[0.29,1.52,0.21],&BODY);
    s.block([-0.23,1.1,-0.32],[0.23,1.57,-0.17],&IRON);
    s.block([-0.18,1.57,-0.14],[0.18,1.94,0.20],&DARK);
    s.block([-0.16,1.72,0.2],[0.16,1.81,0.22],&EYE);
    s.block([-0.17,1.35,-0.34],[0.17,1.42,-0.32],&EYE);
    for side in [-1.,1.] {
        let (x,z) = (side*0.18,side*0.12);
        s.moves(Joint::Leg { hip:[x,0.93,z],late:if side>0. { 0.5 } else { 0. } });
        s.block([x-0.10,0.08,z-0.1],[x+0.10,0.93,z+0.1],&IRON);
        s.block([x-0.13,0.,z-0.16],[x+0.13,0.18,z+0.22],&BLACK);
        if near { s.block([x-0.13,0.21,z-0.14],[x+0.13,0.54,z+0.15],&BODY); }
        s.moves(Joint::Arm { from:[x*2.,1.46,0.],right:side>0. });
        s.block([x*2.-0.09,0.85,-0.1],[x*2.+0.09,1.52,0.1],&IRON);
        s.block([x*2.-0.14,1.29,-0.18],[x*2.+0.14,1.58,0.18],&BODY);
        if near {
            s.block([x*2.-0.15,1.37,-0.19],[x*2.+0.15,1.43,0.19],&LIGHT);
        }
    }
    s
}
