//! Snapshot on the game thread. Mix each physical source independently so a
//! second player on a lift never gives the skier a motor or silences a landing.
use super::*;
use guns_audio::Heard;

impl Resort {
    pub(crate) fn sound(&self, seats:usize, heard:&mut Heard) {
        for s in &self.seats[..seats] {
            if s.away { continue; }
            s.sound(self.storm,heard);
            if !matches!(s.phase,Phase::Riding|Phase::Down(_)) {continue}
            if s.public_lap() {
                for r in self.traffic.nearby(s) {
                    if (r.z-s.rider.z).abs()<48. {s.nearby(r,0.,hill::depth(r.x,r.z,self.storm),heard);}
                }
            }
            if let Some(peer)=&s.job.opponent && !peer.job.failed && peer.phase==Phase::Riding {
                s.nearby(&peer.rider,peer.impact,peer.snow_depth,heard);
            }
            if s.gear==GUIDE && s.job.hazard==0. {
                for guest in &s.job.guests {
                    if let Some(r)=&guest.rider {
                        s.nearby(r,guest.compression,hill::depth(r.x,r.z,self.storm),heard);
                    }
                }
            }
        }
    }
}

impl Seat {
    // Listen from the rider, not the chase camera, whose distance changes
    // with the width of the screen. Follow the direction the player sees.
    fn nearby(&self,r:&Rider,impact:f64,powder:f64,h:&mut Heard) {
        let ear=&self.rider;
        let delta=v3(r.x-ear.x,r.y-ear.y,r.z-ear.z);
        let d2=delta.length_sq();
        if d2>=48.*48. || r.fallen {return}
        let facing=V3::from_heading(if self.first_person && self.phase==Phase::Riding {ear.yaw}else{self.camera_yaw},0.);
        let side=delta.dot(V3::UP.cross(facing))/(d2+1.).sqrt();
        let pan=(0.88*side).clamp(-0.88,0.88);
        let gain=(1.-guns_core::math::smoothstep(d2.sqrt(),32.,48.))/(1.+d2/64.).sqrt();
        let left=gain*(0.5-0.5*pan).sqrt();
        let right=gain*(0.5+0.5*pan).sqrt();
        // Combine independent riders as power. Bound the result even when
        // both split-screen parties occupy the same patch of snow.
        let add=|l:&mut f32,r:&mut f32,level:f64| {
            let (a,b)=(left*level,right*level);
            *l=(*l * *l + (a*a) as f32).min(1.).sqrt();
            *r=(*r * *r + (b*b) as f32).min(1.).sqrt();
        };
        let speed=(r.speed()/24.).min(1.);
        if r.wing>0. {
            add(&mut h.nearby_wing_l,&mut h.nearby_wing_r,r.wing*(0.36+0.64*speed));
        }
        if !r.grounded {return}
        let contact=edge::pressure(r);
        let bite=r.edge.abs().max(contact.side.abs()).min(1.);
        let bite=(contact.gain*speed*(0.43+0.57*bite)*(1.-0.7*powder)).min(1.);
        if r.sport==Sport::Board {add(&mut h.nearby_board_l,&mut h.nearby_board_r,bite);}
        else {add(&mut h.nearby_ski_l,&mut h.nearby_ski_r,bite);}
        add(&mut h.nearby_hit_l,&mut h.nearby_hit_r,impact);
    }

