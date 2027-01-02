//! Seated and standing guests share the same boots, mitts and helmets.
use super::{Ink,knit,Solid,Shape,Stuff,ink,own,BLACK,IRON};

// Bevel the front of the cushion and roll the upholstery over the back.
fn chair(m:&mut Solid) {
    let pad = ink([0.075,0.109,0.155],Stuff::Dull);
    let piping = ink([0.37,0.025,0.012],Stuff::Dull);
    let mut cushion = |section:[(f32,f32);6],y,z,edge| {
        let middle = [0.,y,z];
        for x in [-1.34,1.34] {
            m.face(&section.map(|(y,z)| [x,y,z]),middle,&BLACK);
        }
        for i in 0..6 {
            let (y,z) = section[i];
            let (u,v) = section[(i+1)%6];
            m.face(&[[-1.34,y,z],[1.34,y,z],[1.34,u,v],[-1.34,u,v]],middle,
                if i==edge { &piping } else if i==5 { &BLACK } else { &pad });
        }
    };
    cushion([(0.94,-0.37),(1.08,-0.37),(1.08,0.32),(1.03,0.39),(0.96,0.39),(0.91,0.31)],1.,0.,2);
    cushion([(1.14,-0.20),(1.56,-0.29),(1.63,-0.34),(1.63,-0.44),(1.56,-0.48),(1.14,-0.39)],1.38,-0.34,3);
    // Thin steel rails share their ends at each joint.
    let mut rail = |a:[f32;3],b:[f32;3],r:f32| {
        let ring = |[x,y,z]:[f32;3]| {
            [(0.,r),(-0.866*r,-0.5*r),(0.866*r,-0.5*r)].map(|(u,v)| {
                if a[0]!=b[0] { [x,y+u,z+v] } else if a[1]==b[1] { [x+u,y+v,z] } else { [x+u,y,z+v] }
            })
        };
        let (p,q) = (ring(a),ring(b));
        for i in 0..3 {
            let j = (i+1)%3;
            m.face(&[p[i],q[i],q[j],p[j]],a,&IRON);
        }
    };
    rail([0.,2.8,0.],[0.,4.28,0.],0.095);
    for x in [-1.32,1.32] {
        rail([x,1.,-0.31],[x,2.8,0.],0.061);
        rail([x,1.51,-0.24],[x,1.51,0.55],0.046);
        rail([x,0.03,0.49],[x,1.51,0.55],0.039);
    }
    for (y,z,r) in [(2.8,0.,0.063),(1.51,0.55,0.046),(0.03,0.49,0.051)] {
        rail([-1.35,y,z],[1.35,y,z],r);
    }
}

fn jacket(m:&mut Solid, at:[f32;3], coat:Ink, sides:u32) {
    let [x,y,z] = at;
    let panel = Ink { color:coat.color.map(|c| c*0.37), ..coat };
    let first = m.corners.len();
    // Turn the same smooth tubes as a pedestrian upright, leaving room for the arms.
    m.tube(&[[0.,0.,0.21,0.16],[0.41,-0.10,0.237,0.166],[0.57,-0.13,0.142,0.122]],
        sides,|t,_| if t>0.49 { panel } else { coat });
    m.tube(&[[0.54,-0.145,0.105,0.107],[0.72,-0.16,0.155,0.148],
        [0.83,-0.15,0.153,0.148],[0.897,-0.15,0.073,0.081]],sides,
        |t,_| if t>0.5 { ink([0.81,0.86,0.89],Stuff::Paint) } else { BLACK });
    for c in &mut m.corners[first..] {
        let [a,b,d] = c.at;
        c.at = [x+a,y+d,z-b];
        let [a,b,d,k] = c.normal;
        c.normal = [a,d,-b,k];
    }
    let lens = ink([0.78,0.32,0.047],Stuff::Paint);
    for sign in [-1.,1.] {
        let edge = x+sign*0.139;
        m.face(&[[x,y+0.69,z+0.319],[edge,y+0.7,z+0.229],[edge,y+0.78,z+0.229],[x,y+0.79,z+0.319]],
            [x,y+0.74,z+0.16],&lens);
    }
}

