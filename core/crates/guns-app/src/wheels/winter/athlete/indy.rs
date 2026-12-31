//! An Indy pinches the toe edge between the bindings. Both gloves use
//! the same wrist, knuckle, fingertip and thumb stations in both views.
use super::*;

#[derive(Clone,Copy,Default)]
pub(super) struct Hold {
    fold:f64,
    pub(super) pressure:f64,
}

const Z:f64= -0.132;

pub(super) fn wrist(board:Basis,base:P,side:f64)->P {
    let (a,w,h,_)=edge::BOARD[4];
    let (b,v,g,_)=edge::BOARD[5];
    let t=(Z-a)/(b-a);
    board.map(base,side*(w+t*(v-w)+0.016),h+t*(g-h)+0.059,Z)
}

impl Hold {
    pub(super) fn new(fold:f64,m:Motion)->Self {
        if !matches!(m.grip,Grip::Standard) || fold<=0. {return Self::default()}
        // The edge enters an open hook. The last few ticks load the
        // pads. On release the pads part before the elbow rises.
        let need=m.grip.ticks();
        let load=smooth01(f64::from(m.held.unwrap_or(need)),f64::from(need-5),f64::from(need));
        let pressure=load*smooth01(m.reach,0.82,1.)*smooth01(fold,0.88,1.);
        Self{fold,pressure}
    }

    pub(super) fn hand(self,p:&Pose,i:usize)->f64 {
        if i==usize::from(p.stance_sign>0.) {smooth01(self.fold,0.,0.91)}else{0.}
    }

    // Clear the steel sideways before lifting. A straight line to the
    // shoulder drags the returning finger pads through the running base.
    pub(super) fn target(self,board:Basis,base:P,side:f64)->P {
        let out=0.050*(1.-smooth01(self.fold,0.903,1.));
        wrist(board,base,side).add(board.r.mul(side*out))
    }

    pub(super) fn reach(self,joint:(P,P,P,Basis),board:Basis,side:f64)->(P,P,P,Basis) {
        if self.fold==0. {return joint}
        let (shoulder,elbow,wrist,palm)=joint;
        // Clear the knee on the toe side. The back of the hand faces
        // out, thumb towards the nose. The forearm continues down to it.
        let over=board.vec(side,0.32,0.22);
        let (high,_)=solve_ik(shoulder,wrist,UPPER_ARM,FOREARM,over);
        let bend=elbow.lerp(high,self.fold).sub(shoulder);
        let (elbow,wrist)=solve_ik(shoulder,wrist,UPPER_ARM,FOREARM,bend);
        let grip=board.rot_u(side*PI*0.5).rot_r(PI*0.5);
        (shoulder,elbow,wrist,palm.blend(grip,smooth01(self.fold,0.,0.91)))
    }

    // Cross sections in the plane of the hook, measured from the wrist.
    // y is out across the toe edge and z is down through the laminate.
    pub(super) fn fingers(self)->[(f64,f64);5] {
        let open=1.-self.pressure;
        [(0.017,0.042),(0.014,0.063),(0.000,0.075+0.006*open),
            (-0.022,0.0675+0.010*open),(-0.036,0.0665+0.014*open)]
    }

    pub(super) fn thumb(self)->[(f64,f64,f64);5] {
        let open=1.-self.pressure;
        [(0.016,0.001,0.010),(0.038,-0.014,0.021),(0.042,-0.032,0.029-0.006*open),
            (0.032,-0.046,0.031-0.010*open),(0.022,-0.053,0.031-0.012*open)]
    }
}