    fn sound(&self, storm:bool, h:&mut Heard) {
        let r=&self.rider;
        let breeze=if storm {0.21}else{0.055};
        h.snow_wind=h.snow_wind.max(breeze);
        if self.drone.active {
            let wing=self.drone;
            h.snow_landing=h.snow_landing.max(self.impact as f32);
            if self.phase==Phase::Finish {
                h.snow_crowd=h.snow_crowd.max(0.75*(1.-self.stop.as_ref().map_or(0.,|s|s.age as f32/510.)).max(0.));
            }
            if self.phase==Phase::Riding && !wing.landed {
                h.whirr=h.whirr.max(wing.power as f32);
                h.uneven=h.uneven.max((wing.bank.abs()*0.75) as f32);
                h.rush=h.rush.max((wing.speed/63.).min(1.) as f32);
                h.snow_wind=h.snow_wind.max((wing.speed/74.).min(1.) as f32);
                return
            }
            if !wing.landed {return}
        }
        if self.gear==GUIDE && self.job.hazard>0. && let Some(skier)=self.job.guests[0].rider {
            // Listen from the cutaway. Let the impact recede into the
            // hiss of sliding skis before the review goes quiet.
            let speed=(skier.speed()/24.).min(1.) as f32;
            if self.job.failed {
                let hit=self.job.guests[0].impact();
                h.snow_landing=h.snow_landing.max(hit);
                h.snow_powder=h.snow_powder.max(hit.max(0.58*speed));
            }
            h.snow_wind=h.snow_wind.max(breeze+0.58*speed);
            return
        }
        if self.phase==Phase::Riding && self.boxes.on_deck(r) {
            let speed=(r.speed()/27.).min(1.) as f32;
            let load=self.boxes.pose[1].abs() as f32;
            h.snow_grind=h.snow_grind.max((0.21+speed*0.57+0.12*load+0.08*self.boxes.seam as f32).min(1.));
            h.snow_wind=h.snow_wind.max((breeze+speed*0.84).min(1.));
            h.snow_landing=h.snow_landing.max(0.19*self.boxes.seam as f32);
            return
        }
        if self.event.active {
            let rollers=if self.event.riding {self.event.tow.pulse*0.85}else{0.};
            h.snow_landing=h.snow_landing.max(0.55*self.event.pulse(self.ticks).max(rollers) as f32);
            let reply=if self.phase==Phase::Finish {self.event.response()}else{0.};
            h.snow_crowd=h.snow_crowd.max(self.event.applause.max(reply) as f32);
            if self.event.riding {
                let grip=0.87+0.09*self.event.balance.abs()+0.22*self.event.tow.pulse;
                h.snow_grind=h.snow_grind.max((grip*r.speed()/19.).min(1.) as f32);
                h.snow_wind=h.snow_wind.max((r.speed()/30.).min(1.) as f32);
                return
            }
        }
        match self.phase {
            Phase::Lift=>{
                let idx=LIFT[self.run];
                let rope=lift::rope(idx);
                let shelter=if idx==3 {0.38}else{1.};
                h.snow_cable=h.snow_cable.max(0.72*shelter);
                h.snow_sheaves=h.snow_sheaves.max(guns_audio::tower_approach(rope.crossing(self.lift,1.)));
                h.snow_wind=h.snow_wind.max(breeze+0.18*shelter);
            }
            Phase::Finish if let Some(stop)=&self.stop=>{
                // Let the passing wind die at the stripe. The loaded blade
                // still scrapes until its lateral velocity is spent.
                let speed=(r.speed()/23.).min(1.) as f32;
                let load=stop.pose[1] as f32;
                let powder=self.snow_depth as f32;
                let skid=spray::skid(r) as f32*load*(1.-0.78*powder);
                let glide=speed*(0.43+0.31*load)*(1.-0.67*powder);
                h.snow_powder=h.snow_powder.max(speed*powder*(0.34+0.6*load));
                if self.gear==1 {
                    h.board_skid=h.board_skid.max(skid);
                    h.snow_board=h.snow_board.max(glide);
                }else{
                    h.ski_skid=h.ski_skid.max(skid);
                    h.snow_skis=h.snow_skis.max(glide);
                }
            }
            Phase::Finish if self.gear==PILOT=>{
                h.snow_landing=h.snow_landing.max(self.motor.landing.impact as f32);
            }
            Phase::Down(t)=>{
                let hit=(t as f32/144.).powi(4);
                h.snow_landing=h.snow_landing.max(hit);
                let drag=if r.fallen && r.grounded && self.gear<2 {
                    (r.speed() as f32/22.).min(1.)*(0.48+0.32*self.snow_depth as f32)
                }else{0.};
                h.snow_powder=h.snow_powder.max(hit.max(drag));
                h.snow_wind=h.snow_wind.max(breeze+drag*0.62);
            }
            Phase::Riding if self.machine()=>{
                let speed=self.motor.speed.abs() as f32;
                let throttle=self.input.lean.max(0.) as f32;
                match self.gear {
                    HELI|PILOT=>{
                        let load=(r.vy/12.).clamp(-1.,1.) as f32;
                        let wash=(1.-((r.y-height(r.x,r.z))/16.).clamp(0.,1.)) as f32;
                        h.snow_rotor=h.snow_rotor.max(0.76+load*0.16+0.08*wash);
                        h.snow_wind=h.snow_wind.max((r.speed() as f32/64.).min(0.68));
                        h.snow_powder=h.snow_powder.max(0.32*wash);
                    }
                    SLED=>{
                        h.snow_powder=h.snow_powder.max(0.55*self.motor.saddle.load as f32);
                        h.snow_sled=h.snow_sled.max(0.2+0.56*(speed/29.).min(1.)+0.24*throttle);
                        h.snow_wind=h.snow_wind.max((speed/32.).min(1.));
                    }
                    _=>{
                        h.snow_tracks=h.snow_tracks.max(0.28+0.54*(speed/9.).min(1.)+0.18*throttle);
                        if self.gear==GROOM && self.motor.tool {h.snow_tiller=1.;}
                    }
                }
            }
            Phase::Riding=>{
                let speed=(r.speed() as f32/26.).min(1.);
                h.snow_wind=h.snow_wind.max((breeze+speed*0.84).min(1.));
                if self.gear==2 && r.wing>0.02 {
                    let f=&self.flight;
                    let [x,y,z]=f.wind;
                    let flow=(v3(r.vx-x,r.vy-y,r.vz-z).length()/26.).min(1.);
                    let [left,right]=wing::brakes(f.pull,f.toggle);
                    let [soft_l,soft_r]=f.sail.flutter();
                    // Keep the existing inflation envelope for the common
                    // cloth voice. Less loaded wings contribute less to each side.
                    let w=r.wing as f32;
                    h.snow_wing=h.snow_wing.max(w*(0.4+0.6*speed));
                    h.wing_flow=h.wing_flow.max(w*flow as f32);
                    h.wing_brake_l=h.wing_brake_l.max(w*left as f32);
                    h.wing_brake_r=h.wing_brake_r.max(w*right as f32);
                    h.wing_luff_l=h.wing_luff_l.max(w*soft_l as f32);
                    h.wing_luff_r=h.wing_luff_r.max(w*soft_r as f32);
                }
                if !r.grounded {return}
                // Snow voices follow the same reaction as the plume and cut.
                // Wind stays at travel speed when the base unloads over a crest.
                let contact=edge::pressure(r);
                let gain=contact.gain as f32;
                let bite=r.edge.abs().max(contact.side.abs()).max(-self.input.lean).min(1.) as f32;
                let glide=(speed*(0.31+0.69*bite)).max(0.17*self.stroke.press as f32);
                let powder=self.snow_depth as f32;
                // Side slip across the slope, independent of which edge is leading.
                // Even a flat base can scrape when sliding broadside.
                let slip=spray::skid(r) as f32;
                let skid=(gain*slip*(0.58+0.42*bite)*(1.-0.94*powder)).min(1.);
                if self.gear==1 {h.board_skid=h.board_skid.max(skid);}
                else {h.ski_skid=h.ski_skid.max(skid);}
                let edge=(gain*glide*(1.-0.91*powder)*(1.-0.42*slip)).min(1.);
                if self.gear==1 {h.snow_board=h.snow_board.max(edge);}
                else {h.snow_skis=h.snow_skis.max(edge);}
                h.snow_powder=h.snow_powder.max((gain*speed*powder*(0.65+0.35*bite)).min(1.));
                h.snow_landing=h.snow_landing.max(self.impact as f32);
            }
            _=>{}
        }
    }
}

