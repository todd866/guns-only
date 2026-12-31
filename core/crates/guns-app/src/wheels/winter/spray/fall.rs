//! Low snow kicked up by a fall. The strip follows the slide direction
//! even while the attached skis are still turning over on the surface.
use super::*;

struct Fan {
    up:V3, travel:V3, across:V3, flow:V3, lateral:f64,
}

impl Fan {
    fn new(r:&Rider,storm:bool)->Self {
        let s=surface(r.x,r.z,storm);
        let up=v3(-s.dx,1.,-s.dz).unit_or(V3::UP);
        let velocity=v3(r.vx,r.vy,r.vz);
        let heading=V3::from_heading(r.yaw,0.);
        let nose=v3(heading.x,s.dx*heading.x+s.dz*heading.z,heading.z).unit_or(heading);
        let right=up.cross(nose).unit_or(v3(1.,0.,0.));
        let tangent=velocity.reject(up);
        let travel=if tangent.length_sq()>0.04 {tangent.unit_or(nose)}else{nose};
        let across=up.cross(travel).unit_or(right);
        Self{up,travel,across,lateral:velocity.dot(right),flow:v3(s.wind[0],s.wind[1],s.wind[2])}
    }
}

impl Wake {
    pub fn slide(&mut self,r:&Rider,depth:f64,storm:bool,elapsed:u32,side:f64) {
        if !r.grounded || !r.fallen || r.sport==Sport::Wing || elapsed==0 || elapsed>144 {
            self.last_mark=None;
            return
        }
        let speed=r.speed();
        let t=f64::from(elapsed);
        let rise=((t-62.)/82.).clamp(0.,1.);
        // Hip lifts first, bracing glove pushes off next, dragging gear clears last.
        let hip_w=1.-smoothstep(rise,0.08,0.52);
        let glove_w=1.-smoothstep(rise,0.22,0.68);
        let gear_w=1.-smoothstep(rise,0.40,0.92);
        let weight=0.45*hip_w+0.25*glove_w+0.30*gear_w;
        if speed<0.15 || weight<0.02 {
            self.last_mark=None;
            return
        }
        let depth=depth.clamp(0.,1.);
        let p=v3(r.x,r.y,r.z);
        let Fan{up,travel,across,flow,..}=Fan::new(r,storm);
        let dir=if side<0. {-1.}else{1.};
        let out=across*dir;
        let wide=r.sport==Sport::Board;
        let pace=smoothstep(speed,0.35,16.);
        let hit=1.-smoothstep(t,1.,18.);
        let storm_boost=if storm {0.16}else{0.};
        let energy=(weight*pace*(0.58+0.34*depth+0.32*hit+storm_boost)).min(1.);
        let mark=self.last_mark.is_none_or(|q|(p-q).length_sq()>0.18*0.18);
        if mark {
            if self.cuts.len()>=560 {self.cuts.pop_front();}
            let gap=self.last_mark.is_none_or(|q|(p-q).length_sq()>4.);
            let starts=gap || self.cuts.back().is_some_and(|q|q.side.dot(across)<0. || q.spacing>0.05);
            let width=(if wide {0.18}else{0.14}+(0.34+0.14*depth+0.10*hit)*(0.35*gear_w+0.65*hip_w))
                *(0.65+0.35*pace);
            let overlap=if wide {1.}else{0.54};
            let strength=overlap*(weight*(0.38+0.48*pace+0.16*depth+0.20*hit)).clamp(0.,0.95) as f32;
            let bank=(dir*(0.55+0.35*hip_w)*weight) as f32;
            let mut scuff=p+out*(0.14*hip_w);
            scuff.y=hill::sheet(scuff.x,scuff.z);
            self.cuts.push_back(Cut{p:scuff,side:across,width,spacing:0.,strength,starts,bank,transfer:0.});
            self.last_mark=Some(p);
        }
        if energy<0.025 || (!self.clock.is_multiple_of(2) && elapsed>4) {return}
        let count=1+(energy*(3.5+2.*hit)).round() as usize;
        let w_hip=0.42*hip_w;
        let w_glove=0.23*glove_w*smoothstep(t,14.,43.);
        let w_total=(w_hip+w_glove+0.35*gear_w).max(1e-6);
        for i in 0..count {
            let fine=i%3==1;
            let spread=self.random();
            let jitter=self.random();
            let pick=((i as f64+self.random())/count as f64)*w_total;
            let (origin,along_frac,out_mul,lift_mul)=if pick<w_hip {
                // Hip and thigh plowing low on the fall side.
                let o=p+out*(0.22+0.16*jitter)+travel*(-0.12+0.24*spread)+up*0.06;
                (o,0.24+0.16*spread,1.12,0.95)
            }else if pick<w_hip+w_glove {
                // Bracing glove skimming forward and outward on the fall side.
                let o=p+out*(0.83+0.15*jitter)+travel*(-0.035+0.18*spread)+up*0.05;
                (o,0.34+0.16*spread,1.00,0.82)
            }else{
                // Dragging skis or snowboard sweeping snow across the wake.
                let aft=if wide {0.08+0.44*spread}else{0.12+0.54*spread};
                let lat=if wide {-0.18+0.50*jitter}else{-0.26+0.62*jitter};
                let o=p+out*lat-travel*aft+up*0.045;
                (o,0.18+0.16*spread,0.88,1.05)
            };
            let kick=energy.sqrt()*(0.65+0.55*spread);
            let v_along=speed*along_frac;
            let v_out=(speed*(0.10+0.12*spread)+kick*(1.35+1.35*jitter+0.65*hit))*out_mul;
            let v_up=(if fine {0.36+0.54*self.random()}else{0.68+0.88*self.random()})
                *(0.45+0.55*energy.sqrt()+0.22*hit)*lift_mul;
            let pv=travel*v_along+out*v_out+up*v_up;
            let wind=flow*if fine {if storm {0.72}else{0.58}}else{0.12};
            let size=if fine {
                (0.085+0.065*spread)*(0.85+0.25*depth+if storm {0.12}else{0.})
            }else{0.011+0.018*spread};
            let opacity=if fine {
                (0.16+0.10*depth+if storm {0.04}else{0.})*energy
            }else{(0.95+0.25*(1.-depth))*energy.sqrt()};
            let seed=(self.random()*512.) as f32;
            self.emit(Plume{origin,velocity:pv,wind,birth:self.clock,size,opacity,seed});
        }
    }

