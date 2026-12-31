use super::*;
use guns_render::{Camera,Renderer,Overlay,overlay::Align,wgpu};
use guns_core::Quat;
use super::super::atlas::clock;
mod refinery;
mod deck;
mod start;
#[path="view/powered.rs"] mod instruments;

fn ribbon(m:&mut Mesh,a:V3,b:V3,w:V3,col:[f32;3]) {
    m.tri(a-w,a+w,b-w,col);
    m.tri(b-w,a+w,b+w,col);
}
fn post(m:&mut Mesh,x:f64,z:f64,h:f64,col:[f32;3]) {
    let a=v3(x,height(x,z)-0.25,z);
    let tip=a+V3::UP*h;
    ribbon(m,a,tip,v3(0.075,0.,0.),col);
    ribbon(m,tip,tip+v3(0.8,0.,0.),V3::UP*0.22,col);
}

impl Seat {
    pub(super) fn stunt_pitch(&self)->Option<f64> {
        if self.flip!=0 {Some(self.flip_angle())}else{self.line.ride_out.pitch()}
    }
    pub(super) fn helmet(&self)->bool {
        self.first_person && self.can_look() && self.phase==Phase::Riding && !(self.gear==GUIDE && self.job.hazard>0.)
    }
    pub(super) fn twist(&self,shifty:f64)->Option<park::Twist> {
        // The equipment swings across the fall line on a tip grab.
        // The rider keeps looking through the turn.
        let mut twist=self.line.wind.pose;
        twist.gaze-=0.55*shifty;
        (self.gear<2).then_some(twist)
    }
    pub(super) fn shifty(&self,second:bool)->f64 {
        // A shifty turns the equipment across the fall line and unwinds before
        // touchdown. Never add this temporary angle to the scored rotation.
        let across=match self.line.grip {
            Grip::Standard=>0.,
            // Bring the nose across the toe edge. Swinging it back over
            // the heels hides the reaching hand behind the rear boot.
            Grip::Front if self.gear==1=>0.58,
            Grip::Front=>-0.58,
            Grip::Back=>0.58,
        };
        let wind=guns_core::math::smoothstep(self.line.shifty,0.,1.);
        let unwind=guns_core::math::smoothstep(f64::from(self.line.remaining),14.,54.);
        across*wind*unwind*if second && self.gear==1 {-1.}else{1.}
    }
    pub(super) fn camera(&self,aspect:f64)->Camera {
        let r=&self.rider;
        let p=v3(r.x,r.y,r.z);
        if let Some(stop)=&self.stop {
            return self.runout_camera(p,stop,aspect)
        }
        if self.drone.active {return instruments::camera(self,p,aspect)}
        if self.event.active && self.phase==Phase::Finish {
            // Look back up the course from inside the spectator barriers.
            let side=if p.x<skyline::X {1.}else{-1.};
            let arc=guns_core::math::smoothstep(f64::from(self.event.celebration),0.,430.);
            // Ease around the skis to keep the answering hand in
            // silhouette, returning to the wide results view at rest.
            let t=f64::from(self.event.wave);
            let show=guns_core::math::smoothstep(t,0.,102.)*(1.-guns_core::math::smoothstep(t,176.,388.));
            let angle=side*(0.58+0.36*arc*(1.-show));
            let mut eye=p+V3::from_heading(angle,0.)*(6.9-0.28*show)+V3::UP*1.32;
            eye.y=eye.y.max(height(eye.x,eye.z)+1.25);
            let aim=p+V3::UP*0.89;
            return Camera{eye,att:Quat::look((aim-eye).unit(),V3::UP),fov_y:0.82,near:0.08}
        }
        if self.gear==SLED && self.helmet() {return village::sled_camera(self,aspect)}
        if self.machine() {
            let fly=matches!(self.gear,HELI|PILOT);
            let reveal=if fly {1.-guns_core::math::smoothstep(f64::from(self.ticks)*DT,0.,3.2)}
                else if self.phase==Phase::Ready {1.}else{0.};
            // The airframe turns as it leaves the pad. Blend from the
            // parked bearing so the turn and the orbit do not add up.
            let arc=if fly {guns_core::math::wrap_pi(self.motor.departure_yaw+0.75-self.camera_yaw)}else{0.75};
            let yaw=self.camera_yaw+arc*reveal;
            // Leave the whole rotor arc and the nearer tail in frame,
            // with room at the right for the touch height controls.
            let back=match self.gear {
                SLED=>7.45,CAT|GROOM=>14.,
                _=>(8.05/(aspect.max(0.28)*guns_core::math::tan(0.47))).max(22.),
            };
            let mut eye=p-V3::from_heading(yaw,0.)*back+V3::UP*(back*0.22+0.48);
            eye.y=eye.y.max(height(eye.x,eye.z)+1.7);
            let high=if fly {guns_core::math::lerp(back*0.13,1.35,reveal)}else{back*0.13};
            let pitch=(r.y+high-eye.y).atan2(back)+if self.gear==SLED {0.042}else{0.02};
            let blend=if fly && (!self.job.failed || self.motor.landing.elapsed>0.) {guns_core::math::smoothstep(self.motor.flight,0.74,motor::FINAL)}else{0.};
            let mut att=Quat::from_heading_pitch_bank(yaw,pitch,r.edge*0.09);
            if blend>0. {
                let pad=self.motor.landing.deck;
                // Anchor the chase sightline before raising the eye. Moving
                // the focus with it would leave the skids below the HUD.
                let focus=eye+att.forward()*(eye-p).length();
                // Track along the route with the cabin. The pad can still
                // be hundreds of metres ahead when the orbit starts.
                let lock=guns_core::math::smoothstep(self.motor.flight,0.81,motor::FINAL);
                let target=p.lerp(v3(pad.x,pad.y,p.z),0.42*lock);
                let reach=(1./aspect.max(0.3)).clamp(1.,2.8);
                let above=target+v3(0.,(24.+(p.y-pad.y).max(0.)*0.7)*reach,14.*reach);
                // Keep the aiming view through contact. Arc past the first
                // door, then look down the run from beyond the nose. A
                // straight interpolation through the mast flips the horizon.
                let age=self.motor.landing.on_pad();
                let mut cabin=target;
                let mut shot=above;
                if age>0.35 {
                    use guns_core::math::{PI,lerp,smoothstep,wrap_pi};
                    let sweep=smoothstep(age,0.35,4.16);
                    let lower=smoothstep(age,0.35,3.50);
                    let party=(1.39/aspect.max(0.28)).max(1.);
                    // Turn further when a guest on the far side has less
                    // space. The airframe can land anywhere inside the ring.
                    let side=0.29-(p.x-pad.x)*0.039;
                    let angle=wrap_pi(r.yaw-PI)-PI+side;
                    let distance=lerp(14.*reach,10.85*party,lower);
                    let offset=V3::from_heading(angle*sweep,0.);
                    let aim=V3::from_heading(r.yaw,0.);
                    // Broadside, the fin and tail rotor extend much further
                    // than the nose. Pan back briefly in narrower panes.
                    let side_on=guns_core::math::sin(PI*sweep);
                    let pan=side_on*side_on*(1.-smoothstep(aspect,1.27,1.72));
                    cabin=target.lerp(p+aim*(1.85-2.55*pan)+V3::UP*0.20,lower);
                    shot=target.lerp(p,lower)+offset*distance;
                    shot.y=lerp(above.y,p.y+3.25*party,lower).max(height(shot.x,shot.z)+1.65);
                }
                eye=eye.lerp(shot,blend);
                att=Quat::look((focus.lerp(cabin,blend)-eye).unit(),V3::UP);
            }
            return Camera{eye,att,fov_y:0.94,near:0.12}
        }
        if self.phase==Phase::Lift {
            let i=LIFT[self.run];
            let line=lift::rope(i);
            let tram=i==3;
            if self.first_person {
                let (_,vertical,forward)=line.carrier(self.lift,1.);
                let seat=p+line.side*(self.offset.signum()*0.48);
                let eye=if tram {seat+vertical*0.9+forward*0.15}else{
                    // Ride with the passenger's neck, preserving the player's
                    // own look direction and a stable horizon over the wheels.
                    let q=line.sway(self.lift);
                    let (s,c)=(0.09+q.torso).sin_cos();
                    seat+vertical*0.14-forward*0.022+V3::UP*(0.54*c+0.15)+line.up*(0.54*s+0.14)
                };
                return Camera{eye,att:Quat::from_heading_pitch_bank(r.yaw+self.look,0.02,0.),fov_y:1.08,near:0.09}
            }
            // Keep the camera on the outside of the moving chair, clear of
            // the tower, looking across the passengers into the valley.
            let angle=(0.76+self.look*0.45).clamp(-0.84,1.35);
            // Allow for the full tail below the cushion, clear of the
            // status line, and for two riders on a narrow display.
            let narrow=((0.85-aspect)*2.5).clamp(0.,1.);
            let fov_y=0.88+0.20*narrow;
            let radius=if tram {9.}else{(1.+1.55/(aspect.max(0.25)*(fov_y*0.5).tan())).max(4.94)};
            let mut eye=p+(line.side*angle.cos()+line.up*angle.sin())*radius+V3::UP*1.36;
            eye.y=eye.y.max(height(eye.x,eye.z)+1.7);
            let aim=p+V3::UP*if tram {0.35}else{-0.205};
            return Camera{eye,att:Quat::look((aim-eye).unit(),V3::UP),fov_y,near:0.08}
        }
        // Once the guest leaves the shelf, cut to a side view. Continuing
        // behind the guide would leave the punchline out of frame.
        if self.gear==GUIDE && self.job.hazard>0. && let Some(skier)=self.job.guests[0].rider {
            let guest=v3(skier.x,skier.y,skier.z);
            let skid=f64::from(self.job.guests[0].skid);
            let settle=guns_core::math::smoothstep(skid,0.,64.);
            let radius=(3.7/aspect.max(0.24)).max(6.75);
            let mut eye=guest+v3(0.84*radius,1.83+0.44*settle,0.54*radius);
            eye.y=eye.y.max(height(eye.x,eye.z)+1.25);
            let aim=guest+V3::UP*(0.65-0.50*settle);
            return Camera{eye,att:Quat::look((aim-eye).unit(),V3::UP),fov_y:0.81,near:0.1}
        }
        if self.gear==GUIDE && !self.first_person {
            // Reserve room behind the guide for both clients and their poles.
            // A fixed boom for each viewport avoids zooming with every turn.
            let narrow=((1.-aspect)*2.).clamp(0.,1.);
            let fov_y=0.87+0.23*narrow;
            let half_width=aspect.max(0.25)*(0.5*fov_y).tan();
            let back=if self.phase==Phase::Ready {(2.5/half_width).max(6.)}
                else {(8.+5.6/half_width).max(15.)};
            let mut eye=p-V3::from_heading(self.camera_yaw,0.)*back+V3::UP*(3.+narrow*1.5);
            eye.y=eye.y.max(height(eye.x,eye.z)+3.3);
            let pitch=(p.y+0.75-eye.y).atan2(back)-0.035;
            // Lead the cut by following the client's climb onto the
            // shelf. The other guest and the guide stay in the shot.
            let mut att=Quat::from_heading_pitch_bank(self.camera_yaw,pitch,0.);
            if self.job.bypass==Some(false) && let Some(edge)=self.job.cliff && let Some(g)=self.job.guests[0].rider {
                let near=guns_core::math::smoothstep(g.z,edge.z-21.,edge.z-2.);
                let focus=eye+att.forward()*back;
                let aim=focus+v3((g.x-p.x)*0.38,2.55,0.)*near;
                att=Quat::look((aim-eye).unit(),V3::UP);
            }
            return Camera{eye,att,fov_y,near:0.1}
        }
        let wing=r.wing;
        // The camera follows knee travel rather than the instantaneous
        // impact that drives it. Keep the horizon steady on touchdown.
        let drop=if self.event.active || self.gear<2 {self.balance.pose[3]}else{self.compression};
        let pace=(r.speed()/28.).min(1.);
        if self.helmet() {
            // Stabilise the horizon through spins. Look down the fall line
            // far enough to see the contact patch without losing the crest.
            let yaw=r.yaw;
            let crouch=0.19*self.event.tow.bend*self.flight.wire+0.16*drop+0.14*self.stroke.tuck+0.09*self.stroke.press;
            // Follow the shoulders into a grab. A long reach brings the
            // eye over the bindings while the horizon stays level.
            let reach=if self.gear<2 {
                self.indy_fold().unwrap_or_else(||guns_core::math::smoothstep(self.line.reach,0.,1.))
            }else{0.};
            let back=0.10+0.32*wing;
            let crouch=crouch+0.11*reach;
            let mut eye=p-V3::from_heading(yaw,0.)*back+V3::UP*(1.43-crouch+0.12*wing);
            eye.y=eye.y.max(height(eye.x,eye.z)+1.05);
            let base=(-0.49+self.camera_pitch*0.55+wing*0.17).clamp(-0.68,-0.29);
            let pitch=base+(-0.64-base)*reach;
            let roll=if self.gear<2 {
                // Eyes follow the sternum with a little anticipation at the
                // boots. Keep the horizon legible across a sudden edge swap.
                0.075*r.edge+0.13*self.balance.pose[1]
            }else{r.edge*0.23};
            let att=Quat::from_heading_pitch_bank(yaw,pitch,roll);
            let mut cam=Camera{eye,att,fov_y:1.54+pace*0.06,near:0.065};
            if reach>0. {
                let second=self.offset>0.;
                let mut held=*r;
                let angle=self.spin+self.line.settle+if self.switch {std::f64::consts::PI}else{0.};
                held.yaw+=angle+self.shifty(second);
                let motion=athlete::Motion{switch_entry:self.line.switch_entry,grip:self.line.grip,reach:self.line.reach,
                    indy_fold:self.indy_fold(),reverse:athlete::reverse(angle),
                    speed:Some(self.balance.speed),..Default::default()};
                athlete::frame_grab(&mut cam,aspect,&held,second,motion);
            }
            return cam
        }
        let yaw=self.camera_yaw;
        // Bring the loaded wing closer in landscape. Leave enough width
        // on glass for both tips when the pilot swings out in a bank.
        let flying=guns_core::math::smoothstep(wing,0.25,0.95);
        let wide=guns_core::math::smoothstep(aspect,0.48,0.92);
        let back=4.3+pace*1.25+wing*10.-2.55*wide*flying;
        // Keep the two bindings in view along the chase. Stay on one
        // shoulder through an edge change. Split panes have less lead
        // room between the near glove and the next flag.
        let diagonal=self.gear==1 && !self.boxes.active;
        let angle=if diagonal {
            let side=if self.offset>0. {-1.}else{1.};
            -side*(0.39+0.29*guns_core::math::smoothstep(aspect,0.42,1.53))
        }else{0.};
        let orbit=yaw+angle;
        let yaw=yaw+angle*0.55;
        // On a park jump follow below the shoulders. A sightline down
        // the length of the ski hides its near end and the catching glove.
        // Follow the flight arc so tapping a grab cannot pump the camera.
        let dip=if self.gear==0 && self.run==PARK && !self.boxes.active {
            0.58*guns_core::math::smoothstep(f64::from(self.air),0.,66.)
                *guns_core::math::smoothstep(f64::from(self.line.remaining),0.,70.)
        }else{0.};
        let mut eye=p-V3::from_heading(orbit,0.)*back+V3::UP*(1.94+wing*4.-drop*0.18-dip);
        let clearance=if diagonal {2.29}else{1.65};
        eye.y=eye.y.max(height(eye.x,eye.z)+clearance);
        if self.event.active && self.phase==Phase::Ready {
            let aim=p+V3::UP*0.98;
            return Camera{eye,att:Quat::look((aim-eye).unit(),V3::UP),fov_y:1.10,near:0.07}
        }
        let pitch=self.camera_pitch*0.80-0.135+wing*0.065+(dip/back).atan();
        // Centre the space between the carabiners and crown. Keep a
        // little terrain lead without letting steep lips hide the arch.
        let pitch=if flying>0. {
            let centre=(p.y+2.10-eye.y).atan2(back);
            let follow=centre+(pitch-centre).clamp(-0.027,0.027);
            pitch+(follow-pitch)*flying
        }else{pitch};
        let fov_y=0.95+pace*0.16+if diagonal {0.24-0.30*wide}else{0.};
        let bank=r.edge*0.065;
        let pitch=if self.gear<2 || self.event.active {
            // A long look ahead can lift the horizon past the feet when the
            // rider turns uphill. Bound it by the elevation of the lowest
            // end of the equipment, keeping the gate or park row clear.
            let forward=V3::from_heading(yaw,0.);
            let axis=V3::from_heading(r.yaw,0.);
            let ground=surface(r.x,r.z,false);
            let rise=axis.x*ground.dx+axis.z*ground.dz;
            let half=if self.gear==1 {0.84}else{1.12};
            let reach=half/(1.+rise*rise).sqrt();
            let ahead=reach*axis.dot(forward);
            let dy=reach*rise;
            let drop=eye.y-p.y+0.075+bank.abs()*(0.25+reach*axis.dot(V3::UP.cross(forward)).abs());
            let depth=back*(orbit-yaw).cos();
            let low=((drop+dy)/(depth-ahead)).max((drop-dy)/(depth+ahead));
            let room=if self.run==PARK {0.39}else{0.53};
            let ceiling=(room*(fov_y*0.5).tan()).atan()-low.atan();
            // Round the transition over a few degrees. Fade out the terrain
            // constraint in flight so passing a lip cannot drag the eye down.
            let ease=(0.045-(pitch-ceiling).abs()).max(0.);
            let correction=(pitch-ceiling).max(0.)+ease*ease/0.18;
            pitch-correction*(1.-guns_core::math::smoothstep(p.y-ground.height,0.05,1.25))
        }else{pitch};
        // Look across the support ski, leaving the cable in frame ahead.
        let tow=if self.event.active && self.phase==Phase::Riding {self.flight.tow_view}else{0.};
        let shift=guns_core::math::smoothstep(tow,0.,1.)*(1.-flying);
        let follow=Quat::from_heading_pitch_bank(yaw,pitch,bank);
        if let Phase::Down(n)=self.phase && self.on_runout() {
            return slide_camera::follow(Camera{eye,att:follow,fov_y,near:0.07},p,self.line.catch.side,n,aspect)
        }
        if shift>0. {
            let spread=(1.35+0.78*wide)*if self.offset>0. {-1.}else{1.};
            let alternate=p+v3(-spread,2.30-0.11*self.event.tow.bend,-4.42);
            eye=eye.lerp(alternate,shift);
            eye.y=eye.y.max(height(eye.x,eye.z)+1.55);
            let aim=p+v3(0.,0.68,0.35);
            let att=follow.nlerp(Quat::look((aim-alternate).unit(),V3::UP),shift);
            return Camera{eye,att,fov_y,near:0.07}
        }
        if self.boxes.active && self.phase==Phase::Riding && self.boxes.follow>0. {
            // Cross the rider's line of sight as little as possible on
            // the narrow split view. Reveal the loaded end in profile.
            let mix=guns_core::math::smoothstep(self.boxes.follow,0.,1.);
            let side=if self.offset>0. {-1.}else{1.};
            let offset=v3(side*(1.35+1.50*wide),1.68+0.17*(1.-wide),-3.84+1.53*wide);
            eye=eye.lerp(p+offset,mix);
            eye.y=eye.y.max(height(eye.x,eye.z)+1.24);
            let aim=p+v3(0.,0.72,0.12);
            let att=follow.nlerp(Quat::look((aim-eye).unit(),V3::UP),mix);
            return Camera{eye,att,fov_y:fov_y-0.08*mix,near:0.07}
        }
        start_camera::frame(self,Camera{eye,att:follow,fov_y,near:0.07},aspect,orbit,yaw)
    }
    fn shuttle_stop(&self,m:&mut Mesh,time:f64) {
        let z=self.stop_z();
        let r=&self.rider;
        if (z-r.z).abs()>200. {return}
        let colour=if self.in_bay() {[0.02,0.75,0.46]}else{[1.,0.35,0.015]};
        for side in [-6.,6.] {
            for dz in [-motor::BAY,0.,motor::BAY] {
                post(m,line(self.run,z+dz)+side,z+dz,3.2,colour);
            }
        }
        let t=f64::from(self.motor.dwell)/f64::from(motor::BOARD_TICKS);
        for i in 0..3 {
            let step=(t*1.5-i as f64*0.25).clamp(0.,1.);
            let walk=if self.motor.aboard {step}else{1.-step};
            if walk==0. {continue}
            let pz=z+(i as f64-1.)*2.5;
            let x=r.x+(line(self.run,pz)+4.8-r.x)*walk;
            let gz=r.z+(pz-r.z)*walk;
            let snow=surface(x,gz,false);
            let mut guest=Rider::new(Sport::Ski,x,height(x,gz),gz);
            guest.yaw=if self.motor.aboard {std::f64::consts::FRAC_PI_2}else{-std::f64::consts::FRAC_PI_2};
            athlete::athlete(m,&guest,false,[snow.dx,snow.dz],time,athlete::Motion::default(),Some(clients::HUMAN+i));
        }
    }
    pub(super) fn shared_charter(&self,other:&Self)->bool {
        let aircraft=|s:&Seat|matches!(s.gear,HELI|PILOT);
        // The deck occupies the same space as the ski start. Once one
        // pilot leaves, keep that pane on snow without a floating parked
        // helicopter. The pilot still on the deck can see them ski away.
        if aircraft(other) && (other.phase!=Phase::Riding || other.motor.flight>=motor::FINAL) {return true}
        if !aircraft(self) {return false}
        if aircraft(other) {return self.run==other.run}
        let r=&other.rider;
        [self.motor.apron,self.motor.landing.deck].iter().any(|deck|
            (r.x-deck.x).hypot(r.z-deck.z)<7.5 && r.y<deck.y)
    }
    fn show(&self,m:&mut Mesh,second:bool,time:f64,own:Option<(Camera,f64)>) {
        let r=&self.rider;
        if self.phase==Phase::Lift {
            if own.is_none() {
                let i=LIFT[self.run];
                let side=lift::rope(i).side*(self.offset.signum()*0.48);
                let mut guest=*r;
                guest.x+=side.x;guest.z+=side.z;
                athlete::passenger(m,&guest,second,i==3,time,lift::rope(i).sway(self.lift));
            }
            return
        }
        if let Some(peer)=&self.job.opponent {
            let range=if self.gear==2 {480.}else{150.};
            if !peer.job.failed && (peer.rider.z-r.z).abs()<range {
                peer.draw_rider(m,!second,time,self.job.rival,None);
            }
        }
        if self.gear==GUIDE {
            for (i,g) in self.job.guests.iter().enumerate() {
                let guest=g.rider.unwrap_or_else(||{
                    let x=r.x+if i==0 {1.55}else{-1.55};
                    let mut standing=Rider::new(Sport::Ski,x,height(x,r.z),r.z);
                    standing.yaw=r.yaw;
                    standing
                });
                let shelf=self.job.cliff.filter(|_|i==0 && self.job.bypass==Some(false) && self.job.hazard==0.);
                let grade=g.grade(&guest,shelf);
                let motion=if g.rider.is_some() {g.motion()}else{Default::default()};
                ski_tracks(m,&g.tracks,false);
                athlete::athlete(m,&guest,i==0,grade,time,motion,Some(self.job.party(i)));
            }
        }
        if let Some(edge)=self.job.cliff {
            clients::shelf::outcrop(m,edge);
            let z=edge.z-clients::CHECK;
            for x in [line(self.run,z)-6.,line(self.run,z)+6.] {post(m,x,z,2.7,[1.,0.56,0.03]);}
            for x in [edge.x-3.,edge.x+3.] {post(m,x,edge.z,5.5,[1.,0.05,0.01]);}
        }
        for &(a,b) in &self.motor.groomed {
            if (a.z-r.z).abs()>160. {continue}
            let side=V3::UP.cross(b-a).unit_or(v3(1.,0.,0.));
            let ground=|p:V3|v3(p.x,height(p.x,p.z)+0.085,p.z);
            let a=ground(a);let b=ground(b);
            let w=side*2.5;
            let l=ground(a-w);let h=ground(a+w);let u=ground(b-w);let v=ground(b+w);
            for i in 0..12 {
                let t=i as f64/12.;
                let next=t+1./12.;
                let col=if i%2==0 {[0.68,0.81,0.94]}else{[0.85,0.92,0.99]};
                m.tri(l.lerp(h,t),l.lerp(h,next),u.lerp(v,t),col);
                m.tri(u.lerp(v,t),l.lerp(h,next),u.lerp(v,next),col);
            }
        }
        if self.gear==CAT {self.shuttle_stop(m,time);}
        if self.machine() {village::vehicle(m,self,time,own.is_some() && self.helmet());}
        else {self.draw_rider(m,second,time,0,own.filter(|_|self.helmet()));}
        if self.gear==SLED {sled_tracks(m,&self.motor.saddle);}
        else {ski_tracks(m,&self.tracks,r.sport==Sport::Board);}
    }