impl Wheels {
    /// Sample both seats between simulation ticks, without polling controllers again.
    #[cfg(not(target_arch="wasm32"))]
    pub fn winter_sound(&self)->Heard {
        let mut heard=Heard::default();
        self.winter.as_ref().unwrap().sound(self.panes(),&mut heard);
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_voices_follow_load_while_the_wind_holds_speed() {
        for gear in [0,1] {
            let mut s=Seat::new(gear,0.);
            s.phase=Phase::Riding;
            s.snow_depth=0.25;
            s.rider.vz=18.;
            s.rider.edge=0.65;
            s.rider.skid=1.;
            let mut sample=|normal,lateral| {
                s.rider.normal_g=normal;
                s.rider.lateral_g=lateral;
                let mut h=Heard::default();
                s.sound(false,&mut h);
                let (base,skid)=if gear==1 {(h.snow_board,h.board_skid)}else{(h.snow_skis,h.ski_skid)};
                (h.snow_wind,[base,skid,h.snow_powder])
            };
            let (wind,crest)=sample(0.18,0.06);
            let (rush,trough)=sample(1.6,0.85);
            assert_eq!(wind,rush);
            for (low,high) in crest.into_iter().zip(trough) {
                assert!(low>0. && high>low && high<=1.);
            }
        }
    }
}