pub(super) fn model(shape:Shape, near:bool) -> Solid {
    let mut m = Solid::at([0.;3]);
    let red = ink([0.85,0.055,0.012],Stuff::Paint);
    let gold = ink([1.,0.46,0.025],Stuff::Dull);
    let blue = ink([0.015,0.34,0.65],Stuff::Dull);
    if shape==Shape::SkiWalk {
        let mut walker = super::person(near);
        walker.moves(super::Joint::Fixed);
        for x in [0.19,0.27] {
            let edge = [[x-0.034,1.67,-0.97],[x-0.034,1.33,0.91],[x+0.034,1.33,0.91],[x+0.034,1.67,-0.97]];
            walker.face(&edge,[x,1.,0.],&red);
            walker.face(&edge,[x,2.,0.],&gold);
            walker.sheet(&[edge[1],edge[2],[x,1.43,1.04]],&red);
        }
        return walker;
    }
    if shape==Shape::PowderTurn {
        let snow = ink([0.89,0.96,1.],Stuff::Dull);
        for i in 0..if near { 14 } else { 6 } {
            let t = i as f32/14.;
            let a = [1.32*t-0.66,0.02,-0.19];
            let b = [a[0]*1.3,0.08+0.38*(1.-a[0].abs())*((i*7%5) as f32/5.),-0.45-t*0.2];
            m.limb(a,b,[0.052;2],&snow);
        }
        return m;
    }
    let seated = matches!(shape,Shape::SkiChair|Shape::SkiPair);
    let board = shape==Shape::Boarder;
    if seated {
        chair(&mut m);
        if shape==Shape::SkiChair { return m; }
    }
    for i in 0..if seated { 2 } else { 1 } {
        let x = if seated { f32::from(i as u8)-0.5 } else { 0. };
        let coat = if !seated { own(1.,Stuff::Dull) } else if i==0 { gold } else { blue };
        let z = if seated { 0. } else { -0.13 };
        let y = if seated { 1.17 } else { 0.77 };
        let close = near && !seated;
        jacket(&mut m,[x,y,z],coat,if close { 9 } else if near { 5 } else { 4 });
        let pants = ink([0.032,0.046,0.079],Stuff::Dull);
        for sign in [-1.,1.] {
            let foot = x+sign*if board { 0.29 } else { 0.15 };
            let toe = if seated { 0.6 } else { 0. };
            let knee = [foot,if seated { y } else { 0.5 },toe+0.14];
            if close {
                knit(&mut m,&[[0.15,foot,toe,0.082],[0.28,foot,toe+0.05,0.096],
                    [0.51,foot,toe+0.14,0.104],[0.79,x+sign*0.11,z,0.117]],7,pants);
            } else {
                m.limb([x+sign*0.11,y,z],knee,[0.094,0.08],&pants);
                m.limb(knee,[foot,0.13,toe],[0.08,0.068],&pants);
            }
            m.block([foot-0.076,0.05,toe-0.115],[foot+0.076,0.23,toe+0.19],&BLACK);
            if !board {
                m.sheet(&[[foot-0.052,0.045,toe-0.76],[foot+0.052,0.045,toe-0.76],
                    [foot+0.052,0.045,toe+0.84],[foot-0.052,0.045,toe+0.84]],&red);
                m.sheet(&[[foot-0.052,0.045,toe+0.84],[foot+0.052,0.045,toe+0.84],[foot,0.13,toe+0.98]],&red);
            }
            let hand = [x+sign*0.36,y+0.16,0.43];
            if close {
                knit(&mut m,&[[hand[1],hand[0],0.43,0.073],[y+0.28,x+sign*0.32,0.15,0.083],
                    [y+0.47,x+sign*0.21,z+0.1,0.092],[y+0.52,x+sign*0.19,z+0.1,0.054]],7,coat);
            } else {
                m.limb([x+sign*0.20,y+0.47,z+0.1],hand,[0.078,0.055],&coat);
            }
            if near { m.limb(hand,[hand[0],hand[1]-0.074,0.53],[0.072,0.053],&BLACK); }
            if !seated && !board { m.limb(hand,[x+sign*0.52,0.04,-0.53],[0.016;2],&IRON); }
        }
        if board { m.block([-0.8,0.,-0.15],[0.8,0.06,0.15],&gold); }
    }
    m
}