    pub(super) fn snow_posture(&self,grade:&mut [f64;2])->Option<(f64,f64)> {
        (self.gear<2 || self.gear==GUIDE)
            .then(||self.line.posture(&self.rider,self.air,self.run==PARK && !self.boxes.active,grade))
    }

    pub(super) fn draw_rider(&self,m:&mut Mesh,second:bool,time:f64,local:usize,helmet:Option<(Camera,f64)>) {
        let r=&self.rider;
        // Include the complete suspended wing and the longest extended poles.
        if !m.in_view_or_shadow(v3(r.x,r.y,r.z),if self.gear==2 {20.}else{5.}) {return}
        let s=surface(r.x,r.z,false);
        let mut pose=*r;
        let catch=match self.phase {
            Phase::Down(n) if (self.on_runout() || self.drone.active && r.grounded) && helmet.is_none()=>Some(athlete::Catch{ticks:144-n,..self.line.catch}),
            _=>None,
        };
        let rotation=catch.map_or(self.spin+self.line.settle+if self.switch {std::f64::consts::PI}else{0.},|hit|hit.turn());
        pose.yaw+=rotation;
        let shifty=self.shifty(second);
        pose.yaw+=shifty;
        let rise=match self.phase {
            Phase::Down(n) if self.on_runout() || self.drone.active && r.grounded=>1.-f64::from(n.min(82))/82.,
            _=>0.,
        };
        let mut grade=self.boxes.grade(r.z).map_or([s.dx,s.dz],|g|[0.,g]);
        if self.stop.is_some() || self.drone.active && self.drone.landed && r.grounded {
            (pose.y,grade)=runout::footing(&pose);
        }else if let Some(hit)=catch {
            // The slide camera sees the actual drawn triangle under
            // the glove. Ease between the two surfaces at either end.
            let t=f64::from(hit.ticks);
            let weight=guns_core::math::smoothstep(t,0.,25.)*(1.-guns_core::math::smoothstep(t,115.,144.));
            let (y,fitted)=runout::footing(&pose);
            pose.y+=(y-pose.y)*weight;
            for (axis,target) in grade.iter_mut().zip(fitted) {*axis+=(target-*axis)*weight;}
        }
        let mut salute=0.;
        let mut wave=[0.;3];
        if self.event.active && self.phase==Phase::Ready {
            pose.grounded=true;
            grade=[0.;2];
        }
        if self.event.active && self.phase==Phase::Finish {
            let t=f64::from(self.event.celebration);
            let rise=guns_core::math::smoothstep(t,0.,64.);
            pose.vx*=1.-rise;
            pose.vz*=1.-rise;
            pose.edge*=1.-rise;
            wave=self.event.wave_motion(if r.x<skyline::X {-1.}else{1.});
            if self.event.landing>0 {
                salute=rise*(1.-guns_core::math::smoothstep(t,230.,330.));
            }
        }
        let mut wire=0.;
        let posture=if self.drone.active {
            if !self.drone.landed {
                let weight=1.-guns_core::math::smoothstep(self.drone.clearance,0.,1.8);
                grade=grade.map(|g|g*weight);
            }
            Some((0.,0.))
        }else if self.gear==2 {
            let (air,support)=self.flight.posture(r,&mut grade);
            wire=support;
            Some((air,0.))
        }else{self.snow_posture(&mut grade)};
        // The race follows a smooth grade. Fit the visible stance to
        // the triangles under both feet before solving the limb targets.
        // Retain the launch plane across the sharp park lips, and the
        // dedicated support for stops, boxes, falls and cable rides.
        if local==0 && self.gear<2 && self.run!=PARK && !self.boxes.active && !r.fallen && self.stop.is_none() {
            let air=posture.map_or(0.,|p|p.0);
            let weight=(1.-air)*(1.-guns_core::math::smoothstep(r.y-s.height,0.004,0.075));
            if weight>0. {
                let (y,fitted)=runout::footing(&pose);
                pose.y+=weight*(y-s.height).clamp(-0.060,0.060);
                for ((axis,target),smooth) in grade.iter_mut().zip(fitted).zip([s.dx,s.dz]) {
                    *axis+=weight*(target-smooth).clamp(-0.035,0.035);
                }
            }
        }
        // Keep the helmet level. A second rider looking at this one
        // still sees the whole somersault and the end of the landing.
        let pitch=if helmet.is_none() {
            catch.map(|hit|hit.roll()).or_else(||self.stunt_pitch())
                .map(|angle|(V3::UP.cross(V3::from_heading(r.yaw,0.)),angle))
        }else{None};
        let stop=self.stop.as_ref().map_or([0.;3],|s|s.pose);
        let recovery=self.stop.as_ref().map_or(0.,runout::Stop::recovery);
        let sliding=self.phase==Phase::Riding || self.stop.is_some();
        let cant=if sliding && !self.boxes.active {self.wake.glide.offset(r)}else{0.};
        let drone=self.drone.active.then_some(self.drone);
        // Once clear of the lip, leave the trick and flight path alone.
        let ramp=if self.run==PARK && self.gear<2 && !self.boxes.active && !r.fallen && self.stop.is_none()
            && (r.x+205.).abs()<hill::BYPASS+1. && (r.grounded || r.y-s.height<0.45) {
            hill::JUMPS.into_iter().find(|lip|(-1.0..22.).contains(&(lip-r.z)))
        }else{None};
        let motion=athlete::Motion{guest:None,drone,ramp,kit:self.balance.kit.sample,stop,recovery,cant,jib:self.boxes.pose,twist:self.twist(shifty),ride_out:self.line.ride_out.balance(),
            rail:self.flight.rail,saddle:self.event.tow.bend,correcting:self.event.tow.roll_rate/3.,
            brace:self.event.brace(self.ticks),wire,wave,pitch,catch,speed:posture.map(|_|if self.phase==Phase::Finish {pose.speed()}else{self.balance.speed}),posture,salute,balance:Some(self.riding_balance()),local,helmet,rise,reverse:athlete::reverse(rotation),pull:self.flight.pull,toggle:self.flight.toggle,
            hang:self.flight.harness.sample,luff:self.flight.sail.luff,load:self.flight.sail.load,sail:self.flight.sail.shape,
            switch_entry:self.line.switch_entry,grip:self.line.grip,reach:self.line.reach,held:Some(self.held),
            indy_fold:self.indy_fold(),compression:self.compression,
            skate:self.stroke.skate,plant:self.stroke.plant,press:self.stroke.press,tuck:self.stroke.tuck};
        athlete::athlete(m,&pose,second,grade,time,motion,None);
    }
}

