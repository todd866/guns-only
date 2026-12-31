//! Hockey stops. The solver already turns the steel across the path.
//! Absorb the slide above the bindings, with the eyes still on the exit.
use super::*;

#[derive(Default,Clone,Copy)]
pub(super) struct Stop {
    pub amount:f64,
    load:f64,
    rise:f64,
    uphill:f64,
    travel:f64,
    chest:f64,
    gaze:f64,
    breath:f64,
    relax:f64,
    board:bool,
}

impl Stop {
    pub fn new(r:&Rider,m:Motion,second:bool)->Self {
        let [pivot,load,rise]=m.stop;
        if pivot==0. || !r.grounded || r.fallen || r.sport==Sport::Wing {return Self::default()}
        let board=r.sport==Sport::Board;
        let stance=if second {-1.}else{1.};
        let travel=1.-2.*m.reverse;
        let side=pivot.signum();
        let uphill=side*travel;
        // The boarder can look over the leading shoulder without winding
        // the hips around the rear binding. Keep the same shoulder in switch.
        let (chest,gaze)=if board {
            (stance*(1.02+1.08*m.reverse)-0.71*side,stance*PI*m.reverse-1.46*side)
        }else{(-0.68*uphill,-1.46*uphill)};
        // Pivot has already been eased with the rotation of the steel.
        // Easing twice makes a switch rider snap through the shoulder change.
        let mut stop=Self{amount:pivot.abs(),load,rise,uphill,travel,chest,
            gaze:gaze.clamp(chest-1.27,chest+1.27),board,..Default::default()};
        stop.recover(m,second);
        stop
    }

    fn recover(&mut self,m:Motion,second:bool) {
        // Seconds since this seat came to rest. Let the legs finish the
        // rise before the first deep breath, then settle into a slower rhythm.
        let t=m.recovery-if second {0.92}else{0.79};
        if t<=0. || m.helmet.is_some() {return}
        let rest=smooth01(self.rise,0.88,1.)*(1.-self.load)*(1.-m.salute);
        let pulse=|a,b,c,d|rest*smooth01(t,a,b)*(1.-smooth01(t,c,d));
        let pace=if second {2.27}else{1.96};
        self.breath=pulse(0.,0.46,0.50,1.72)
            -0.46*rest*smooth01(t,1.20,2.28)*((t-1.34)*pace).cos();
        self.relax=rest*smooth01(t,0.08,0.90)*(1.-0.62*smooth01(t,1.1,2.30));

        // Look once along the open shoulder. Stay in the same unwrapped
        // angles in switch. The shoulders follow inside the head's window,
        // so even a boarder's most twisted stance can only unwind the neck.
        let glance=(self.chest-self.gaze).clamp(-0.42,0.42);
        self.gaze+=glance*pulse(0.24,0.86,1.60,2.33);
        self.chest+=0.18*glance*pulse(0.47,1.15,1.48,2.26);
    }

    pub fn body(self,deck:Basis,boots:[P;2],from:(P,Basis,Basis))->(P,Basis,Basis) {
        if self.amount==0. {return from}
        let (seat,hips,chest)=from;
        let centre=boots[0].lerp(boots[1],0.5);
        let shift=self.uphill*(0.065+0.22*self.load+0.012*self.relax);
        let down=if self.board {0.195}else{0.165};
        let along=if self.board {0.}else{0.042*self.travel};
        let carry=deck.map(centre,shift,0.635-down*self.load+0.10*self.rise+0.006*self.breath,along);
        // The hip line follows the edges more closely than the shoulders.
        // Preserve the sideways stance and the separation of the knees.
        let yaw=if self.board {-0.16*self.uphill*self.travel}else{-0.14*self.uphill};
        let seat_b=hips.rot_u(yaw).rot_r(-0.08*self.rise);
        let upper=deck.rot_f(self.uphill*(0.12+0.09*self.load+0.018*self.relax))
            .rot_u(self.chest).rot_r(0.15+0.17*self.load-0.08*self.rise-0.042*self.breath);
        (seat.lerp(carry,self.amount),hips.blend(seat_b,self.amount),chest.blend(upper,self.amount))
    }

