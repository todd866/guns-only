//! Fixed-step snow contact. Geometry is rebuilt per camera, emission is not.
use super::*;
use guns_core::math::{G0,smoothstep};
use guns_render::Camera;

mod fall;
mod track;

struct Plume {
    origin:V3, velocity:V3, wind:V3, birth:u32, size:f64, opacity:f64, seed:f32,
}
struct Cut {
    p:V3, side:V3, width:f64, spacing:f64, strength:f32, starts:bool,
    bank:f32, transfer:f32,
}

impl Plume {
    // Wind-blown dust leaves a narrow sheet. Let it shear out behind the
    // tail before it catches the light. Solid ice is visible at release.
    fn expansion(&self,age:f64)->(f64,f64) {
        let dust=smoothstep(self.size,0.06,0.16);
        let open=smoothstep(age,0.,0.125);
        let growth=1.+age*2.35;
        (self.size*growth*(1.-dust*0.76*(1.-open)),
            self.opacity*(1.-dust*(0.88-0.74*open))*(1.-smoothstep(age,0.13,0.70)))
    }
}

impl Cut {
    fn pressure(&self,offset:f64)->f32 {
        self.strength*(1.+offset as f32*self.transfer)
    }

    fn section(&self,offset:f64)->[V3;2] {
        // Most displaced snow piles on the outside of a carve. The steel
        // stays inside the channel. Leave a full skid or a fall its width.
        let grip=1.-smoothstep(self.width,0.065,0.18);
        let spill=self.width*grip*f64::from(self.bank);
        let radius=self.width*(1.+grip*(0.14+0.35*offset*f64::from(self.transfer)));
        let centre=self.p+V3::UP*0.012+self.side*(offset*self.spacing+0.5*spill);
        [centre-self.side*radius,centre+self.side*radius]
    }
}
#[derive(Default)]
pub(super) struct Wake {
    pub glide:edge::Glide,
    clock:u32, seed:u32, last_mark:Option<V3>, mist:VecDeque<Plume>, cuts:VecDeque<Cut>,
}

// One response curve for edge chatter, the cut and airborne crystals.
pub(super) fn skid(r:&Rider)->f64 {smoothstep(r.skid,0.25,1.65)}

impl Wake {
    #[cfg(test)]
    pub(super) fn contact_sample(&self)->(bool,bool,bool) {
        (self.last_mark.is_some(),self.cuts.back().is_some_and(|q|q.starts),
            self.mist.back().is_some_and(|q|q.birth==self.clock))
    }

    pub fn clear(&mut self) {
        self.glide=Default::default();
        self.mist.clear();
        self.cuts.clear();
        self.last_mark=None;
    }

    pub fn advance(&mut self) {
        self.clock=self.clock.wrapping_add(1);
        while self.mist.front().is_some_and(|q|self.clock.wrapping_sub(q.birth)>=96) {
            self.mist.pop_front();
        }
    }

    fn random(&mut self)->f64 {
        self.seed=self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        f64::from(self.seed)/4294967296.
    }

    pub fn contact(&mut self,r:&Rider,lean:f64,depth:f64,impact:f64,storm:bool) {
        self.trace(r,lean,depth,impact,storm,false);
    }

    pub fn stop(&mut self,r:&Rider,depth:f64,storm:bool,load:f64) {
        self.glide.release();
        if r.speed()<0.10 || r.fallen {
            self.glide=Default::default();
            // Seal the final edge of the groove. Airborne ice keeps its own clock.
            self.last_mark=None;
            return
        }
        self.trace(r,-load.clamp(0.,1.),depth,0.,storm,true);
    }

