//! Fit the authored right sleeve to either solved arm. The rest pose is
//! a T with its shoulder at (205,0,470) mm and its elbow at (495,0,470).
use super::*;

const STATIONS:[i16;8]=[98,166,240,312,403,495,587,646];
pub(super) const CAP:[f64;4]=[-1.,-39./107.,35./107.,1.];

pub(super) fn hand(out:P,b:Basis)->f64 {
    out.cross(b.f).dot(b.u).signum()
}

// A reflected sleeve changes vertex order as well as vertical direction.
// Keep the original winding and UV seam on the forward meridian.
fn point(row:usize,i:usize,hand:f64)->[f64;3] {
    let col=if hand<0. {(8-i)%8}else{i};
    let [x,y,z]=local(pattern::SLEEVE[row][col]);
    [x-f64::from(STATIONS[row])*0.001,y,(z-0.470)*hand]
}

impl Bend {
    // Bend only the component that runs into the crook. Limit it to a
    // fraction of the radius of curvature, leaving the side panels free
    // to retain the volume and bias of their individual pattern points.
    pub(super) fn garment(&self,joint:P,row:usize,hand:f64)->[P;8] {
        let (s,span,keep)=if row<4 {(CAP[row],SHOULDER_SPAN,0.42)}
            else {(row as f64-5.,ELBOW_SPAN,0.77)};
        let (t,inside,rx,ry)=self.frame(s);
        let c=self.center(joint,span,s);
        let curvature=self.tan_a/(INNER_LIMIT*span);
        let extra=keep*span*self.flex/(1.+self.cos_a)*(1.-s*s);
        let inflate=1.+0.045*self.flex*(1.-s*s);
        std::array::from_fn(|i|{
            let [bias,y,z]=point(row,i,hand);
            let radial=rx.mul(y).add(ry.mul(z));
            let inward=radial.dot(inside);
            let limit=inward.max(0.)*curvature;
            let shrink=1./(1.+limit*limit).sqrt();
            let outer=smooth01(-inward,0.,if row<4 {0.080}else{0.057});
            let depth=inward*shrink-extra*outer;
            let cross=radial.sub(inside.mul(inward));
            c.add(cross.mul(inflate)).add(inside.mul(depth)).add(t.mul(bias*shrink))
        })
    }
}

pub(super) fn sleeve_head(sh:P,upper:P,out:P,b:Basis)->(Bend,[[P;8];4]) {
    let mut shoulder=Bend::new(out,upper,b.f);
    // Parallel transport keeps the armhole grain fixed as the arm passes
    // straight forward. The elbow starts in the same frame.
    shoulder.roll=0.;
    let hand=hand(out,b);
    let mut rows=std::array::from_fn(|i|shoulder.garment(sh,i,hand));
    let raised=smooth01(upper.dot(b.u),-0.94,0.55);
    for (i,row) in rows.iter_mut().enumerate().take(3).skip(1) {
        let c=shoulder.center(sh,SHOULDER_SPAN,CAP[i]);
        for pt in row {
            let high=smooth01(pt.sub(c).dot(b.u),-0.026,0.062);
            *pt=pt.add(b.f.mul(0.008*raised*high*shoulder.flex));
        }
    }
    (shoulder,rows)
}

pub(super) fn elbow_folds(bend:&Bend,el:P,hand:f64)->[[P;8];3] {
    let flex=smooth01(bend.flex,0.09,0.73);
    std::array::from_fn(|i|{
        let s=i as f64-1.;
        let mut ring=bend.garment(el,i+4,hand);
        let (_,inside,_,_)=bend.frame(s);
        let centre=bend.center(el,ELBOW_SPAN,s);
        let gain=if i==1 {-0.20}else{0.11-0.025*s};
        for pt in &mut ring {
            let arm=pt.sub(centre);
            let gather=smooth01(arm.dot(inside),-0.031,0.017);
            *pt=pt.add(arm.mul(gain*flex*gather));
        }
        ring
    })
}

pub(super) fn forearm(bend:&Bend,el:P,ha:P,hand:f64)->[P;8] {
    let centre=el.lerp(ha,0.151/FOREARM);
    let t=ha.sub(el).norm();
    std::array::from_fn(|i|{
        let [bias,y,z]=point(7,i,hand);
        centre.add(bend.rx1.mul(y)).add(bend.ry1.mul(z)).add(t.mul(bias))
    })
}