    pub fn look(self,from:f64)->f64 {
        from+(self.gaze-from)*self.amount
    }

    pub fn arms(self,hands:&mut [P;2],shoulders:[P;2],deck:Basis,chest:Basis) {
        if self.amount==0. {return}
        let span=if self.board {0.38}else{0.29};
        for (i,hand) in hands.iter_mut().enumerate() {
            let side=if i==0 {-1.}else{1.};
            let high=side*chest.r.dot(deck.r)*self.uphill;
            let open=chest.map(shoulders[i],side*(span-0.18*self.rise),0.,0.13+0.08*self.load);
            let settle=0.010*self.breath-0.023*side*self.uphill*self.relax;
            let balance=deck.map(open,-0.085*self.uphill*self.load,
                -0.155+0.13*high*self.load-0.22*self.rise+settle,0.);
            *hand=hand.lerp(balance,self.amount);
        }
    }

    pub fn basket(self,from:P,hand:P,deck:Basis,side:f64)->P {
        if self.amount==0. {return from}
        let out=side*(0.35+0.18*self.load)+0.17*self.uphill;
        let trail=deck.map(hand,out,-0.38-0.41*self.rise,-self.travel*(0.68-0.22*self.rise));
        from.lerp(trail,self.amount)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_contacts(p:&Pose,feet:P,board:bool,second:bool,edge_sign:f64) {
        let up=p.slope_b.u;
        if !board {assert!(p.ski_b[0].f.sub(p.ski_b[1].f).len()<1e-9);}
        for i in 0..2 {
            let (o,b,profile,z)=if board {
                (p.board_origin,p.board_b,&edge::BOARD[..],if i==usize::from(second) {0.265}else{-0.265})
            }else{(p.ski_origin[i],p.ski_b[i],&edge::SKI[..],-0.02)};
            let mut low=f64::INFINITY;
            let mut rail=0.;
            for &(along,w,y,_) in profile {
                for x in [-w,w] {
                    let h=b.map(o,x,y,along).sub(feet).dot(up);
                    if h<low {(low,rail)=(h,x);}
                }
            }
            assert!((low-0.004).abs()<1e-8 && rail*edge_sign>=0.);
            assert!(p.ankle[i].sub(b.map(o,0.,0.105,z)).len()<1e-7);
            assert!((p.hip[i].sub(p.knee[i]).len()-0.44).abs()<1e-7);
            assert!((p.ankle[i].sub(p.knee[i]).len()-0.43).abs()<1e-7);
            assert!((p.shoulder[i].sub(p.elbow[i]).len()-UPPER_ARM).abs()<1e-7);
            assert!((p.elbow[i].sub(p.hand[i]).len()-FOREARM).abs()<1e-7);
            if !board {
                assert!((p.pole_tip[i].sub(p.hand[i]).len()-1.08).abs()<1e-7);
                assert!(p.pole_tip[i].sub(feet).dot(up)>= -1e-7);
            }
        }
    }

    #[test]
    fn both_edges_absorb_the_slide_and_rise_without_slipping_a_binding() {
        for sport in [Sport::Ski,Sport::Board] {
            let board=sport==Sport::Board;
            for second in [false,true] {
                for reverse in [0.,1.] {
                    for side in [-1.,1.] {
                        let mut r=Rider::new(sport,5.,32.,43.);
                        let feet=P(r.x,r.y,r.z);
                        let grade=[0.11,-0.32];
                        let travel=1.-2.*reverse;
                        let mut last:Option<[P;10]>=None;
                        let mut low=0.;
                        for tick in 0..=264 {
                            let t=f64::from(tick);
                            let pivot=side*smooth01(t,0.,if board {73.}else{65.});
                            let load=smooth01(t,16.,69.)*(1.-smooth01(t,126.,170.));
                            let rise=smooth01(t,170.,264.);
                            r.yaw=1.50*pivot+PI*reverse;
                            r.edge=pivot*(0.13+0.62*load);
                            r.vz=25.*(1.-smooth01(t,30.,170.));
                            r.vy=grade[1]*r.vz;
                            r.skid=r.speed()*(1.50*pivot).sin().abs();
                            let m=Motion{stop:[pivot,load,rise],reverse,..Default::default()};
                            let p=compute_pose(&r,second,grade,t/120.,m);
                            check_contacts(&p,feet,board,second,travel*pivot);
                            let seat=p.pelvis_pos.sub(p.ankle[0].lerp(p.ankle[1],0.5));
                            if tick==90 {
                                low=seat.dot(p.slope_b.u);
                                assert!(seat.dot(p.slope_b.r)*side*travel>0.22);
                                assert!(p.head_b.f.2>0.70);
                                assert!(p.hand[1].sub(p.hand[0]).dot(p.torso_b.r)>0.82);
                            }
                            if tick==264 {
                                assert!(seat.dot(p.slope_b.u)>low+0.20);
                                assert!(p.hand[1].sub(p.hand[0]).len()<0.85);
                            }
                            let now=[p.ankle[0],p.ankle[1],p.knee[0],p.knee[1],p.hand[0],p.hand[1],
                                p.elbow[0],p.elbow[1],p.head_pos,p.head_b.f];
                            if let Some(prev)=last {
                                for (i,(a,b)) in now.into_iter().zip(prev).enumerate() {
                                    let step=a.sub(b).len();
                                    assert!(step<0.15,"{sport:?} {second} {reverse} {side} tick {tick} joint {i}: {step}");
                                }
                            }
                            last=Some(now);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn recovery_looks_once_then_breathes_over_the_same_edges() {
        for sport in [Sport::Ski,Sport::Board] {
            for second in [false,true] {
                for reverse in [0.,1.] {
                    for side in [-1.,1.] {
                        let mut r=Rider::new(sport,5.,32.,43.);
                        let feet=P(r.x,r.y,r.z);
                        r.edge=0.13*side;
                        r.yaw=1.50*side+PI*reverse;
                        let motion=|recovery|Motion{stop:[side,0.,1.],recovery,reverse,..Default::default()};
                        // Freeze the scene clock. Only this seat's recovery advances.
                        let pose=|t|compute_pose(&r,second,[0.11,-0.32],55.,motion(t));
                        let start=pose(0.);
                        let late=pose(4.).torso_b.u;
                        let (mut glance,mut breathing)=(0_f64,0_f64);
                        let mut last:Option<[P;10]>=None;
                        for tick in 0..=960 {
                            let t=f64::from(tick)/120.;
                            let p=pose(t);
                            let stop=Stop::new(&r,motion(t),second);
                            assert!((stop.gaze-stop.chest).abs()<=1.270001);
                            check_contacts(&p,feet,sport==Sport::Board,second,side*(1.-2.*reverse));
                            for i in 0..2 {
                                assert!(p.ankle[i].sub(start.ankle[i]).len()<1e-8);
                                assert!(p.knee[i].sub(start.knee[i]).len()<0.035);
                                assert!(p.hand[i].sub(p.shoulder[i]).len()<0.54);
                            }
                            let angle=p.head_b.f.sub(start.head_b.f).len();
                            if t<=0.78 || t>=3.3 {assert!(angle<1e-8);}
                            glance=glance.max(angle);
                            if tick==228 {
                                // The uphill hip accepts weight. One glove drops
                                // farther than the other relative to its shoulder.
                                let shift=p.pelvis_pos.sub(start.pelvis_pos).dot(p.slope_b.r);
                                assert!(shift*side*(1.-2.*reverse)>0.009);
                                let arm=|i:usize|p.hand[i].sub(p.shoulder[i]);
                                assert!(arm(1).sub(arm(0)).dot(p.torso_b.u).abs()>0.03);
                            }
                            if t>4. {breathing=breathing.max(p.torso_b.u.sub(late).len());}
                            let now=[p.head_b.f,p.head_pos,p.knee[0],p.knee[1],p.elbow[0],p.elbow[1],
                                p.hand[0],p.hand[1],p.pole_tip[0],p.pole_tip[1]];
                            if let Some(prev)=last {
                                for (i,(a,b)) in now.into_iter().zip(prev).enumerate() {
                                    let step=a.sub(b).len();
                                    assert!(step<0.012,"{sport:?} {second} {reverse} {side} tick {tick} joint {i}: {step}");
                                }
                            }
                            last=Some(now);
                        }
                        assert!(glance>0.24 && glance<0.43);
                        assert!(breathing>0.016);
                    }
                }
            }
        }
    }

    #[test]
    fn each_seat_recovers_in_its_own_time_only_after_the_rise() {
        let r=Rider::new(Sport::Ski,0.,0.,0.);
        let m=Motion{stop:[1.,0.,1.],recovery:1.34,..Default::default()};
        let at=|recovery,second|Stop::new(&r,Motion{recovery,..m},second);
        assert!((at(1.34,false).gaze-at(1.34,true).gaze).abs()>0.08);
        assert!((at(5.6,false).breath-at(5.6,true).breath).abs()>0.15);
        let cam=super::super::super::Seat::new(0,0.).camera(1.);
        for masked in [Motion{salute:1.,..m},Motion{helmet:Some((cam,1.)),..m},
            Motion{stop:[1.,0.,0.7],..m},Motion{stop:[1.,1.,1.],..m}] {
            let s=Stop::new(&r,masked,false);
            assert_eq!((s.breath,s.relax,s.gaze),(0.,0.,at(0.,false).gaze));
        }
    }

    #[test]
    fn a_real_stop_keeps_the_profiles_on_the_drawn_snow() {
        use super::super::super::{hill,runout,Seat,PARK,Phase,button,DeviceInput};
        for gear in 0..2 {
            for second in [false,true] {
                let mut s=Seat::new(gear,if second {1.6}else{-1.6});
                s.run=PARK;
                s.ready();
                s.read(DeviceInput{pressed:button::DOWN,..Default::default()});
                s.begin();
                for _ in 0..5600 {
                    s.tick(false);
                    if s.phase==Phase::Finish {break}
                }
                assert!(s.stop.is_some());
                let mut span=(f64::INFINITY,f64::NEG_INFINITY);
                for n in 0..420 {
                    s.tick(false);
                    if n%3!=0 {continue}
                    for reverse in [0.,1.] {
                        let mut r=s.rider;
                        r.yaw+=PI*reverse;
                        let (y,grade)=runout::footing(&r);
                        r.y=y;
                        let m=Motion{stop:s.stop.as_ref().unwrap().pose,reverse,speed:Some(r.speed()),
                            balance:Some(s.balance.pose),..Default::default()};
                        let p=compute_pose(&r,second,grade,f64::from(n)/120.,m);
                        for i in 0..2 {
                            let (o,b,profile)=if gear==1 {(p.board_origin,p.board_b,&edge::BOARD[..])}
                                else{(p.ski_origin[i],p.ski_b[i],&edge::SKI[..])};
                            let mut gap=f64::INFINITY;
                            for &(z,w,h,_) in profile {
                                for x in [-w,w] {
                                    let q=b.map(o,x,h,z);
                                    gap=gap.min(q.1-hill::sheet(q.0,q.2));
                                }
                            }
                            span=(span.0.min(gap),span.1.max(gap));
                        }
                    }
                }
                println!("stop: {gear} {second} actual contact range {span:?}");
                assert!(span.0>0. && span.1<0.016,"{gear} {second} {span:?}");
            }
        }
    }

    #[test]
    fn a_stale_finish_pose_cannot_pull_a_rider_out_of_another_mode() {
        for (sport,grounded,fallen) in [(Sport::Wing,true,false),(Sport::Ski,true,true),(Sport::Board,false,false)] {
            let mut r=Rider::new(sport,0.,0.,0.);
            r.grounded=grounded;r.fallen=fallen;
            let pose=|stop|compute_pose(&r,false,[0.07,-0.23],0.,Motion{stop,..Default::default()});
            let (a,b)=(pose([0.;3]),pose([1.,1.,0.]));
            assert!(a.pelvis_pos.sub(b.pelvis_pos).len()<1e-9);
            assert!(a.head_b.f.sub(b.head_b.f).len()<1e-9);
            for i in 0..2 {assert!(a.hand[i].sub(b.hand[i]).len()<1e-9);}
        }
    }
}