#[test]
fn the_takeoff_face_supports_the_loaded_rail_until_the_last_millimetre() {
    for gear in [0,1] {
        for second in [false,true] {
            let mut seat=Seat::new(gear,if second {1.6}else{-1.6});
            seat.run=PARK;
            seat.ready();
            seat.begin();
            for lip in hill::JUMPS {
                for offset in [0.,7.3] {
                    for distance in [4.5,0.15,0.09,0.001] {
                        for edge in [-0.65_f64,0.65] {
                            let r=&mut seat.rider;
                            r.x= -205.+offset;
                            r.z=lip-distance;
                            r.y=hill::height(r.x,r.z);
                            r.yaw=0.48*edge.signum();
                            r.vz=17.;
                            r.vx=r.vz*r.yaw.tan();
                            r.edge=edge;
                            let before=*r;
                            let mut mesh=Mesh::default();
                            seat.draw_rider(&mut mesh,second,0.,0,None);
                            let mut low=[f32::INFINITY;2];
                            for &[_,[_,left,right],[_,kind,_]] in mesh.streams()[1] {
                                if kind == -1. {low=[low[0].min(left),low[1].min(right)];}
                            }
                            let gap=low[0].min(low[1]);
                            assert!((0.0..0.011).contains(&gap),"{gear} {second} {lip} {offset} {distance} {edge} {low:?}");
                            if gear==1 && offset==0. {
                                let down=usize::from(edge>0.);
                                assert!(low[1-down]-low[down]>0.04,"{lip} {distance} {edge} {low:?}");
                            }
                            assert_eq!(seat.rider,before);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_christmas_start_supports_both_stances_without_moving_the_race() {
    for gear in [0,1] {
        for offset in [-1.6,1.6] {
            let mut seat=Seat::new(gear,offset);
            seat.run=0;
            seat.ready();
            let r=seat.rider;
            assert!(hill::sheet(r.x,r.z)>r.y+0.008);
            let draw=|| {
                let mut mesh=Mesh::default();
                seat.draw_rider(&mut mesh,offset>0.,0.,0,None);
                mesh
            };
            let fixed=draw();
            let mut lowest=f32::INFINITY;
            for &[_,[_,left,right],[_,kind,_]] in fixed.streams()[1] {
                if kind == -1. {lowest=lowest.min(left).min(right);}
            }
            assert!(lowest>0. && lowest<0.012,"{gear} {offset} {lowest}");
            assert_eq!(seat.rider,r);
            assert_eq!(fixed.streams(),draw().streams());
        }
    }
}

fn sled_tracks(m:&mut Mesh,s:&motor::Saddle) {
    for (index,(a,b)) in s.marks.iter().zip(s.marks.iter().skip(1)).enumerate() {
        let across=|pair:[V3;3]|(pair[2]-pair[0]).unit();
        let (u,v)=(across(*a),across(*b));
        for i in 0..3 {
            if (b[i]-a[i]).length_sq()>1. {continue}
            let mut strip=|lo,hi,col|{
                let (left,right)=(a[i]+u*lo,a[i]+u*hi);
                let (next,end)=(b[i]+v*lo,b[i]+v*hi);
                m.tri(left,right,next,col);
                m.tri(next,right,end,col);
            };
            if i==1 {
                let shade=if index.is_multiple_of(2)!=s.odd {[0.49,0.61,0.73]}else{[0.56,0.67,0.78]};
                strip(-0.188,0.188,shade);
                strip(-0.22,-0.188,[0.78,0.86,0.92]);
                strip(0.188,0.22,[0.78,0.86,0.92]);
            }else{strip(-0.045,0.045,[0.52,0.63,0.74]);}
        }
    }
}

fn ski_tracks(m:&mut Mesh,tracks:&VecDeque<V3>,board:bool) {
    for (a,b) in tracks.iter().zip(tracks.iter().skip(1)) {
        if (*a-*b).length_sq()>2. {continue}
        let side=V3::UP.cross(*b-*a).unit_or(v3(1.,0.,0.));
        let count=if board {1}else{2};
        for j in 0..count {
            let shift=V3::UP*0.09+side*if count==1 {0.} else {j as f64*0.34-0.17};
            ribbon(m,*a+shift,*b+shift,side*if count==1 {0.11}else{0.045},[0.45,0.58,0.68]);
        }
    }
}

impl Resort {
    pub(super) fn moving(&self,m:&mut Mesh,cam:Camera,aspect:f64,i:usize,seats:usize)->[f32;4] {
        let time=self.ticks as f64*DT;
        let s=&self.seats[i];
        if matches!(s.gear,HELI|PILOT) {
            deck::draw(m,s.motor.apron,cam.eye);
            deck::draw(m,s.motor.landing.deck,cam.eye);
            deck::draw_summit_exit(m,s.motor.landing.deck,cam.eye);
        }
        if (cam.eye-v3(-205.,0.,2475.)).length_sq()<650.*650. {village::windsock(m,time,s.air_at_tick(self.storm));}
        if s.event.active {village::skyline(m,s,&self.seats[..seats],cam.eye,time,self.storm);}
        village::carriers(m,time,cam.eye,&self.seats[..seats]);
        self.traffic.draw(m,&cam,s,time);
        if s.boxes.active {box_art::draw(m,cam.eye);}
        for (j,other) in self.seats[..seats].iter().enumerate() {
            // Two bookings on one route share a pad. Each pilot sees
            // their own flight and party, never two overlapping rotors.
            if i!=j && s.shared_charter(other) {continue}
            other.show(m,j==1,time,(i==j && s.first_person).then_some((cam,aspect)));
            if let Some(peer)=&other.job.opponent && other.phase!=Phase::Lift {
                peer.wake.draw(m,&cam,peer.rider.sport==Sport::Board);
            }
            other.wake.draw(m,&cam,other.rider.sport==Sport::Board);
        }
        let finish=if s.drone.active {
            powered::course::draw(m,s.rider.z,s.next);
            village::runout(m,&self.seats[..seats],cam.eye,time);
            [skyline::X as f32,powered::FINISH as f32,14.,1.]
        }else{course::draw(m,s,cam.eye,time,self.storm)};
        if self.storm {spray::flurries(m,&cam,time);}
        finish
    }

    pub(crate) fn draw(&self,renderer:&mut Renderer,display:(u32,u32),out:&wgpu::TextureView,seats:usize) {
        let panes=guns_render::panes::cut(display,seats);
        let views:Vec<_>=self.seats[..seats].iter().enumerate().map(|(i,s)| {
            let [_,_,width,height_px]=panes[i];
            let aspect=f64::from(width)/f64::from(height_px.max(1));
            let cam=s.camera(aspect);
            let mut m=renderer.alpine.moving_mesh(&cam,aspect);
            let finish=self.moving(&mut m,cam,aspect,i,seats);
            (cam,m,finish)
        }).collect();
        renderer.alpine.draw(&renderer.gpu,display,out,&self.terrain,views,if self.storm {0.86}else{0.});
    }

    pub(crate) fn overlay(&self,display:(u32,u32),seats:usize)->Overlay {
        let mut o=Overlay::new(display);
        let k=1080./display.1.max(1) as f32;
        for (i,[x,y,w,h]) in guns_render::panes::cut(display,seats).into_iter().enumerate() {
            let [x,y,w,h]=[x,y,w,h].map(|n|n as f32*k);
            let s=&self.seats[i];
            let r=&s.rider;
            let accent=if i==0 {[0.37,0.83,1.,1.]}else{[1.,0.71,0.19,1.]};
            let ink=[0.005,0.018,0.032,0.96];
            let unit=(w/850.).min(h/850.).min(1.22);
            let centre=x+w/2.;
            let row=|o:&mut Overlay,text:&str,cy:f32,size:f32,col| {
                let font=(size*unit).min(w*0.9/Overlay::figures_width(text,1.).max(1.));
                let width=Overlay::figures_width(text,font)+font*1.35;
                o.panel([centre-width/2.,cy-font*0.95],[width,font*1.9],font*0.18,ink);
                o.figures(text,[centre,cy+font*0.48],Align::Middle,font,col);
            };
            let touch=s.device==Device::Touch;
            let keys=matches!(s.device,Device::Keyboard|Device::None);
            let remote=s.device==Device::Remote;
            let action=if touch {"TAP"}else if keys {"SPACE"}else if remote {"CLICK"}else{"A"};
            let back=if touch && s.helmet() {"RESET"}else if touch {"TAP TO RESET"}
                else if keys {"TAB  EXIT"}else if remote {"PLAY  RESET"}else{"B  EXIT"};
            let j=&s.job;
            let wlt=j.wallet;
            let alt=if keys {"J"}else if touch {"TAP"}else if remote && s.phase==Phase::Finish {"UP"}else if remote {"CLICK TOP"}else {"LB"};
            let fit=|o:&mut Overlay,label:&str,cx:f32,cy:f32,span:f32,sz:f32,color| {
                let font=(sz*unit).min(span/Overlay::figures_width(label,1.).max(1.));
                o.figures(label,[cx,cy+font*0.48],Align::Middle,font,color);
            };
            let margin=w*0.028;
            let left=x+margin;
            let right=x+w-margin;
            let sw=right-left;
            let top=y+h*0.028;
            let bar=h*0.065;
            if s.away {
                o.panel([left,top],[sw,bar],3.,ink);
                o.panel([left,top],[sw*0.005,bar],0.,accent);
                let name=if seats==1 {"ALYESKA".into()}else{format!("P{}  ALYESKA",i+1)};
                fit(&mut o,&name,left+sw*0.19,top+bar*0.5,sw*0.30,21.,[1.;4]);
                fit(&mut o,if s.releasing {"HOLD"} else {"OFFLINE"},left+sw*0.86,top+bar*0.5,sw*0.25,18.,accent);
                let status = if s.phase == Phase::Lift { "STILL ON LIFT" } else { "PAUSED" };
                row(&mut o,&format!("P{}  {status}",i+1),y+h*0.41,32.,accent);
                row(&mut o,if s.releasing {"RELEASE CONTROLS"} else {"PRESS A TO REJOIN"},y+h*0.50,27.,[1.;4]);
                continue
            }
            if s.drone.active && s.phase!=Phase::Ready {
                instruments::draw(&mut o,s,[x,y,w,h],accent,action);
                continue
            }
            if s.phase==Phase::Riding && s.freestyle() && !s.boxes.active {
                let player=if seats==1 {""}else if i==0 {"P1"}else{"P2"};
                let select=if remote {"DOWN"}else{alt};
                let controls=refinery::Keys{action,select,back:if touch {"RESET"}else{back},player};
                refinery::draw(&mut o,s,[x,y,w,h],accent,controls);
                continue
            }
            let rival=|| {
                let name=park::LOCALS[j.rival];
                if s.gear==2 {
                    let Some(peer)=&j.opponent else {
                        return format!("{name}   {} CR   /   FLY 2 S AND LAND",s.stake())
                    };
                    if !s.flight.qualified() {
                        return format!("{name}   /   YOUR AIR  {:.1} OF 2 S",f64::from(s.flight.airborne)*DT)
                    }
                    if peer.job.failed {return format!("{name}   /   DID NOT FINISH")}
                    if peer.phase==Phase::Finish {return format!("{name}   LANDED   {}",clock(peer.ticks))}
                    let other=&peer.rider;
                    if other.z>=ENDS[s.run] || r.z>=ENDS[s.run] {
                        let state=if other.grounded {"SKIS DOWN".into()}else{format!("{:.0} M HIGH",peer.flight.clearance)};
                        return format!("{name}   /   {state}")
                    }
                    let lead=r.z-other.z;
                    let state=if lead.abs()<1. {"LEVEL".into()}else{
                        format!("{:.0} M {}",lead.abs(),if lead>0. {"AHEAD"}else{"BEHIND"})
                    };
                    return format!("{name}   /   YOU  {state}")
                }
                if s.gear<2 && s.run!=PARK {
                    let Some(peer)=&j.opponent else {
                        return format!("{name}    {} CR    /    MISS  +{} S",s.stake(),traverse::MISS_SECONDS)
                    };
                    if peer.job.failed {return format!("{name}   /   DID NOT FINISH")}
                    if peer.phase==Phase::Finish {return format!("{name}   FINISHED   {}",clock(peer.race_time()))}
                    if let Some((gate,delta))=s.split(peer) {
                        let gap=if delta==0 {"EVEN".into()}else{
                            let state=if delta<0 {"AHEAD"}else{"BEHIND"};
                            format!("{:.2} S {state}",delta.abs() as f64*DT)
                        };
                        return format!("{name}   /   GATE {gate}   /   {gap}")
                    }
                    return format!("{name}   /   MISS  +{} S",traverse::MISS_SECONDS)
                }
                if let Some(peer)=&j.opponent {
                    return format!("YOU  {}    /    {}  {}",s.points,park::LOCALS[j.rival],peer.points)
                }
                let goal=format!("{} PTS",park::preview(j.rival));
                format!("{}    {} CR    BEAT {goal}",park::LOCALS[j.rival],s.stake())
            };
            if s.phase==Phase::Ready {
                let player=if seats==1 {0}else{i+1};
                let area=[x,y,w,h];
                let bet=if s.gear<SLED && s.stake()>0 {rival()}else{String::new()};
                start::upper(&mut o,s,area,player,self.storm);
                start::lower(&mut o,s,area,player,&bet);
                continue
            }
            o.panel([left,top],[sw,bar],3.,ink);
            o.panel([left,top],[sw*0.005,bar],0.,accent);
            if !s.helmet() {
                let mark=bar.min(sw*0.075);
                let peak=|a:f32,b:f32|[left+sw*0.021+mark*a*0.68,top+bar*0.5+mark*(b-0.5)];
                for (p,q) in [((0.,0.73),(0.45,0.24)),((0.45,0.24),(0.88,0.73)),((0.57,0.59),(0.8,0.35)),((0.8,0.35),(1.17,0.73))] {
                    o.line(peak(p.0,p.1),peak(q.0,q.1),3.*unit,accent);
                }
                let title=if touch && s.phase==Phase::Riding && s.can_look() {"VIEW".into()}else if seats==1 {"ALYESKA".into()}else{format!("P{}  ALYESKA",i+1)};
                fit(&mut o,&title,left+sw*0.19,top+bar*0.5,sw*0.205,21.,[1.;4]);
                fit(&mut o,if self.storm {"SNOW"}else{"CLEAR"},left+sw*0.405,top+bar*0.5,sw*0.16,18.,accent);
                fit(&mut o,&format!("{} CR",wlt.cash),left+sw*0.625,top+bar*0.5,sw*0.21,23.,[1.,0.73,0.27,1.]);
            }
            fit(&mut o,back,left+sw*0.86,top+bar*0.5,sw*0.25,18.,[1.;4]);
            let a=y+h*0.815;
            let b=y+h*0.92;
            let guide=s.gear==GUIDE;
            match s.phase {
                Phase::Ready=>unreachable!(),
                Phase::Down(_)=>{
                    // Leave the low hand and the trailing pole visible.
                    let centre=if s.on_runout() {b}else{a};
                    row(&mut o,s.line.miss.hint(),centre,26.,[1.;4]);
                }
                Phase::Lift=>{
                    let i=LIFT[s.run];
                    let remaining=((1.-s.lift)*lift::rope(i).seconds).ceil() as u32;
                    let camera=if keys {"C  VIEW"}else if remote {"UP  VIEW"}else if touch {"DRAG  LOOK"}else{"Y  VIEW"};
                    row(&mut o,&format!("{}   {} M    {}M {:02}S",LIFTS[i].0,r.y.round(),remaining/60,remaining%60),a,23.,accent);
                    row(&mut o,&format!("{camera}    /    {action}  SKIP"),b,23.,[1.;4]);
                }
                Phase::Finish=>{
                    if s.run==PARK && s.gear<2 {
                        let wide=w>=1.15*h;
                        let width=if wide {(sw*0.52).min(h*0.88)}else{sw.min(h*0.88)};
                        let centre=if wide {centre+sw*0.225}else{centre};
                        let x0=centre-width*0.5;
                        let first=y+h*if wide {0.165}else{0.46};
                        let pitch=h*if wide {0.095}else{0.052};
                        o.panel([x0,first],[width,pitch*5.78],5.,ink);
                        let versus=j.opponent.as_ref();
                        let (label,measure,player)=if versus.is_some() {(0.375,0.49,0.714)}else{(0.465,0.62,0.88)};
                        if versus.is_some() {
                            fit(&mut o,"REFINERY",x0+width*0.255,first+pitch*0.53,width*0.4,25.,accent);
                            fit(&mut o,"YOU",x0+width*0.714,first+pitch*0.53,width*0.14,20.,[1.;4]);
                            fit(&mut o,park::LOCALS[j.rival],x0+width*0.883,first+pitch*0.53,width*0.19,20.,accent);
                        }else{
                            fit(&mut o,if s.boxes.active {"BOX LINE   /   SLIDE SCORES"}else{"REFINERY   /   JUMP SCORES"},centre,first+pitch*0.53,width*0.94,25.,accent);
                        }
                        for (index,entry) in s.line.card.iter().enumerate() {
                            let cy=first+pitch*(1.48+index as f32);
                            let (name,score)=if s.boxes.active {
                                s.boxes.card[index].map_or_else(||("MISSED".into(),0),|c|(c.label(s.gear==1),c.points))
                            }else{match entry {
                                None=>("MISSED".into(),0),
                                Some(e) if e.miss!=park::Miss::None=>("FALL".into(),0),
                                Some(e)=>(e.trick.name(s.gear==1),e.points),
                            }};
                            o.line([x0+width*0.035,cy-pitch*0.48],[x0+width*0.965,cy-pitch*0.48],1.5*unit,[0.24,0.39,0.48,1.]);
                            fit(&mut o,&format!("0{}",index+1),x0+width*0.085,cy,width*0.10,21.,accent);
                            let bonus=entry.map_or(0,|e|e.bonus);
                            let name_y=if bonus==0 {cy}else{cy-pitch*0.15};
                            fit(&mut o,&name,x0+width*label,name_y,width*measure,23.,[1.;4]);
                            if bonus!=0 {fit(&mut o,&format!("INCLUDES {} CHAIN BONUS",bonus),x0+width*label,cy+pitch*0.22,width*measure,16.,accent);}
                            if let Some(peer)=versus {
                                let other=peer.line.card[index].map_or_else(||"-".into(),|e|e.points.to_string());
                                fit(&mut o,&other,x0+width*0.883,cy,width*0.14,26.,accent);
                            }
                            fit(&mut o,&score.to_string(),x0+width*player,cy,width*0.14,28.,[1.;4]);
                        }
                        let footer=if let Some(peer)=versus {
                            format!("YOU  {}    /    {}  {}    /    FALLS  {}",s.points,park::LOCALS[j.rival],peer.points,s.falls)
                        }else{
                            let best=if s.boxes.active {s.boxes.best[s.gear]}else{s.high[s.gear]};
                            format!("BEST {best} PTS   /   FALLS {}",s.falls)
                        };
                        fit(&mut o,&footer,centre,first+pitch*5.35,width*0.94,20.,accent);
                    }
                    if s.event.active {
                        let e=&s.event;
                        let gold=[1.,0.75,0.26,1.];
                        let title=match s.flight.touchdown {
                            Some(d) if d<=2.25=>"BULLSEYE",
                            Some(d) if d<=10.=>"INSIDE RING",
                            Some(_)=>"OUTSIDE RING",
                            None=>"SKI FINISH",
                        };
                        let offset=s.flight.touchdown.map_or_else(||"NO AIR LANDING".into(),|d|format!("{d:.1} M FROM CENTRE"));
                        let width=sw.min(h*1.24);
                        let x0=centre-width*0.5;
                        let summary=y+h*0.12;
                        let results=y+h*0.71;
                        o.panel([x0,summary],[width,h*0.132],4.,ink);
                        let mark=x0+width*0.36;
                        fit(&mut o,title,mark,summary+h*0.040,width*0.67,33.,gold);
                        fit(&mut o,&offset,mark,summary+h*0.097,width*0.68,21.,[1.;4]);
                        let edge=x0+width*0.72;
                        o.line([edge,summary+h*0.016],[edge,summary+h*0.116],unit,accent);
                        let cue=match e.wave {
                            0 if touch=>"WAVE".into(),
                            0=>format!("{alt}  WAVE"),
                            1..=210=>"WAVING".into(),
                            _=>"CHEERS".into(),
                        };
                        fit(&mut o,&cue,x0+width*0.86,summary+h*0.066,width*0.25,23.,if e.wave>0 {gold}else{accent});
                        o.panel([x0,results],[width,h*0.255],4.,ink);
                        let launch=if e.relaunch {150}else{0};
                        let values=[
                            ("GATES",format!("{} / 9",e.hits)),
                            ("CABLE",format!("{:.0} M",e.cable_metres)),
                            ("LAUNCH",format!("+{launch}")),
                            ("LANDING",format!("+{}",e.landing)),
                            ("FALLS",if s.falls==0 {"0".into()}else{format!("-{}",s.falls*100)}),
                        ];
                        for (j,(name,val)) in values.iter().enumerate() {
                            let cx=x0+width*(j as f32+0.5)/5.;
                            fit(&mut o,name,cx,results+h*0.032,width*0.18,17.,accent);
                            fit(&mut o,val,cx,results+h*0.079,width*0.18,24.,[1.;4]);
                        }
                        o.line([x0+width*0.025,results+h*0.112],[x0+width*0.975,results+h*0.112],unit,accent);
                        fit(&mut o,&j.receipt,centre,results+h*0.152,width*0.94,28.,gold);
                        let next=format!("{}   /   {:.1} S AIR   /   {action}  LIFT",clock(s.ticks),s.flight.airborne as f64*DT);
                        fit(&mut o,&next,centre,results+h*0.215,width*0.94,20.,[1.;4]);
                        continue
                    }
                    if s.gear==2 {
                        if s.run==PARK && let Some(miss)=s.flight.touchdown {
                            let hit=if miss<=2.25 {"BULLSEYE"}else if miss<=10. {"INSIDE RING"}else{"OUTSIDE RING"};
                            row(&mut o,&format!("{hit}    /    {miss:.1} M FROM CENTRE"),y+h*0.60,25.,accent);
                        }
                        row(&mut o,&format!("PEAK CLEARANCE  {:.1} M    /    FALLS {}",s.flight.peak,s.falls),y+h*0.68,24.,[1.;4]);
                    }
                    if guide {
                        let tip=s.request_tip();
                        let amount=if j.failed {"NO TIP".into()}else{format!("TIP +{tip} CR")};
                        // Keep the skis and the supporting hand clear of the review.
                        row(&mut o,&format!("{}   /   {amount}",s.client().request.label()),y+h*0.165,22.,accent);
                        row(&mut o,if j.failed {s.client().bad}else{s.client().good},y+h*0.255,25.,[1.;4]);
                        row(&mut o,&format!("{alt}  RATE {}    {}/5",s.client().name,wlt.ratings[j.client]),y+h*0.72,22.,accent);
                    }
                    if s.gear==PILOT && s.motor.landing.elapsed>0. {
                        let pad=&s.motor.landing;
                        row(&mut o,&format!("OFFSET {:.1} M   /   SINK {:.1} M/S   /   SLIDE {:.1} M/S",
                            (pad.deck.x-r.x).abs(),pad.sink,pad.slide.abs()),y+h*0.69,22.,[1.;4]);
                    }
                    if !s.freestyle() && let Some(peer)=&j.opponent {
                        let ride=s.stop.is_some();
                        let wide=ride && w>=1.15*h;
                        let width=if wide {(sw*0.52).min(h*0.91)}else{sw.min(h*0.91)};
                        let start=centre-width*0.5+if wide {sw*0.225}else{0.};
                        let pitch=(h*0.075).min(width*0.135);
                        let top=y+h*if ride && !wide {0.48}else{0.16};
                        o.panel([start,top],[width,pitch*3.25],5.,ink);
                        let cells=|o:&mut Overlay,idx:f32,labels:[&str;4],size:f32,color| {
                            let cy=top+pitch*(idx+0.6);
                            for (col,label) in labels.iter().enumerate() {
                                fit(o,label,start+width*(0.125+col as f32*0.25),cy,width*0.22,size,color);
                            }
                        };
                        let flying=s.gear==2;
                        let headings=if flying {["PILOT","AIR","PEAK","TIME"]}else{["RIDER","TIME","PENALTY","TOTAL"]};
                        cells(&mut o,0.,headings,19.,accent);
                        for (idx,(name,seat)) in [("YOU",s),(park::LOCALS[j.rival],peer.as_ref())].into_iter().enumerate() {
                            let y0=top+pitch*(idx as f32+1.08);
                            o.line([start+width*0.03,y0],[start+width*0.97,y0],1.5*unit,[0.24,0.39,0.48,1.]);
                            let status=if seat.job.failed || flying && seat.phase==Phase::Finish && !seat.flight.qualified() {"DNF".into()}else if seat.phase!=Phase::Finish {"RACING".into()}else{clock(seat.race_time())};
                            let (first,second)=if flying {
                                (format!("{:.1} S",f64::from(seat.flight.airborne)*DT),format!("{:.0} M",seat.flight.peak))
                            }else{(clock(seat.ticks),format!("+{} S",seat.penalty()))};
                            cells(&mut o,idx as f32+1.,[name,&first,&second,&status],25.,if idx==0 {[1.;4]}else{accent});
                        }
                    }
                    if s.awaiting_result() {
                        let waiting=if s.freestyle() {"LAST JUMP"}else{"FINISHING"};
                        row(&mut o,&format!("{}   /   {waiting}",park::LOCALS[j.rival]),a,25.,accent);
                        continue
                    }
                    let report=if j.receipt.is_empty() {format!("{}    BEST  {}",clock(s.ticks),clock(s.best[s.gear.min(2)][s.run]))}else{j.receipt.clone()};
                    row(&mut o,&report,a,30.,accent);
                    let next=if j.failed {"RETRY"}else if matches!(s.gear,PILOT|HELI) {
                        if s.drop_gear==0 {"GET SKIS"}else{"GET BOARD"}
                    }else if s.machine() {"UNLOAD"}else{"LIFT"};
                    let result=if s.gear==2 {format!("{:.1} S AIR",s.flight.airborne as f64*DT)}else if s.gear>=SLED {format!("{} {}",wlt.jobs,if wlt.jobs==1 {"JOB"}else{"JOBS"})}else if s.run==PARK {format!("{} PTS",s.points)}else{format!("{} / {} GATES",s.gates,s.next)};
                    row(&mut o,&format!("{result}    {}    {action}  {next}",clock(s.ticks)),b,24.,[1.;4]);
                }
                Phase::Riding=>{
                    let final_leg=s.gear==PILOT && s.motor.flight>=motor::FINAL;
                    let status=if final_leg {format!("{:.1} M AGL",r.y-s.motor.landing.floor(r.x))}
                        else if s.gear==PILOT {format!("{:.0} M CLEARANCE",r.y-height(r.x,r.z))}
                        else if s.event.riding {"ON CABLE".into()}
                        else if s.boxes.on_deck(r) {format!("{:.1} M SLIDE",s.boxes.slide.metres)}
                        else if !r.grounded {format!("{:.1} M AIR",r.y-height(r.x,r.z))}
                        else if s.event.active {format!("{:.0} M LEFT",(2475.-r.z).max(0.))}
                        else {format!("{:.0} M LEFT",(1.-s.progress())*(ENDS[s.run]-RUNS[s.run].2))};
                    let width=sw;
                    o.panel([centre-width/2.,y+h*0.98],[width,4.*unit],0.,ink);
                    o.panel([centre-width/2.,y+h*0.98],[width*s.progress() as f32,4.*unit],0.,accent);
                    let elapsed=if j.opponent.is_some() && s.run!=PARK {s.race_time()}else{s.ticks};
                    if s.helmet() {
                        let mid=top+bar*0.5;
                        let speed=format!("{:.0} KM/H",r.speed()*3.6);
                        if touch {
                            fit(&mut o,"VIEW",left+sw*0.10,mid,sw*0.16,21.,accent);
                        }
                        if touch && w<h {
                            fit(&mut o,&speed,left+sw*0.31,mid,sw*0.21,25.,[1.;4]);
                            fit(&mut o,&status,left+sw*0.59,top+bar*0.30,sw*0.27,20.,accent);
                            fit(&mut o,&clock(elapsed),left+sw*0.59,top+bar*0.72,sw*0.27,20.,[1.;4]);
                        }else{
                            let (left,sw)=if touch {(left+sw*0.19,sw*0.73)}else{(left,sw)};
                            fit(&mut o,&speed,left+sw*0.12,mid,sw*0.20,26.,[1.;4]);
                            fit(&mut o,&status,left+sw*0.37,mid,sw*0.24,21.,accent);
                            fit(&mut o,&clock(elapsed),left+sw*0.62,mid,sw*0.19,21.,[1.;4]);
                        }
                    }else{
                        o.panel([left,y+h*0.87],[sw,h*0.097],3.,ink);
                        fit(&mut o,&format!("{:.0} KM/H",r.speed()*3.6),left+sw*0.155,b,sw*0.27,32.,[1.;4]);
                        fit(&mut o,&status,centre,b,sw*0.39,22.,accent);
                        fit(&mut o,&clock(elapsed),right-sw*0.15,b,sw*0.25,25.,[1.;4]);
                    }
                    if j.offer>0 {
                        let quote=if guide {format!("{}   /   {}",s.client().name,s.client().pitch[j.offer-1])}else{["","GET MY GOOD SIDE","CLOSER TO THE RIDGE","I WANT TO COUNT THE TREES"][j.offer].into()};
                        row(&mut o,&quote,y+h*0.17,28.,[1.;4]);
                        let risk=if guide {format!("MAX {:.0} KM/H",(s.limit(j.offer)*3.6).floor())}else{["","DRIFT + SINK","STRONG DRIFT + SINK","HARD DRIFT + SINK"][j.offer].into()};
                        let tip=[0,20,55,140][j.offer];
                        if touch {
                            // The broad tap area is also reachable while
                            // the other thumb keeps flying or guiding.
                            let wide=w>h;
                            let span=sw;
                            let x0=centre-span*0.5;
                            let cy=y+h*0.255;
                            let tall=h*if wide {0.112}else{0.08};
                            let button=span*0.46;
                            o.panel([x0,cy-tall/2.],[span,tall],3.,ink);
                            o.panel([x0,cy-tall/2.],[button,tall],3.,accent);
                            fit(&mut o,&format!("TAP +{tip} CR"),x0+button*0.5,cy,button*0.9,34.,ink);
                            fit(&mut o,&risk,x0+span*0.73,cy-tall*0.19,span*0.5,25.,[1.;4]);
                            fit(&mut o,"WAIT TO PASS",x0+span*0.73,cy+tall*0.19,span*0.5,24.,accent);
                            let left=f64::from(j.until.saturating_sub(s.ticks))/480.;
                            o.panel([x0,cy+tall/2.],[span*left as f32,4.*unit],0.,accent);
                        }else{
                            row(&mut o,&format!("{action}  +{tip} CR    {risk}    WAIT TO PASS"),y+h*0.255,22.,accent);
                        }
                    }else if guide && j.hazard==0. {
                        row(&mut o,&s.request_status(),y+h*0.16,23.,accent);
                    }else if s.event.active {
                        let e=&s.event;
                        let wind=s.flight.wind_label(r.yaw);
                        let cy=if s.helmet() || r.z>=ENDS[PARK] {0.73}else{0.145};
                        row(&mut o,&format!("{} / 9   {} PTS    /    {wind}",e.hits,e.score()),y+h*cy,20.,accent);
                    }else if s.stake()>0 {row(&mut o,&rival(),y+h*0.145,22.,accent);}
                    if guide {
                        let brake=if keys || remote {"DOWN"}else if touch {"DRAG DOWN"}else{"LT"};
                        let warn=[1.,0.67,0.27,1.];
                        let limit=s.limit(j.risk);
                        let distance=s.check_distance().unwrap_or(0.).max(0.);
                        let (message,color)=match j.bypass {
                            Some(true)=>(format!("BYPASS   /   PARTY SAFE   +{} CR",j.bonus),accent),
                            Some(false)=>(format!("{} MISSED THE TURN",s.client().name),warn),
                            None if j.risk==0=>(format!("KEEP THE PARTY TOGETHER   /   {brake} TO BRAKE"),accent),
                            None=>{
                                let safe=s.can_bypass(j.risk);
                                let cue=if safe {"HOLD"}else if !r.grounded {"LAND"}else{brake};
                                (format!("FORK {:.0} M   /   {cue}   MAX {:.0} KM/H   +{} CR",distance,(limit*3.6).floor(),j.bonus),
                                    if safe {accent}else{warn})
                            }
                        };
                        row(&mut o,&message,a,23.,color);
                    }else if final_leg {
                        let pad=&s.motor.landing;
                        let dx=pad.deck.x-r.x;
                        let aligned=pad.aligned(r.x);
                        let warn=[1.,0.65,0.19,1.];
                        let climb=if touch {"DRAG UP"}else if keys || remote {"UP"}else{"RT"};
                        let cue=if !aligned {if dx>0. {"STEER LEFT"}else{"STEER RIGHT"}}
                            else if !pad.manual {"TAKE CONTROL"}
                            else if pad.sink>motor::SINK {climb}
                            else if pad.slide.abs()>motor::SLIDE {"EASE STEERING"}
                            else if pad.sink<0.2 {"RELEASE TO DESCEND"}else{"ON TARGET"};
                        let tint=if pad.manual && aligned && pad.stable() {accent}else{warn};
                        row(&mut o,&format!("{}   /   {:.1} M FROM CENTRE",cue,dx.abs()),y+h*0.16,24.,tint);
                        row(&mut o,&format!("{} {:.1} M/S    SLIDE {:.1} M/S",
                            if pad.sink.abs()<0.05 {"HOVER"}else if pad.sink<0. {"CLIMB"}else{"SINK"},pad.sink.abs(),pad.slide.abs()),y+h*0.74,22.,tint);
                        let fare=s.wage()+j.bonus;
                        let message=if aligned && !pad.manual {
                            format!("{climb} TO LIFT   /   RELEASE TO LAND   /   {fare} CR")
                        }else{
                            let landing=if !aligned {"HOVER ASSIST"}else if !pad.stable() {"CHECK SPEED"}else{"RELEASE TO LAND"};
                            format!("{climb}  LIFT    /    {landing}    /    {fare} CR")
                        };
                        row(&mut o,&message,a,21.,[1.;4]);
                    }else if s.machine() {
                        let msg=match s.gear {
                            HELI=>format!("{action}  SKIP TO DROP"),
                            PILOT=>{
                                let lift=if keys || remote {"UP"}else if touch {"DRAG UP"}else{"RT"};
                                let offset=s.motor.distance;
                                let side=if offset>2. {"STEER LEFT"}else if offset< -2. {"STEER RIGHT"}else{"CENTRED"};
                                format!("{lift}  CLIMB    /    {side}  {:.0} M    /    {} CR",offset.abs(),s.wage()+j.bonus)
                            },
                            CAT=>{
                                let dist=r.z-s.stop_z();
                                let name=if s.motor.aboard {"SUMMIT"}else{"PICKUP"};
                                let drive=if keys || remote {"UP"}else if touch {"DRAG UP"}else{"RT"};
                                let brake=if keys || remote {"DOWN"}else if touch {"DRAG DOWN"}else{"LT"};
                                let hint=if s.motor.dwell>0 {
                                    let doors=if s.motor.aboard {"UNLOADING"}else{"BOARDING"};
                                    format!("{doors}   /   {:.1} S",f64::from(motor::BOARD_TICKS-s.motor.dwell)*DT)
                                }else if s.in_bay() {format!("{brake}   BRAKE TO A STOP")}
                                else if dist.abs()<=motor::BAY {"ALIGN BETWEEN FLAGS".into()}
                                else if dist<0. {format!("{name}   /   {:.0} M BEHIND",-dist)}
                                else {format!("{name}   /   {dist:.0} M   /   {} ON BOARD",if s.motor.aboard {3}else{0})};
                                row(&mut o,&hint,y+h*0.16,28.,if s.in_bay() {accent}else{[1.;4]});
                                if s.motor.dwell>0 {"DOORS OPEN   /   BRAKE LOCKED".into()}else{
                                    let (gear,other)=if s.motor.reverse {("REVERSE","FORWARD")}else{("DRIVE","REVERSE")};
                                    format!("{drive}  {gear}   {brake}  BRAKE   {action}  {other}")
                                }
                            },
                            GROOM=>format!("UP  DRIVE    {action}  {}    {:.0} PERCENT",if s.motor.tool {"RAISE"}else{"LOWER BLADE"},100.*s.motor.cut/(ENDS[s.run]-RUNS[s.run].2)),
                            _=>{
                                let gear=if s.motor.reverse {"FORWARD"}else{"REVERSE"};
                                let (drive,brake,view)=if touch {("DRAG UP","DOWN","")}
                                    else if keys {("UP","DOWN","   C VIEW")}
                                    else if remote {("SLIDE UP","DOWN","   PRESS UP VIEW")}
                                    else {("RT","LT","   Y VIEW")};
                                format!("{drive} DRIVE   {brake} BRAKE   {action} {gear}{view}")
                            }
                        };
                        let line=if s.gear==SLED {y+h*0.145}else{a};
                        row(&mut o,if s.motor.limiter>0. {"BOUNDARY   /   TURN BACK"}else{&msg},line,22.,accent);
                    }else if s.gear==2 {
                        // Keep the final approach clear once the timing line passes
                        // under the wing, including the last instant before contact.
                        let high=s.helmet() || r.z>=ENDS[s.run];
                        if let Some(hit)=s.flight.predicted.filter(|p|p.ticks>22) {
                            let aspect=f64::from(w/h);
                            if let Some((u,v))=s.camera(aspect).project(aspect,hit.point) {
                                let px=centre+w*0.5*u as f32;
                                let py=y+h*0.5*(1.-v as f32);
                                let tint=if hit.hard {[1.,0.39,0.08,1.]}
                                    else if s.run==PARK && hit.in_ring() {[0.29,1.,0.64,1.]}else{accent};
                                // Open brackets leave the snow and the pilot visible.
                                let radius=24.*unit;
                                let floor=if s.helmet() {0.92}else if high {0.855}else{0.69};
                                let ceiling=if high {0.34}else{0.21};
                                if px-radius>left && px+radius<right && py-radius>y+h*ceiling && py+radius<y+h*floor {
                                    for sign in [-1.,1.] {
                                        let tip=[px+sign*radius,py];
                                        for d in [-1.,1.] {
                                            let end=[px+sign*radius*0.53,py+d*radius*0.49];
                                            o.line(tip,end,7.*unit,ink);
                                            o.line(tip,end,3.5*unit,tint);
                                        }
                                    }
                                }
                            }
                        }
                        let y=if high {y-h*if s.stake()>0 {0.53}else{0.60}}else{y};
                        let a=y+h*0.815;
                        let brake=if keys {"DOWN"}else if touch {"DRAG DOWN"}else if remote {"DOWN"}else{"LT"};
                        if s.event.riding {
                            let half=sw.min(h*0.88)*0.32;
                            let mid=y+h*0.75;
                            let offset=s.event.balance.clamp(-1.,1.) as f32;
                            let safe=[0.38,0.97,0.66,1.];
                            let danger=[1.,0.41,0.19,1.];
                            o.panel([centre-half-7.*unit,mid-12.*unit],[2.*half+14.*unit,24.*unit],3.,ink);
                            for (lo,hi,col) in [(-1.,-0.78,danger),(-0.78,-0.30,accent),(-0.30,0.30,safe),(0.30,0.78,accent),(0.78,1.,danger)] {
                                o.line([centre+half*lo,mid],[centre+half*hi,mid],5.*unit,col);
                            }
                            let marker=centre+half*offset;
                            o.line([marker,mid-9.*unit],[marker,mid+9.*unit],5.*unit,[1.;4]);
                        }else if !r.grounded {
                            let direction=if r.vy>0. {"CLIMB"}else{"SINK"};
                            row(&mut o,&format!("{direction}  {:.1} M/S    /    BANK  {:.0} DEG",r.vy.abs(),r.edge.to_degrees().abs()),y+h*0.746,21.,[1.;4]);
                        }
                        let warning=s.flight.stall_cue(r);
                        let cue=if let Some(message)=warning {message.into()}
                        else if s.event.active && r.z<ENDS[PARK] && (r.z<skyline::KICK || r.canopy_requested()) {
                            s.event.cue(r,s.ticks,action)
                        }else{s.flight.cue(r,s.run,action,brake)};
                        let colour=if warning.is_some() && r.wing_stall>=0.48 {[1.,0.69,0.34,1.]}else{accent};
                        row(&mut o,&cue,a,23.,colour);
                    }else if s.boxes.active && (r.grounded || s.boxes.slide.lost) {
                        let cy=y+h*if s.helmet() {0.185}else{0.783};
                        let span=sw.min(h*0.90);
                        let half=span*0.172;
                        let lane=boxes::lane(s.offset);
                        if s.boxes.slide.lost {
                            row(&mut o,"SLIP   /   NO SCORE",cy,23.,[1.,0.62,0.29,1.]);
                        }else if let Some(i)=s.boxes.support {
                            let roll=s.boxes.pose[2] as f32;
                            let warn=roll.abs()>0.55;
                            let tone=if warn {[1.,0.58,0.22,1.]}else{[0.47,0.97,0.73,1.]};
                            let prompt=if warn {if roll>0. {"LEAN LEFT".into()}else{"LEAN RIGHT".into()}}
                                else if !s.boxes.on_deck(r) {"RIDE ON".into()}
                                else {format!("{action} POP")};
                            o.panel([centre-span/2.,cy-35.*unit],[span,70.*unit],4.,ink);
                            let side=span*0.343;
                            let slide=s.boxes.slide;
                            fit(&mut o,slide.name(),centre-side,cy-9.*unit,span*0.28,22.,[1.;4]);
                            fit(&mut o,&prompt,centre+side,cy-9.*unit,span*0.27,21.,tone);
                            o.line([centre-half,cy-9.*unit],[centre+half,cy-9.*unit],3.*unit,[0.45,0.57,0.67,1.]);
                            o.panel([centre-half*0.36,cy-13.*unit],[half*0.72,8.*unit],2.,[0.08,0.53,0.34,1.]);
                            o.panel([centre+half*roll-3.*unit,cy-22.*unit],[6.*unit,26.*unit],1.,tone);
                            let left=(boxes::end(i)-r.z).max(0.);
                            let hint=format!("BOX {}    /    {left:.0} M TO END    /    {} PTS",i+1,s.points);
                            fit(&mut o,&hint,centre,cy+19.*unit,span*0.96,17.,accent);
                        }else if let Some(c)=s.boxes.last.and_then(|i|s.boxes.card[i]).filter(|_|s.landed>0) {
                            row(&mut o,&format!("{}   +{}",c.label(s.gear==1),c.points),cy-h*0.035,25.,[1.;4]);
                            row(&mut o,&format!("{} PTS",s.points),cy+h*0.035,20.,accent);
                        }else if let Some(i)=(0..4).find(|&i|boxes::start(i)>r.z && s.boxes.card[i].is_none()) {
                            let dist=boxes::start(i)-r.z;
                            let dx=lane-r.x-r.vx*(dist/r.vz.max(2.)).min(0.8);
                            let cue=if dx.abs()<0.64 {"ON LINE"}else if dx>0. {"BEAR RIGHT"}else{"BEAR LEFT"};
                            let press=if keys || remote {"UP NOSE    /    DOWN TAIL"}else if touch {"DRAG UP OR DOWN TO PRESS"}else{"RT NOSE    /    LT TAIL"};
                            row(&mut o,&format!("BOX {}   /   {dist:.0} M   /   {cue}",i+1),cy-h*0.035,23.,[1.;4]);
                            row(&mut o,press,cy+h*0.035,20.,accent);
                        }else{row(&mut o,&format!("{} PTS    /    FINISH",s.points),cy,23.,accent);}
                    }else if (s.air>6 || s.boxes.active && s.air>0) && s.gear<2 {
                        let y=if s.helmet() {y-h*if s.stake()>0 {0.48}else{0.55}}else{y};
                        let refinery::Flight{cue,color,turn,angle,target,time,error,rescue,double,..}=refinery::Flight::read(s);
                        let width=sw.min(h*0.81);
                        let left=centre-width*0.5;
                        let meter=y+h*0.771;
                        o.panel([left,y+h*0.67],[width,h*0.177],4.,ink);
                        fit(&mut o,&format!("{turn} {:.0}",angle.to_degrees().abs()),left+width*0.175,y+h*0.718,width*0.31,21.,[1.;4]);
                        fit(&mut o,cue,centre,y+h*0.718,width*0.33,22.,color);
                        fit(&mut o,&format!("{time:.2} S"),left+width*0.849,y+h*0.718,width*0.26,21.,accent);
                        let span=width*0.425;
                        let zone=span*(park::WINDOW/std::f64::consts::FRAC_PI_2) as f32;
                        let offset=span*(error/std::f64::consts::FRAC_PI_2) as f32;
                        o.panel([centre-span,meter-h*0.005],[span*2.,h*0.010],0.,[0.37,0.45,0.49,1.]);
                        o.panel([centre-zone,meter-h*0.008],[zone*2.,h*0.016],0.,[0.10,0.58,0.40,1.]);
                        o.line([centre,meter-h*0.012],[centre,meter+h*0.012],2.*unit,[1.;4]);
                        o.panel([centre+offset-4.*unit,meter-h*0.017],[8.*unit,h*0.034],1.,color);
                        let tuck=if touch {"TAP".into()}else{format!("HOLD {action}")};
                        let forecast=if rescue {
                            format!("{tuck} TO TUCK    /    SPIN   {target} DEG")
                        }else if double {
                            let again=if s.flip>0 {"UP"}else{"DOWN"};
                            format!("{again} AGAIN    /    {tuck} TO TUCK")
                        }else if s.grab || s.held>0 {
                            let needed=s.line.grip.ticks().saturating_sub(s.held);
                            let state=if needed==0 {"SET".into()}else if s.line.remaining<park::OPEN+needed {"LATE".into()}
                                else {format!("HOLD {:.2} S",f64::from(needed)*DT)};
                            format!("{}  {state}    /    LANDING   {target} DEG",s.line.grip.name(s.gear==1))
                        }else if target>0 || s.flip!=0 || !s.tuck_lands(0.) {format!("LANDING   {target} DEG")}
                        else if s.release_needs_tuck() {format!("UP  DOWN   FLIP    /    {tuck} TO TUCK")}
                        else {format!("LANDING   {target} DEG    /    UP  DOWN   FLIP")};
                        fit(&mut o,&forecast,centre,y+h*0.813,width*0.94,17.,accent);
                    } else if s.landed>0 && s.trick>0 {
                        let y=if s.helmet() {y-h*if s.stake()>0 {0.53}else{0.60}}else{y};
                        let a=y+h*0.815;
                        row(&mut o,&format!("{}   +{}",s.last.name(s.gear==1),s.trick),y+h*0.744,27.,[1.;4]);
                        let chain=if s.chain>1 {format!("CHAIN {}    /    ",s.chain)}else{String::new()};
                        let mut total=format!("{chain}{} PTS",s.points);
                        if s.run==PARK && s.gear<2 && r.z<hill::JUMPS[3] {
                            let select=if remote {"DOWN"}else{alt};
                            total.push_str(&format!("    /    {select}  CHANGE  {}",s.line.grip.name(s.gear==1)));
                        }
                        row(&mut o,&total,a,21.,accent);
                    } else {
                        let angle=s.bearing();
                        let span=sw.min(h*0.82);
                        let half=span*0.175;
                        // In helmet view keep the gate strip above the slope, leaving
                        // room for the rival row and the rider's arms and equipment.
                        let guide_y=if s.stake()>0 {0.22}else{0.15};
                        let cy=if s.helmet() {y+h*guide_y}else{a};
                        let right=centre+span*0.335;
                        let left=centre-span*0.327;
                        let [_,z]=gate(s.run,s.next);
                        let label=if z>=ENDS[s.run] {"FINISH".into()}else{format!("GATE {}   {:.0} M",s.next+1,z-r.z)};
                        let cue=if r.speed()<4. && s.input.lean<=0.1 {
                            if keys {"UP  PUSH"}else if touch {"DRAG UP"}else if remote {"SWIPE UP"}else{"RT  PUSH"}
                        }else if angle.abs()>1.5 {"TURN BACK"}
                            else if angle.abs()>0.52 && r.speed()>13. {if angle>0. {"BRAKE RIGHT"}else{"BRAKE LEFT"}}
                            else if angle>0.14 {"RIGHT"}else if angle< -0.14 {"LEFT"}else{"ON LINE"};
                        o.panel([centre-span*0.5,cy-26.*unit],[span,52.*unit],4.,ink);
                        if let Some((_,hit))=s.stroke.gate.filter(|(at,_)|s.ticks-*at<105) {
                            let (word,color)=if hit {("CLEAR",[0.45,1.,0.74,1.])}else{(if j.opponent.is_some() {"MISS +2 S"}else{"MISS"},[1.,0.58,0.23,1.])};
                            o.panel([centre-span*0.49,cy-18.*unit],[6.*unit,36.*unit],1.,color);
                            fit(&mut o,&format!("{word}   {} / {}",s.gates,s.next),left,cy,span*0.255,21.,color);
                        }else{fit(&mut o,&label,left,cy,span*0.255,21.,[1.;4]);}
                        fit(&mut o,cue,right,cy,span*0.267,22.,accent);
                        o.line([centre-half,cy],[centre+half,cy],2.*unit,[0.44,0.58,0.65,1.]);
                        let zone=half*0.14;
                        o.panel([centre-zone,cy-6.*unit],[zone*2.,12.*unit],1.,[0.06,0.56,0.38,1.]);
                        let needle=centre+half*angle.clamp(-1.,1.) as f32;
                        o.panel([needle-3.*unit,cy-12.*unit],[6.*unit,24.*unit],1.,[1.;4]);
                        if s.ticks<720 {
                            let help=if keys {"LEFT / RIGHT  STEER    DOWN  BRAKE"}else if touch {"DRAG  STEER    DOWN  BRAKE"}else if remote {"SWIPE  STEER    DOWN  BRAKE"}else{"STICK  STEER    LT  BRAKE"};
                            let cy=guide_y+if s.helmet() {0.068}else{0.};
                            row(&mut o,&format!("{help}    {action}  JUMP"),y+h*cy,20.,accent);
                        }
                    }
                }
            }
        }
        o
    }
}

impl Seat {
    // Shoot back uphill from the runout. Keep the skier beside the
    // results on a TV and above them on a narrow phone or shared pane.
    fn runout_camera(&self,p:V3,stop:&runout::Stop,aspect:f64)->Camera {
        let table=self.freestyle() || self.job.opponent.is_some();
        let wide=aspect>=1.15;
        let pan=guns_core::math::smoothstep(f64::from(stop.age),0.,315.);
        let fov_y=0.80;
        let radius=if !table {4.45+1.65*(1.-aspect).max(0.)}
            else if wide {4.28}else{7.54};
        let angle=stop.bearing+stop.side*(0.51-0.29*pan);
        let side=if table && wide {0.43*aspect.min(2.35)}else{0.};
        let above=if self.drone.active {0.40}else if table && !wide {0.44}else{0.12};
        let anchor=p+V3::UP*0.82;
        let mut eye=anchor+V3::from_heading(angle,0.)*radius+V3::UP*(radius*0.28);
        let attitude=Quat::look((anchor-eye).unit(),V3::UP);
        let height_at_rider=(anchor-eye).length()*(0.5_f64*fov_y).tan();
        eye+=(attitude.right()*side-attitude.up()*above)*height_at_rider;
        let lift=(height(eye.x,eye.z)+0.92-eye.y).max(0.);
        // Re-aim if the camera rides over a bank.
        let forward=attitude.forward()*(eye-anchor).length()-V3::UP*lift;
        eye.y+=lift;
        Camera{eye,att:Quat::look(forward.unit(),V3::UP),fov_y,near:0.07}
    }
}