    fn trace(&mut self,r:&Rider,lean:f64,depth:f64,impact:f64,storm:bool,stopping:bool) {
        if !r.grounded {self.last_mark=None;return}
        if r.fallen && !stopping && r.sport!=Sport::Wing {
            self.fall_contact(r,depth,impact,storm);
            return
        }
        let p=v3(r.x,r.y,r.z);
        let speed=r.speed();
        let pace=smoothstep(speed,1.5,17.);
        let brake=(-lean).max(0.);
        let pressure=edge::pressure(r);
        let roll=r.edge.clamp(-1.,1.);
        let sliding=skid(r);
        let slip=(brake+0.56*roll.abs().max(pressure.side.abs())).min(1.);
        let wide=r.sport==Sport::Board;
        let width=if wide {0.112}else{0.039};
        // Sample by distance travelled, independent of the edge switching
        // sides underneath the boot between two samples.
        let interval=if stopping {0.18*0.18}else{0.28*0.28};
        let mark=self.last_mark.is_none_or(|q|(p-q).length_sq()>interval);
        let load=pace*pressure.gain*(0.09+0.89*slip+depth*0.53+sliding*0.95);
        let emit=impact>0.04 || (self.clock.is_multiple_of(2) && load>0.035);
        if !mark && !emit {return}
        let s=surface(r.x,r.z,storm);
        let up=v3(-s.dx,1.,-s.dz).unit_or(V3::UP);
        let velocity=v3(r.vx,r.vy,r.vz);
        let heading=V3::from_heading(r.yaw,0.);
        // Use the same slope tangent as the contact solver. The blade runs
        // along nose, while the groove follows the actual path across it.
        let nose=v3(heading.x,s.dx*heading.x+s.dz*heading.z,heading.z).unit_or(heading);
        let right=up.cross(nose).unit_or(v3(1.,0.,0.));
        let side=if speed<0.5 {right}else{up.cross(velocity).unit_or(right)};
        let lateral=velocity.dot(right);
        let throw=sliding*(lateral/0.25).clamp(-1.,1.);
        // On a clean carve the snow is thrown opposite the reaction. The
        // moving base takes over as grip breaks, even with counter-steer.
        let force=(r.lateral_g/r.normal_g.max(0.18)).clamp(-1.,1.);
        let steer=roll+(force-roll)*smoothstep(r.lateral_g.abs(),0.,0.08);
        let bias=throw-steer*(1.-sliding)*smoothstep(speed,0.5,2.);
        let (shift,rail)=edge::cut(r,self.glide.offset(r),self.glide.load);
        let mut contact=p+right*shift;
        // Sample the same triangles as the visible steel, once per emitting tick.
        // The analytic slope can be several centimetres below a park lip.
        contact.y=hill::sheet(contact.x,contact.z);
        let stance=if wide {0.}else{athlete::ski_spacing(smoothstep(speed,1.5,25.),roll.abs())};
        let half=if stopping {
            // Project the entire rotating blade onto the normal to the path.
            let steel=if wide {&edge::BOARD[..]}else{&edge::SKI[..]};
            (steel[steel.len()-1].0-steel[0].0)*0.5
        }else if wide {0.74}else{0.83};
        if mark {
            if self.cuts.len()>=560 {self.cuts.pop_front();}
            let across=nose.dot(side).abs()*sliding;
            let aligned=1.-sliding*(1.-right.dot(side).abs());
            // Edge angle narrows the contact patch, never the full length
            // swept sideways by a skidding base.
            let width=width*rail*aligned*(1.+depth*0.65+slip*0.65)+across*half;
            let spacing=stance*aligned;
            // Spray leaves in the equipment frame. Store its projection onto
            // the path so the bank changes sides in reverse and vanishes
            // when a broadside skid pushes snow straight down the trail.
            let bank=(bias*right.dot(side)) as f32;
            // Share the load again when the edges release into a skid.
            let transfer=if wide {0.}else{bank*(0.48*pace*pressure.gain*(1.-sliding)) as f32};
            // Two ski grooves overlap in a broadside skid. Share the opacity
            // continuously so they do not print a double-dark band.
            let overlap=if wide {1.}else{0.54+0.46*smoothstep(spacing/width,0.,1.) as f32};
            let strength=overlap*(0.78*pressure.gain+0.22*load.min(1.)).min(1.) as f32;
            let starts=self.last_mark.is_none() || self.cuts.back().is_some_and(|q|q.side.dot(side)<0.);
            self.cuts.push_back(Cut{p:contact,side,width,spacing,strength,starts,bank,transfer});
            self.last_mark=Some(p);
        }
        if !emit {return}
        let along=if velocity.dot(nose)<0. {-1.}else{1.};
        let flow=v3(s.wind[0],s.wind[1],s.wind[2]);
        if stopping && brake>0. && lateral.abs()>0.25 {
            // Snow leaves the downhill face of the blade. The inside ski
            // cuts through snow already disturbed by the outside ski.
            let outward=right*lateral.signum();
            let lip=contact+outward*(stance+width*rail)+up*0.055;
            let force=brake*pressure.gain*smoothstep(lateral.abs(),0.25,10.);
            let energy=(force*(0.82+0.42*depth)).min(1.);
            if energy<0.012 {return}
            // Three puffs and six chips at full load. In 96 ticks this
            // fills at most 432 slots, even at a sustained high speed.
            let count=3+(6.*energy).round() as usize;
            for i in 0..count {
                // Stratify along the edge. Fan the tips apart, let the finer
                // snow drift and keep the brighter grains near the lip.
                let station=(i as f64+self.random())*2./count as f64-1.;
                let fine=i%3==1;
                let speed=energy.sqrt()*(0.65+0.55*self.random());
                let origin=lip+nose*(station*half);
                let along_edge=velocity.dot(nose)*0.37+2.8*station*speed;
                let kick=lateral.abs()*(0.22+0.49*self.random())+speed*1.8;
                let lift=if fine {2.2}else{1.2};
                let rise=speed*(lift+2.45*self.random());
                let velocity=nose*along_edge+outward*kick+up*rise;
                let wind=flow*if fine {0.60}else{0.11};
                let size=if fine {0.19+0.17*self.random()}else{0.013+0.032*self.random()};
                let opacity=if fine {0.31*energy}else{1.25*energy.sqrt()};
                let seed=(self.random()*512.) as f32;
                self.emit(Plume{origin,velocity,wind,birth:self.clock,size,opacity,seed});
            }
            return
        }
        // Last flat rocker station behind the rider, including switch.
        let tail=match (wide,along>0.) {
            (true,true)=> -edge::BOARD[3].0,(true,false)=>edge::BOARD[7].0,
            (false,true)=> -edge::SKI[2].0,(false,false)=>edge::SKI[6].0,
        };
        for sign in [-1.,1.] {
            let outside=(0.48+0.52*bias*sign).clamp(0.06,1.);
            let intensity=load*(outside+brake*0.36)+impact*1.8;
            if intensity<0.035 {continue}
            let count=1+(intensity*5.).min(7.) as usize;
            for i in 0..count {
                let fine=i%3==0;
                let spread=self.random();
                let kick=(0.48+self.random()*0.76)*(intensity+0.16).sqrt();
                // Release at the last flat part of the sidecut. The tip and
                // tail are turned up, so neither can throw a sheet of snow.
                let aft=tail*(0.73+0.42*self.random());
                let origin=contact+up*0.035+right*(sign*(stance+width*rail))-nose*(along*aft);
                let speed=velocity*(0.19+0.33*spread)+right*(sign*kick*(1.65+spread*3.25))
                    +up*(kick*(1.15+2.6*self.random()));
                let wind=flow*(0.08+0.44*self.random());
                let seed=(self.random()*512.) as f32;
                let size=if fine {0.19+0.23*spread}else{0.009+0.027*spread};
                let opacity=(if fine {0.33}else{1.18})*intensity.min(1.);
                self.emit(Plume{origin,velocity:speed,wind,birth:self.clock,size,opacity,seed});
            }
        }
    }

