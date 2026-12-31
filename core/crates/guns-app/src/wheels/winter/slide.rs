//! Preserve a real landing on the piste. Crossing a timing stripe or
//! leaving the trail on one's side still goes back to the checkpoint.
use super::*;
use guns_core::math::{atan2,lag,smoothstep,wrap_pi};

pub(super) fn fall_side(r:&Rider,spin:f64,lane:f64)->f64 {
    let across=park::error(spin+park::drift(r,spin));
    // Use the caught edge on a sideways landing. With both skis
    // pointing down the hill the lateral slip chooses the low hand.
    let right=V3::UP.cross(V3::from_heading(r.yaw,0.));
    let slip=right.dot(v3(r.vx,r.vy,r.vz));
    if across.abs()>0.12 {-across.signum()}
    else if slip.abs()>0.35 {slip.signum()}
    else if r.edge.abs()>0.06 {r.edge.signum()}
    else if lane>0. {1.}else{-1.}
}

impl Seat {
    pub(super) fn open_landing(&self)->bool {
        let r=&self.rider;
        if self.gear>=2 || self.run==PARK || self.event.active || self.boxes.active ||
            !r.fallen || !r.grounded || r.vz<0. {return false}
        // Stay inside the normal checkpoint corridor. A rider may
        // slide over a slalom gate, never through the finish or a drop.
        if !(RUNS[self.run].2-1.0..ENDS[self.run]-4.).contains(&r.z) ||
            (r.x-line(self.run,r.z)).abs()>=48. {return false}
        let snow=surface(r.x,r.z,false);
        snow.dx*snow.dx+snow.dz*snow.dz<=1. && (r.y-snow.height).abs()<0.05
    }

    pub(super) fn on_runout(&self)->bool {
        if self.open_slide {return self.open_landing()}
        // Only a newly judged miss qualifies in the park. Never slide
        // across another take-off, through the finish or into a bypass.
        let Some(i)=self.line.spill else {return false};
        let r=&self.rider;
        let limit=hill::JUMPS.get(i+1).map_or(ENDS[PARK]-12.,|lip|lip-42.);
        self.freestyle() && !self.boxes.active && r.grounded && r.fallen && r.vz>=0. &&
            (hill::JUMPS[i]..limit).contains(&r.z) && (r.x-line(PARK,r.z)).abs()<hill::FACE
    }

    fn ride_away(&mut self) {
        let r=self.rider;
        let open=self.open_slide;
        self.safe=[r.x,r.z];
        let wake=std::mem::take(&mut self.wake);
        let camera=(self.camera_yaw,self.camera_pitch);
        let balance=std::mem::take(&mut self.balance);
        let depth=self.snow_depth;
        self.respawn();
        self.wake=wake;
        self.balance=balance;
        self.snow_depth=depth;
        (self.camera_yaw,self.camera_pitch)=camera;
        self.rider.yaw=r.yaw;
        self.rider.edge=r.edge;
        let scale=8./r.speed().max(8.);
        self.rider.vx=r.vx*scale;
        self.rider.vy=r.vy*scale;
        self.rider.vz=r.vz*scale;
        self.compression=0.78;
        if open {
            // Post only after the whole slide has qualified. A rider
            // returning to the old checkpoint still has these gates to run.
            while gate(self.run,self.next)[1]<=r.z {
                self.next+=1;
                self.stroke.gate=Some((self.ticks,false));
                self.job.splits.push(self.race_time());
            }
        }
    }

    pub(super) fn slide(&mut self,n:u32,storm:bool) {
        if n==0 {
            if self.on_runout() {self.ride_away();}else{self.respawn();}
            return
        }
        let recover=self.on_runout();
        let r=&mut self.rider;
        if r.fallen && self.gear<2 {
            r.step(Input::default(),|x,z|surface(x,z,storm));
            self.snow_depth=hill::depth(r.x,r.z,storm);
            let elapsed=145-n;
            if recover {
                // The snow brakes the rider as the edges take the weight
                // back from the glove. Avoid a velocity jump at handover.
                let load=smoothstep(f64::from(elapsed),67.,139.);
                let speed=r.speed();
                let excess=(speed-8.).max(0.);
                let factor=1.-(excess*load/(n as f64*0.38).max(1.))/speed.max(1.);
                r.vx*=factor;r.vy*=factor;r.vz*=factor;
                // Let the tips find the fall line before the next park
                // takeoff. On an open run, keep the direction of travel.
                let target=if !self.open_slide {
                    atan2(line(self.run,r.z+24.)-line(self.run,r.z),24.)
                }else if speed>1. {atan2(r.vx,r.vz)}else{r.yaw};
                r.yaw=wrap_pi(r.yaw+wrap_pi(target-r.yaw)*lag(DT,0.10)*load);
                self.camera_yaw+=wrap_pi(r.yaw-self.camera_yaw)*lag(DT,0.18);
                self.stroke=Default::default();
                if elapsed>=54 {self.line.wind=Default::default();}
                self.compression=0.78*load;
                self.balance.step(r,self.compression);
                self.impact*=0.89;
            }
            self.wake.slide(r,self.snow_depth,storm,elapsed,self.line.catch.side);
        }
        if self.open_slide && !self.open_landing() {self.open_slide=false;}
        self.phase=Phase::Down(n-1);
    }
}