    pub(super) fn fall_contact(&mut self,r:&Rider,depth:f64,impact:f64,storm:bool) {
        if impact<=0.04 {
            self.last_mark=None;
            return
        }
        let depth=depth.clamp(0.,1.);
        let hit=impact.clamp(0.,1.);
        let p=v3(r.x,r.y,r.z);
        let speed=r.speed();
        let Fan{up,travel,across,flow,lateral}=Fan::new(r,storm);
        let bias=if lateral.abs()>0.25 {lateral.signum()}else if r.edge.abs()>0.05 {r.edge.signum()}else{0.};
        let wide=r.sport==Sport::Board;
        if speed>=0.15 {
            if self.cuts.len()>=560 {self.cuts.pop_front();}
            let width=(if wide {0.48}else{0.44})+0.12*depth;
            let overlap=if wide {1.}else{0.54};
            let strength=overlap*(0.45+0.40*hit).min(0.90) as f32;
            let mut scuff=p;
            scuff.y=hill::sheet(scuff.x,scuff.z);
            self.cuts.push_back(Cut{p:scuff,side:across,width,spacing:0.,strength,starts:true,
                bank:(bias*0.45) as f32,transfer:0.});
            self.last_mark=Some(p);
        }else{
            self.last_mark=None;
        }
        let count=4+(4.*hit).round() as usize;
        for i in 0..count {
            let fine=i%3==1;
            let spread=self.random();
            let jitter=self.random();
            let s_dir=if bias!=0. {if i%3!=2 {bias}else{-bias}}else if i%2==0 {1.}else{-1.};
            let out=across*s_dir;
            let origin=p+out*(0.28+0.22*spread)+travel*(-0.28+0.62*jitter)+up*0.06;
            let v_along=speed*(0.18+0.20*spread);
            let v_out=1.5+(1.9+1.3*jitter)*hit.sqrt()+speed*0.10;
            let v_up=(if fine {0.40+0.52*self.random()}else{0.72+0.92*self.random()})
                *(0.55+0.45*hit.sqrt());
            let pv=travel*v_along+out*v_out+up*v_up;
            let wind=flow*if fine {if storm {0.72}else{0.58}}else{0.12};
            let size=if fine {
                (0.085+0.065*spread)*(0.85+0.25*depth+if storm {0.12}else{0.})
            }else{0.012+0.020*spread};
            let opacity=if fine {
                (0.16+0.09*depth+if storm {0.04}else{0.})*hit
            }else{(0.95+0.25*(1.-depth))*hit.sqrt()};
            let seed=(self.random()*512.) as f32;
            self.emit(Plume{origin,velocity:pv,wind,birth:self.clock,size,opacity,seed});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fall_slide_fans_low_and_outward_from_hip_glove_and_gear() {
        for sport in [Sport::Ski,Sport::Board] {
            for side in [-1.,1.] {
                let mut r=Rider::new(sport,-205.,height(-205.,1720.),1720.);
                let s=surface(r.x,r.z,false);
                r.fallen=true;
                r.vz=15.;
                r.vy=r.vz*s.dz;
                let p=v3(r.x,r.y,r.z);
                let up=v3(-s.dx,1.,-s.dz).unit();
                let travel=v3(r.vx,r.vy,r.vz).reject(up).unit();
                let across=up.cross(travel).unit();
                let out=across*side;
                // Fixed-position sample verifies emitter footprint and ballistic arc height.
                let mut fixed=Wake::default();
                for elapsed in 1..=54 {
                    fixed.advance();
                    fixed.slide(&r,0.15,false,elapsed,side);
                }
                assert!(!fixed.mist.is_empty() && fixed.mist.len()<=448);
                assert!(fixed.mist.iter().all(|q|q.velocity.dot(out)>0.5));
                assert!(fixed.mist.iter().all(|q|{
                    let v_up=q.velocity.dot(up);
                    let peak=(q.origin-p).dot(up)+v_up*v_up/(2.*G0*up.y);
                    v_up>0. && v_up<2.2 && peak<0.35
                }));
                assert!(fixed.mist.iter().filter(|q|q.size>0.05)
                    .all(|q|q.velocity.dot(up)<1.3 && q.size<0.20 && q.opacity<0.36));
                assert!(fixed.mist.iter().any(|q|q.size<0.035 && q.opacity>0.65));
                assert!(fixed.mist.iter().any(|q|q.size>0.07 && q.opacity<0.35));
                // Hip, bracing glove and trailing equipment all contribute to the fan.
                assert!(fixed.mist.iter().any(|q|(q.origin-p).dot(travel).abs()<0.15
                    && (q.origin-p).dot(out)>0.20 && (q.origin-p).dot(out)<0.40));
                assert!(fixed.mist.iter().any(|q|(q.origin-p).dot(travel).abs()<0.16 && (q.origin-p).dot(out)>0.82));
                assert!(fixed.mist.iter().any(|q|(q.origin-p).dot(travel)< -0.10));
                let mean_across=fixed.mist.iter().map(|q|q.velocity.dot(across)).sum::<f64>()
                    /fixed.mist.len() as f64;
                assert!(mean_across*side>2.0);
                // Moving slide builds a continuous wide scuff with the snow ridge on the fall side.
                let mut moving=Wake::default();
                for elapsed in 1..=60 {
                    r.z+=r.vz*DT;
                    let s=surface(r.x,r.z,false);
                    r.y=s.height;
                    r.vy=r.vz*s.dz;
                    moving.advance();
                    moving.slide(&r,0.15,false,elapsed,side);
                }
                assert!(moving.cuts.len()>20 && moving.cuts[0].starts);
                assert!(moving.cuts.iter().skip(1).all(|c|!c.starts));
                assert!(moving.cuts.iter().all(|c|c.width>0.40 && c.spacing==0.
                    && c.strength>0.30 && c.bank*(side as f32)>0.30));
            }
        }
    }

    #[test]
    fn fall_slide_decays_with_weight_and_respects_hit_speed_and_storm() {
        let sample=|range:std::ops::RangeInclusive<u32>,speed:f64,depth:f64,storm:bool| {
            let mut r=Rider::new(Sport::Ski,-205.,height(-205.,1720.),1720.);
            r.fallen=true;
            r.vz=speed;
            let mut w=Wake::default();
            for elapsed in range {
                r.z+=r.vz*DT;
                let s=surface(r.x,r.z,storm);
                r.y=s.height;
                r.vy=r.vz*s.dz;
                w.advance();
                w.slide(&r,depth,storm,elapsed,1.);
            }
            w
        };
        let amount=|w:&Wake|w.mist.iter().map(|q|q.opacity).sum::<f64>();
        let early=sample(1..=24,15.,0.15,false);
        let mid=sample(36..=60,15.,0.15,false);
        let late=sample(96..=120,15.,0.15,false);
        let end=sample(138..=144,15.,0.15,false);
        assert!(amount(&early)>amount(&mid) && amount(&mid)>amount(&late));
        assert!(end.mist.is_empty() && end.cuts.is_empty() && end.last_mark.is_none());
        // Once hip and glove lift off, only dragging gear emits behind the rider.
        let mut r=Rider::new(Sport::Board,-205.,height(-205.,1720.),1720.);
        let s=surface(r.x,r.z,false);
        r.fallen=true;r.vz=15.;r.vy=r.vz*s.dz;
        let p=v3(r.x,r.y,r.z);
        let up=v3(-s.dx,1.,-s.dz).unit();
        let travel=v3(r.vx,r.vy,r.vz).reject(up).unit();
        let mut tail=Wake::default();
        for elapsed in 120..=135 {
            tail.advance();
            tail.slide(&r,0.15,false,elapsed,1.);
        }
        assert!(!tail.mist.is_empty());
        assert!(tail.mist.iter().all(|q|(q.origin-p).dot(travel)<0.));
        // Continuous 144-tick slide narrows and fades its scuff, then seals cleanly.
        let full=sample(1..=144,15.,0.15,false);
        let first=&full.cuts[0];
        let last=full.cuts.back().unwrap();
        assert!(first.width>last.width && first.strength>last.strength && full.last_mark.is_none());
        // Velocity, powder depth and storm wind scale the fan.
        let fast=sample(1..=48,15.,0.05,false);
        let slow=sample(1..=48,4.,0.05,false);
        let storm=sample(1..=48,15.,0.65,true);
        assert!(amount(&fast)>amount(&slow)*3.);
        assert!(amount(&storm)>amount(&fast));
        assert!(storm.mist.iter().any(|q|q.size>0.07 && q.wind.x>2.2));
        assert!(fast.mist.iter().filter(|q|q.size>0.07).all(|q|q.wind.x<1.0));
        // Ring buffers stay bounded and deterministic under heavy repeated emission.
        let run=|| {
            let mut w=Wake::default();
            let mut r=Rider::new(Sport::Ski,-205.,height(-205.,1620.),1620.);
            r.fallen=true;r.vz=18.;
            for i in 0..300 {
                r.z+=r.vz*DT;
                let s=surface(r.x,r.z,true);
                r.y=s.height;r.vy=r.vz*s.dz;
                w.advance();
                w.slide(&r,0.85,true,(i%60)+1,-1.);
                assert!(w.mist.len()<=448 && w.cuts.len()<=560);
            }
            w
        };
        let (a,b)=(run(),run());
        assert_eq!((a.mist.len(),a.cuts.len()),(b.mist.len(),b.cuts.len()));
        assert_eq!(a.mist.front().unwrap().origin,b.mist.front().unwrap().origin);
        assert_eq!(a.mist.back().unwrap().velocity,b.mist.back().unwrap().velocity);
    }

    #[test]
    fn fall_contact_reduces_occlusion_and_leaves_normal_and_wing_unchanged() {
        for sport in [Sport::Ski,Sport::Board] {
            let hit=|fallen| {
                let mut r=Rider::new(sport,-205.,height(-205.,1720.),1720.);
                let s=surface(r.x,r.z,false);
                r.vz=15.;r.vy=r.vz*s.dz;r.fallen=fallen;
                let mut w=Wake::default();
                w.contact(&r,0.,0.15,0.8,false);
                (w,v3(-s.dx,1.,-s.dz).unit())
            };
            let (up_w,up)=hit(false);
            let (fall_w,_)=hit(true);
            let max_v_up=|w:&Wake|w.mist.iter().map(|q|q.velocity.dot(up)).fold(0_f64,f64::max);
            let max_size=|w:&Wake|w.mist.iter().map(|q|q.size).fold(0_f64,f64::max);
            assert!(!fall_w.mist.is_empty() && fall_w.mist.len()<up_w.mist.len());
            assert!(max_v_up(&fall_w)<2.0 && max_v_up(&fall_w)<max_v_up(&up_w)*0.5);
            assert!(max_size(&fall_w)<0.20 && max_size(&fall_w)<max_size(&up_w));
            assert!(fall_w.cuts.len()==1 && fall_w.cuts[0].starts
                && fall_w.cuts[0].width>0.40 && fall_w.cuts[0].spacing==0.);
        }
        let mut wing=Rider::new(Sport::Wing,-205.,height(-205.,1720.),1720.);
        let s=surface(wing.x,wing.z,false);
        wing.vz=15.;wing.vy=wing.vz*s.dz;wing.fallen=true;
        let mut wc=Wake::default();
        wc.contact(&wing,0.,0.15,0.8,false);
        assert!(wc.mist.len()>8 && wc.cuts[0].width<0.20);
        let mut ws=Wake::default();
        ws.slide(&wing,0.15,false,10,1.);
        assert!(ws.mist.is_empty() && ws.cuts.is_empty() && ws.last_mark.is_none());
    }

    #[test]
    fn fall_slide_leaves_no_phantom_trails() {
        let mut r=Rider::new(Sport::Ski,-205.,height(-205.,1720.),1720.);
        let mut w=Wake::default();
        // Stationary, airborne, upright and out-of-range calls emit nothing and leave no open mark.
        r.fallen=true;
        w.slide(&r,0.2,false,5,1.);
        assert!(w.cuts.is_empty() && w.mist.is_empty() && w.last_mark.is_none());
        r.vz=15.;r.grounded=false;
        w.slide(&r,0.2,false,5,1.);
        assert!(w.cuts.is_empty() && w.mist.is_empty() && w.last_mark.is_none());
        r.grounded=true;r.fallen=false;
        w.slide(&r,0.2,false,5,1.);
        assert!(w.cuts.is_empty() && w.mist.is_empty() && w.last_mark.is_none());
        r.fallen=true;
        for bad in [0,145] {
            w.slide(&r,0.2,false,bad,1.);
            assert!(w.cuts.is_empty() && w.mist.is_empty() && w.last_mark.is_none());
        }
        // Upright -> fall slide -> stand up -> upright keeps every seam clean.
        r.fallen=false;
        for _ in 0..10 {
            r.z+=r.vz*DT;
            let s=surface(r.x,r.z,false);
            r.y=s.height;r.vy=r.vz*s.dz;
            w.advance();
            w.contact(&r,0.,0.12,0.,false);
        }
        let n0=w.cuts.len();
        assert!(n0>0 && w.cuts[n0-1].spacing>0.05);
        r.fallen=true;
        for elapsed in 1..=144 {
            r.z+=r.vz*DT;
            let s=surface(r.x,r.z,false);
            r.y=s.height;r.vy=r.vz*s.dz;
            w.advance();
            w.slide(&r,0.12,false,elapsed,-1.);
        }
        let n1=w.cuts.len();
        assert!(n1>n0+10 && w.cuts[n0].starts && w.cuts[n0].spacing==0.);
        assert!(w.cuts.range(n0+1..n1).all(|c|!c.starts));
        assert!(w.last_mark.is_none());
        r.fallen=false;
        r.z+=r.vz*DT;
        let s=surface(r.x,r.z,false);
        r.y=s.height;r.vy=r.vz*s.dz;
        w.advance();
        w.contact(&r,0.,0.12,0.,false);
        assert_eq!(w.cuts.len(),n1+1);
        assert!(w.cuts[n1].starts);
        // A jump gap during a slide starts a fresh scuff instead of stretching a ribbon.
        let mut gap=Wake::default();
        let mut g=Rider::new(Sport::Board,-205.,height(-205.,1720.),1720.);
        let s=surface(g.x,g.z,false);
        g.fallen=true;g.vz=14.;g.vy=g.vz*s.dz;
        gap.advance();
        gap.slide(&g,0.2,false,5,1.);
        g.z+=10.;g.y=height(g.x,g.z);
        gap.advance();
        gap.slide(&g,0.2,false,20,1.);
        assert_eq!(gap.cuts.len(),2);
        assert!(gap.cuts[0].starts && gap.cuts[1].starts);
        // Airborne crystals settle out completely after 96 ticks.
        for _ in 0..96 {gap.advance();}
        assert!(gap.mist.is_empty() && gap.cuts.len()==2);
    }
}