    fn emit(&mut self,plume:Plume) {
        if self.mist.len()>=448 {self.mist.pop_front();}
        self.mist.push_back(plume);
    }

    pub fn draw(&self,m:&mut Mesh,cam:&Camera,board:bool) {
        let right=cam.att.right();
        let up=cam.att.up();
        // Blend the cut into the snow before drawing suspended crystals.
        // Fade both ends per vertex so neighbouring segments share their join.
        let end=self.cuts.len();
        let strength=|i:usize| {
            let age=smoothstep((i+560-end) as f64,0.,54.);
            let toe=if self.last_mark.is_none() {1.}else{0.24+0.76*smoothstep((end-1-i) as f64,0.,1.8)};
            (age*toe) as f32
        };
        for (i,(a,b)) in self.cuts.iter().zip(self.cuts.iter().skip(1)).enumerate() {
            if b.starts || (a.p-cam.eye).length_sq()>22500. {continue}
            // Include both ends even when a fast turn crosses the pane.
            let extent=1.9*a.width.max(b.width)+a.spacing.max(b.spacing)+0.05;
            if !m.in_view((a.p+b.p)*0.5,extent+0.5*(b.p-a.p).length()) {continue}
            let offsets:&[f64]=if board {&[0.]}else{&[-1.,1.]};
            for &offset in offsets {
                let fade=[strength(i)*a.pressure(offset),strength(i+1)*b.pressure(offset)];
                m.furrow(a.section(offset),b.section(offset),fade,[a.bank,b.bank]);
            }
        }
        for q in &self.mist {
            let age=self.clock.wrapping_sub(q.birth) as f64*DT;
            // Loose crystals pick up the crosswind gradually after release.
            let p=q.origin+q.velocity*age+(q.wind-V3::UP*(G0*0.5))*(age*age);
            let d=(p-cam.eye).length_sq();
            if !(0.55..14400.).contains(&d) {continue}
            let (radius,alpha)=q.expansion(age);
            if alpha<=0. || !m.in_view(p,radius*1.4) {continue}
            let opacity=alpha*smoothstep(d,0.55,3.);
            m.spray(p,right*radius,up*(radius*0.85),q.seed,opacity as f32);
        }
    }
}

// Wrap in world space. Turning or moving through the flakes creates
// parallax, including when facing back up the hill or riding a lift.
pub(super) fn flurries(m:&mut Mesh,cam:&Camera,time:f64) {
    let forward=cam.att.forward();
    let right=cam.att.right();
    let up=cam.att.up();
    let wrap=|x:f64|(x+15.).rem_euclid(30.)-15.;
    for i in 1..2200 {
        let seed=i as f64;
        let weight=(seed*0.754877666).fract();
        let gust=0.8+0.35*weight;
        let delta=v3(wrap(seed*18.425+time*4.*gust-cam.eye.x),
            wrap(seed*21.368-time*(1.1+1.7*weight)-cam.eye.y),
            wrap(seed*11.131-time*2.5*gust-cam.eye.z));
        let radius=delta.length_sq();
        let ahead=forward.dot(delta);
        if ahead<0.6 || ahead*ahead<radius*0.29 || radius>225. {continue}
        let alpha=smoothstep(radius,0.36,3.)*(1.-smoothstep(radius,110.,225.));
        let w=0.012+weight*0.024;
        m.spray(cam.eye+delta,right*w,(up*1.55-right*0.76)*w,i as f32,(alpha*0.87) as f32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn travel(edge:f64,lean:f64,depth:f64)->Wake {
        let mut w=Wake::default();
        let mut r=Rider::new(Sport::Board,-205.,0.,1590.);
        r.vz=18.;
        r.vy= -6.;
        r.edge=edge;
        for _ in 0..240 {
            r.z+=r.vz*DT;
            r.y=height(r.x,r.z);
            w.advance();
            w.contact(&r,lean,depth,0.,false);
        }
        w
    }

    #[test]
    fn dust_opens_behind_the_flat_tail_in_either_direction() {
        for sport in [Sport::Ski,Sport::Board] {
            for sign in [-1.,1.] {
                let mut w=Wake::default();
                let mut r=Rider::new(sport,-205.,height(-205.,1590.),1590.);
                let s=surface(r.x,r.z,false);
                let travel=v3(0.,s.dz,1.).unit()*sign;
                r.vz=sign*20.;
                r.vy=r.vz*s.dz;
                r.edge=0.87;r.lateral_g=0.8;
                w.contact(&r,0.,0.12,0.,false);
                let cut=w.cuts.back().unwrap();
                assert_eq!(cut.p.y,hill::sheet(cut.p.x,cut.p.z));
                let tail=if sport==Sport::Board {0.44..=0.46}else{0.56..=0.62};
                for q in &w.mist {
                    let back=(cut.p-q.origin).dot(travel);
                    assert!(back>=tail.start()*0.72 && back<=tail.end()*1.16);
                }
                let dust=w.mist.iter().find(|q|q.size>0.16).unwrap();
                let chip=w.mist.iter().find(|q|q.size<0.06).unwrap();
                let (rad,start)=dust.expansion(0.);
                let (open,strong)=dust.expansion(0.14);
                assert!(open>4.*rad && strong>5.*start);
                assert_eq!(chip.expansion(0.),(chip.size,chip.opacity));
                assert_eq!(dust.expansion(0.75).1,0.);
            }
        }
    }

    #[test]
    fn two_approaches_release_the_edges_until_each_rider_lands() {
        use crate::land::Plain;
        // Match the three turns and short brake check in the gamepad journey.
        // A worklet sample mixes both seats, so also watch each base here.
        for storm in [false,true] {
            let mut park=Resort::new(&Plain,3);
            park.storm=storm;
            park.seats[1].gear=0;
            for seat in &mut park.seats {seat.ready();seat.begin();}
            let mut launch=[None,None];
            let mut returned=[None,None];
            let mut cut=[0;2];
            for tick in 0..2040 {
                let turn=match tick {788..863|1013..1095=>1.,863..1013=> -1.,_=>0.};
                let brake=if (1098..1123).contains(&tick) {-1.}else{0.};
                for seat in &mut park.seats {
                    seat.read(DeviceInput{device:Device::Pad as u32,left:[turn,brake],..Default::default()});
                }
                park.tick(2);
                for (i,seat) in park.seats.iter().enumerate() {
                    let wake=&seat.wake;
                    if !seat.rider.grounded {
                        if launch[i].is_none() {
                            launch[i]=Some(tick);
                            cut[i]=wake.cuts.len();
                        }
                        if returned[i].is_none() {
                            assert_eq!(wake.cuts.len(),cut[i]);
                            assert!(wake.last_mark.is_none());
                        }
                    }else if launch[i].is_some() && returned[i].is_none() {
                        assert!(wake.cuts.back().unwrap().starts);
                        returned[i]=Some(tick);
                    }
                }
                if [552,965,1110].contains(&tick) {
                    let mut h=guns_audio::Heard::default();
                    park.sound(2,&mut h);
                    println!("park pair storm {storm} tick {tick} base {:.3}/{:.3} skid {:.3}/{:.3} powder {:.3}",
                        h.snow_board,h.snow_skis,h.board_skid,h.ski_skid,h.snow_powder);
                    assert!(h.snow_board>0. && h.snow_skis>0.);
                }
                if returned.iter().all(Option::is_some) {break}
            }
            println!("park pair storm {storm} launch {launch:?} landing {returned:?}");
            for i in 0..2 {
                assert!(cut[i]>40 && returned[i].unwrap()>launch[i].unwrap()+50);
            }
        }
    }

    #[test]
    fn turning_the_camera_and_waiting_do_not_move_a_settled_track() {
        let mut w=travel(0.8,0.,0.12);
        let p=w.cuts.back().unwrap().p;
        let rest=Rider::new(Sport::Board,p.x,p.y,p.z);
        let draw=|w:&Wake,yaw:f64| {
            let cam=Camera{eye:p+V3::UP*2.,att:guns_core::Quat::from_heading_pitch_bank(yaw,-0.4,0.),fov_y:1.,near:0.04};
            let mut m=Mesh::default();
            w.draw(&mut m,&cam,true);
            m.streams()[1].to_vec()
        };
        let settle=|w:&mut Wake|for _ in 0..120 {
            w.advance();
            w.stop(&rest,0.1,false,1.);
        };
        settle(&mut w);
        let settled=draw(&w,0.);
        assert!(!settled.is_empty() && w.mist.is_empty());
        assert!(settled.iter().all(|v|v[2][1]==1.));
        settle(&mut w);
        assert_eq!(settled,draw(&w,1.7));
    }

    #[test]
    fn spray_switches_sides_and_braking_opens_both_edges() {
        let left=travel(-0.85,0.,0.12);
        let right=travel(0.85,0.,0.12);
        let brake=travel(0.,-1.,0.12);
        // Compare mean lateral speeds. A brake plume has many more
        // crystals than a carve and splits its momentum across both sides.
        let amount=|w:&Wake|w.mist.iter().map(|p|p.opacity).sum::<f64>();
        let bias=|w:&Wake|w.mist.iter().map(|p|p.velocity.x*p.opacity).sum::<f64>()/amount(w);
        assert!(bias(&left)>2. && bias(&right)< -2.);
        assert!(bias(&brake).abs()<bias(&left)*0.3);
        let packed=travel(0.,0.,0.05);
        let powder=travel(0.,0.,0.86);
        assert!(amount(&brake)>amount(&packed)*2.);
        assert!(amount(&powder)>amount(&packed)*2.);
        assert!(powder.cuts[0].width>packed.cuts[0].width);
    }

    #[test]
    fn a_loaded_edge_prints_a_deeper_cut_and_throws_more_snow() {
        for sport in [Sport::Ski,Sport::Board] {
            let sample=|roll,normal,lateral| {
                let mut r=Rider::new(sport,-205.,height(-205.,1590.),1590.);
                r.vz=18.;
                r.vy=surface(r.x,r.z,false).dz*r.vz;
                r.edge=roll;
                r.normal_g=normal;
                r.lateral_g=lateral;
                let mut w=Wake::default();
                w.contact(&r,0.,0.18,0.,false);
                let cut=w.cuts.pop_front().unwrap();
                let ejected=w.mist.iter().map(|q|q.opacity).sum::<f64>();
                (cut,ejected)
            };
            let (flat,_)=sample(0.,1.,0.);
            let (crest,light)=sample(0.75,0.18,0.06);
            let (trough,heavy)=sample(0.75,1.6,0.85);
            let (opposite,_)=sample(-0.75,1.6,-0.85);
            let (counter,_)=sample(0.75,1.,-0.2);
            assert!(counter.bank>0.);
            assert!(heavy>light && trough.strength>crest.strength);
            assert!(trough.width<flat.width && trough.bank<0.);
            let [l,r]=trough.section(0.);
            let steel=trough.p+V3::UP*0.012;
            assert!((l-steel).dot(trough.side)<0. && (r-steel).dot(trough.side)>0.);
            assert!((l-steel).length()>(r-steel).length());
            let shifted=(trough.p-flat.p).dot(flat.side);
            assert!(shifted.abs()>0.001);
            assert!((shifted+(opposite.p-flat.p).dot(flat.side)).abs()<1e-6);
            if sport==Sport::Ski {
                assert!(trough.pressure(-1.)>trough.pressure(1.));
                assert!(trough.transfer.abs()>crest.transfer.abs());
            }
        }
    }

    #[test]
    fn a_sliding_edge_sweeps_the_snow_even_against_the_steering() {
        use guns_core::math::PI;
        for sport in [Sport::Ski,Sport::Board] {
            let slide=|yaw:f64,edge:f64,skid:f64| {
                let mut w=Wake::default();
                let mut r=Rider::new(sport,-205.,height(-205.,1590.),1590.);
                r.yaw=yaw;
                r.edge=edge;
                r.skid=skid;
                r.vz=18.;
                r.vy=surface(r.x,r.z,false).dz*r.vz;
                for _ in 0..120 {
                    w.advance();
                    w.contact(&r,0.,0.1,0.,false);
                }
                assert!(w.mist.len()<=448);
                w
            };
            let forward=slide(0.,0.7,0.);
            let left=slide(0.5,-0.7,7.);
            let right=slide(-0.5,0.7,7.);
            let sideways=slide(PI*0.5,0.,18.);
            let backward=slide(PI,0.7,0.);
            let bias=|w:&Wake|w.mist.iter().map(|q|q.velocity.x*q.opacity).sum::<f64>()
                /w.mist.iter().map(|q|q.opacity).sum::<f64>();
            assert!(bias(&right)>1. && bias(&left)< -1.);
            assert!(bias(&forward)< -1. && bias(&backward)>1.);
            assert!(forward.cuts[0].bank< -0.6 && backward.cuts[0].bank>0.6);
            assert!(left.cuts[0].bank< -0.7 && right.cuts[0].bank>0.7);
            assert!(sideways.cuts[0].bank.abs()<0.1 && sideways.cuts[0].transfer==0.);
            assert!(left.cuts[0].width>forward.cuts[0].width+0.25);
            assert!(sideways.cuts[0].width>0.68);
            if sport==Sport::Ski {
                assert!(sideways.cuts[0].spacing<0.025 && sideways.cuts[0].strength<0.6);
            }
        }
    }

    #[test]
    fn stopping_sweeps_the_full_edge_then_seals_the_cut() {
        for sport in [Sport::Ski,Sport::Board] {
            for sign in [-1.,1.] {
                let mut r=Rider::new(sport,-205.,0.,2150.);
                let mut wake=Wake::default();
                r.vz=14.;
                for i in 0..120 {
                    r.z+=r.vz*DT;
                    let s=surface(r.x,r.z,false);
                    r.y=s.height;
                    r.vy=s.dz*r.vz;
                    let t=f64::from(i)/119.;
                    r.yaw=sign*t*guns_core::math::FRAC_PI_2;
                    r.skid=t*r.speed();
                    r.edge=sign*t;
                    wake.advance();
                    wake.stop(&r,0.14,false,t);
                }
                let first=&wake.cuts[0];
                let last=wake.cuts.back().unwrap();
                assert!(wake.cuts.len()>48 && first.width<0.15 && last.width>0.77);
                assert!(last.spacing<0.02 && last.bank.abs()<0.05);
                assert!(wake.cuts.iter().skip(1).all(|c|!c.starts));
                assert!(wake.cuts.iter().any(|c|c.bank*(sign as f32)< -0.45));
                let count=wake.cuts.len();
                assert!(!wake.mist.is_empty());
                r.vz=0.;r.vy=0.;
                for _ in 0..96 {
                    wake.advance();
                    wake.stop(&r,0.14,false,1.);
                }
                assert!(wake.last_mark.is_none() && wake.mist.is_empty());
                assert_eq!(count,wake.cuts.len());
            }
        }
    }

    #[test]
    fn a_hard_stop_sends_chips_and_powder_from_tail_to_tip_down_the_slope() {
        for sport in [Sport::Ski,Sport::Board] {
            for sign in [-1.,1.] {
                let mut r=Rider::new(sport,-205.,height(-205.,2150.),2150.);
                r.yaw=sign*0.96;r.edge=sign*0.82;
                r.skid=12.;r.normal_g=1.2;r.lateral_g=sign;
                let s=surface(r.x,r.z,true);
                r.vz=15.;r.vy=r.vz*s.dz;
                let up=v3(-s.dx,1.,-s.dz).unit();
                let heading=V3::from_heading(r.yaw,0.);
                let nose=v3(heading.x,s.dx*heading.x+s.dz*heading.z,heading.z).unit();
                let downhill=up.cross(nose)* -sign;
                let foot=v3(r.x,r.y,r.z);
                let fan=|load| {
                    let mut wake=Wake::default();
                    for _ in 0..175 {wake.advance();wake.stop(&r,0.42,true,load);}
                    wake
                };
                let w=fan(1.);
                let light=fan(0.18);
                assert!(w.mist.len()>light.mist.len() && w.mist.len()<=448);
                assert!(w.mist.iter().all(|q|q.velocity.dot(downhill)>0. && q.velocity.dot(up)>0.));
                for side in [-1.,1.] {
                    assert!(w.mist.iter().any(|q|(q.origin-foot).dot(nose)*side>0.68));
                }
                assert!(w.mist.iter().any(|q|q.size<0.05 && q.opacity>1.));
                assert!(w.mist.iter().any(|q|q.size>0.18 && q.wind.x>2.));
            }
        }
    }

    #[test]
    fn stance_narrows_at_speed_and_the_outside_ski_bites() {
        let cut=|sport,speed,edge| {
            let mut w=Wake::default();
            let mut r=Rider::new(sport,-205.,0.,1590.);
            r.vz=speed;
            r.edge=edge;
            w.contact(&r,0.,0.05,0.,false);
            w.cuts.pop_front().unwrap()
        };
        let flat=cut(Sport::Ski,26.,0.);
        let left=cut(Sport::Ski,26.,-0.9);
        let right=cut(Sport::Ski,26.,0.9);
        assert!(flat.spacing<cut(Sport::Ski,3.,0.).spacing && left.spacing>flat.spacing);
        assert_eq!(left.spacing,right.spacing);
        assert!(left.pressure(1.)>2.*left.pressure(-1.));
        assert_eq!(left.pressure(1.),right.pressure(-1.));
        assert_eq!(flat.pressure(1.),flat.pressure(-1.));
        let board=cut(Sport::Board,26.,0.9);
        assert!(board.bank< -0.8 && board.transfer==0. && board.spacing==0.);
    }

    #[test]
    fn reversing_does_not_cross_the_track_vertices() {
        let mut w=Wake::default();
        let mut r=Rider::new(Sport::Ski,-205.,0.,1590.);
        for speed in [6.,6.,-6.,-6.] {
            r.z+=speed*0.1;
            r.y=height(r.x,r.z);
            r.vz=speed;
            w.advance();
            w.contact(&r,0.,0.,0.,false);
        }
        assert_eq!(w.cuts.len(),4);
        assert!(!w.cuts[1].starts && w.cuts[2].starts && !w.cuts[3].starts);
    }

    #[test]
    fn hop_breaks_the_cut_and_powder_settles_after_touchdown() {
        let mut w=travel(0.65,0.,0.6);
        let p=w.cuts.back().unwrap().p;
        let mut r=Rider::new(Sport::Ski,p.x,p.y,p.z);
        r.grounded=false;
        let airborne=w.mist.len();
        for _ in 0..12 {
            w.advance();
            w.contact(&r,0.,0.6,0.,false);
        }
        assert!(!w.mist.is_empty() && w.mist.len()<=airborne);
        r.grounded=true;
        r.z+=0.2;
        let before=w.mist.len();
        w.contact(&r,0.,0.6,0.7,false);
        assert!(w.cuts.back().unwrap().starts);
        assert!(w.mist.len()>before);
        for _ in 0..100 {
            w.advance();
            w.contact(&r,0.,0.6,0.,false);
        }
        assert!(w.mist.is_empty());
        assert!(!w.cuts.is_empty());
        w.clear();
        assert!(w.cuts.is_empty());
    }
}
