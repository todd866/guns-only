use super::*;
use crate::land::Plain;

fn key_press(w:&mut Wheels,keys_pressed:u32) {
    w.read(&DeviceInput {device:Device::Keyboard as u32,keys_pressed,..Default::default()},&Plain);
}

#[test]
fn planner_to_two_independent_riders_and_back() {
    let mut w=Wheels::free_drive(&Plain,None);
    w.add_second_player(&Plain);
    let parked=w.positions();
    for k in [key::TAB,key::K,key::ENTER] {key_press(&mut w,k);}
    let mut party=[None;PLACES];
    let pad=|pressed|Some(DeviceInput {device:Device::Pad as u32,pressed,..Default::default()});
    assert!(w.winter.is_none());
    party[0]=pad(0);
    party[1]=pad(button::A);
    w.read_all(&party,1920.,None,&Plain,DT);
    party[0]=pad(button::A);
    party[1]=pad(button::RIGHT);
    w.read_all(&party,1920.,None,&Plain,DT);
    for _ in 0..240 {w.tick(&Plain,None,&[]);}
    let s=&w.winter.as_ref().unwrap().seats;
    assert_eq!(s[0].phase,Phase::Riding);
    assert!(s[0].rider.z>RUNS[0].2);
    assert_eq!(s[1].phase,Phase::Ready);
    assert_eq!(s[1].rider.sport,Sport::Board);
    party[0]=None;
    party[1]=pad(button::A);
    w.read_all(&party,1920.,None,&Plain,DT);
    for _ in 0..120 {w.tick(&Plain,None,&[]);}
    assert!(w.winter.as_ref().unwrap().seats[1].rider.z>RUNS[0].2);
    for size in [(390,844),(1440,900),(844,390),(1920,1080)] {
        let [x,y,r,b]=w.winter.as_ref().unwrap().overlay(size,2).text_bounds();
        assert!(x>=0. && y>=0. && r<=size.0 as f32 && b<=size.1 as f32);
    }
    key_press(&mut w,key::TAB);
    assert!(w.winter.is_none());
    assert_eq!(w.positions(),parked);
}

#[test]
fn remote_and_glass_choose_the_park() {
    for dev in [Device::Touch,Device::Remote] {
        let mut s=Seat::new(0,0.);
        let mut send=|b,x,y|s.read(DeviceInput {device:dev as u32,pressed:if dev==Device::Touch {button::A}else{b},
            touch:[x,y],..Default::default()});
        send(button::RIGHT,-0.4,0.6);
        for _ in 0..3 {send(button::DOWN,0.35,0.6);}
        send(button::CLICK,0.,-0.5);
        assert_eq!((s.gear,s.run,s.phase),(1,PARK,Phase::Riding));
    }
}

#[test]
fn park_laps_replay_and_chair_return() {
    for gear in 0..2 {
        let lap=|| {
            let mut s=Seat::new(gear,0.);
            s.run=PARK;
            s.ready();
            s.phase=Phase::Riding;
            for _ in 0..18000 {
                s.grab = !s.rider.grounded;
                s.tick(false);
                if s.phase==Phase::Finish {break}
            }
            assert_eq!(s.phase,Phase::Finish,"gear {gear}, {:?}, falls {}",s.rider,s.falls);
            assert_eq!((s.falls,s.points),(0,400));
            assert!(s.longest>30,"points {}, longest {}",s.points,s.longest);
            let result=(s.rider,s.points,s.ticks,s.falls);
            let action=DeviceInput {keys_pressed:key::SPACE,..Default::default()};
            s.read(action);
            s.tick(false);
            assert_eq!(s.phase,Phase::Lift);
            assert!(s.rider.y>height(s.rider.x,s.rider.z)+7.);
            s.read(action);
            assert_eq!(s.phase,Phase::Ready);
            assert_eq!(s.best[gear][PARK],result.2);
            result
        };
        assert_eq!(lap(),lap());
    }
}

#[test]
fn surveyed_height_and_lift_endpoints() {
    assert!((height(204.,586.)-707.).abs()<20.);
    assert!((height(1126.,1510.)-88.).abs()<15.);
    for (_,a,b) in LIFTS {assert!(height(a[0],a[1])<height(b[0],b[1]));}
    for (_,x,z) in RUNS {
        let s=surface(x,z,false);
        assert!(s.dx.is_finite() && s.dz.is_finite() && s.height>0.);
    }
}

#[test]
fn airborne_control_and_landing_alignment() {
    let mut s=Seat::new(1,0.);
    s.run=PARK;
    s.ready();
    s.phase=Phase::Riding;
    s.read(DeviceInput {device:Device::Touch as u32,pressed:button::A,touching:1,touch:[0.7,0.9],..Default::default()});
    assert!(s.input.jump);
    s.tick(false);
    assert!(!s.rider.grounded);
    for _ in 0..500 {
        s.input.turn=if s.air<28 {1.}else{0.};
        s.tick(false);
        if s.phase!=Phase::Riding {break}
    }
    assert!(matches!(s.phase,Phase::Down(_)));
    assert_eq!((s.falls,s.points),(1,0));
    for _ in 0..145 {s.tick(false);}
    assert_eq!(s.phase,Phase::Riding);
}

#[test]
fn speed_wing_can_launch_from_alyeska() {
    let mut s=Seat::new(2,0.);
    s.phase=Phase::Riding;
    s.input.jump=true;
    for _ in 0..3600 {
        s.tick(false);
        if s.rider.wing>0.9 && s.rider.y-height(s.rider.x,s.rider.z)>3. {return}
    }
    panic!("no wing launch: {:?}",s.rider);
}

#[test]
fn ride_every_line_with_the_same_controls_as_the_player() {
    use guns_core::math::{atan2,wrap_pi};
    let mut failed=vec![];
    for gear in 0..2 {
        for (run,(_,_,_)) in RUNS.iter().enumerate() {
            let mut s=Seat::new(gear,-1.6);
            s.run=run;
            s.ready();
            s.phase=Phase::Riding;
            for _ in 0..120*270 {
                let r=&s.rider;
                let target=r.z+24.;
                let yaw=atan2(line(run,target)-r.x,24.);
                s.input.turn=if r.grounded {(wrap_pi(yaw-r.yaw)*1.55).clamp(-1.,1.)}else{0.};
                s.input.lean=if run==PARK {0.}else{((14.-r.speed())*0.28).clamp(-0.85,0.6)};
                s.tick(false);
                if s.phase==Phase::Finish {break}
            }
            if s.phase!=Phase::Finish {failed.push((run,gear,s.falls,s.rider));}
        }
    }
    assert!(failed.is_empty(),"{failed:?}");
}

#[test]
fn first_kicker_landed_half_turn_with_grab() {
    let mut s=Seat::new(1,0.);
    s.run=PARK;
    s.ready();
    s.phase=Phase::Riding;
    for _ in 0..2200 {
        let keys=if s.rider.grounded {0} else if s.air<=59 {key::RIGHT|key::SPACE} else {key::SPACE};
        s.read(DeviceInput {device:Device::Keyboard as u32,keys,..Default::default()});
        s.tick(false);
        if s.landed>0 || s.falls>0 {break}
    }
    assert_eq!((s.points,s.falls),(280,0));
}

#[test]
fn second_rider_keeps_the_board_and_line_when_going_solo() {
    let mut w = Wheels::free_drive(&Plain, None);
    w.add_second_player(&Plain);
    w.begin_snow(&Plain, 0);
    let seat = &mut w.winter.as_mut().unwrap().seats[1];
    for pressed in [button::RIGHT, button::A] {
        seat.read(DeviceInput {device: Device::Pad as u32, pressed, ..Default::default()});
    }
    for _ in 0..240 { w.tick(&Plain, None, &[]); }
    let rider = &w.winter.as_ref().unwrap().seats[1];
    let at = (rider.rider.x, rider.rider.z, rider.ticks);
    w.play_solo(1);
    let snow = w.winter.as_ref().unwrap();
    assert_eq!(w.panes(), 1);
    assert_eq!(snow.seats[0].rider.sport, Sport::Board);
    assert_eq!(snow.seats[0].phase, Phase::Riding);
    assert_eq!((snow.seats[0].rider.x, snow.seats[0].rider.z, snow.seats[0].ticks), at);
    assert_eq!(snow.seats[1].phase, Phase::Ready);
}

#[test]
fn the_ready_camera_and_weather_hints_match_each_controller() {
    let mut w = Wheels::free_drive(&Plain, None);
    w.add_second_player(&Plain);
    w.begin_snow(&Plain, 0);
    let pad = |pressed| Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() });
    w.read_snow(&[pad(button::UP), pad(button::Y | button::RB), None, None]);
    let snow = w.winter.as_ref().unwrap();
    assert_ne!(snow.seats[0].run, 0);
    assert!(!snow.seats[0].first_person);
    assert!(snow.seats[1].first_person);
    assert!(!snow.storm);
    w.read_snow(&[pad(button::RB), pad(button::A), None, None]);
    let snow = w.winter.as_ref().unwrap();
    assert!(snow.storm);
    assert!(snow.seats[1].first_person);
    assert_eq!(snow.seats[1].phase, Phase::Riding);
}

#[test]
fn shift_credit_charter_and_wagers() {
    for gear in SLED..=GROOM {
        let mut s=Seat::new(gear,0.);
        s.run=PARK;
        s.ready();
        s.job.wallet.cash=0;
        s.begin();
        if gear==GROOM {s.motor_action();}
        s.input.lean=1.;
        for _ in 0..30000 {s.tick(false);if s.phase==Phase::Finish {break}}
        assert_eq!(s.phase,Phase::Finish,"{gear} {:?}",s.rider);
        assert_eq!(s.job.wallet.cash,s.wage());
        assert_eq!(s.job.wallet.passes,1);
        s.unload();
        s.begin();
        assert_eq!(s.job.wallet.passes,0);
    }
    let mut s=Seat::new(HELI,0.);
    s.begin();
    s.motor_action();
    s.tick(false);
    s.unload();
    s.begin();
    assert_eq!(s.job.wallet.cash,70);
    s.ready();
    s.run=PARK;
    s.job.rival=1;
    for (score,cash) in [(0,50),(200,35),(280,25)] {
        s.ready();s.begin();s.points=score;
        s.job.opponent.as_mut().unwrap().points=200;
        s.settle();
        assert_eq!(s.job.wallet.cash,cash);
    }
    s.job.wallet.cash=0;s.ready();s.begin();
    assert_eq!(s.phase,Phase::Ready);
    let pair=[Wallet::default(),s.job.wallet];
    assert_eq!(Wallet::load(&Wallet::save(pair)),pair);
    assert_eq!(Wallet::load("alpine1 1 2 X"),[Wallet::default();2]);
}

#[test]
fn pilot_can_refuse_crash_or_earn_the_entire_tip() {
    for (yes,fly,cash) in [(false,false,200),(true,false,45),(true,true,415)] {
        let mut s=Seat::new(PILOT,0.);
        s.run=PARK;s.ready();s.begin();
        for _ in 0..6000 {
            if s.job.offer!=0 {s.answer(yes);}
            if !yes && s.motor.flight>=motor::FINAL {
                s.input.lean=if s.motor.landing.manual {0.}else{1.};
            }
            if fly && s.motor.flight>=motor::FINAL {
                s.input.lean=0.;
                s.input.turn= -((s.motor.landing.deck.x-s.rider.x)*0.6+s.job.risk as f64*0.44)/6.5;
            }else if fly {
                s.input.lean=1.;
                s.input.turn= -(s.job.risk as f64)*2.5/26.;
            }
            s.tick(false);
        }
        assert_eq!(s.phase,Phase::Finish);
        assert_eq!(s.job.wallet.cash,cash,"{}",s.job.receipt);
    }
}

#[test]
fn guide_can_refuse_the_cliff_or_slow_down_to_avoid_a_claim() {
    for (yes,brake,cash) in [(false,false,175),(true,false,25),(true,true,390)] {
        let mut s=Seat::new(GUIDE,0.);
        s.run=PARK;s.ready();s.begin();
        for _ in 0..18000 {
            if s.job.offer!=0 {s.answer(yes);}
            if brake && s.progress()>0.76 && s.progress()<0.91 {
                s.input.lean=((6.-s.rider.speed())*0.5).clamp(-1.,0.6);
            }else{s.input.lean=0.;}
            s.tick(false);
            if s.phase==Phase::Finish {break}
        }
        assert_eq!(s.phase,Phase::Finish);
        assert_eq!(s.job.wallet.cash,cash,"{} speed {}",s.job.receipt,s.rider.speed());
    }
}

#[test]
fn client_review_round_trips_and_skills_affect_the_traverse() {
    let mut s=Seat::new(GUIDE,0.);
    s.phase=Phase::Finish;
    let press=DeviceInput{keys_pressed:key::J,..Default::default()};
    for _ in 0..4 {s.read(press);}
    assert_eq!(s.job.wallet.ratings[clients::HUMAN],4);
    let wallets=[s.job.wallet,Wallet::default()];
    assert_eq!(Wallet::load(&Wallet::save(wallets)),wallets);
    s.ready();
    let elf=s.limit(3);
    s.read(press);
    assert!(s.limit(3)>elf);
    assert_eq!(s.client().name,"JO");
}

#[test]
fn fresh_flip_lands_but_late_flip_crashes() {
    for (delay,falls,score) in [(1,0,450),(101,1,0)] {
        let mut s=Seat::new(1,0.);
        s.run=PARK;s.ready();s.begin();
        for _ in 0..2200 {
            let keys_pressed=if s.air==delay {key::UP}else{0};
            s.read(DeviceInput {device:Device::Keyboard as u32,keys_pressed,..Default::default()});
            s.tick(false);
            if s.landed>0 || s.falls>0 {break}
        }
        assert_eq!((s.falls,s.points),(falls,score));
    }
}

#[test]
fn an_introduction_counts_only_after_guiding_that_guest() {
    let mut s=Seat::new(GUIDE,0.);
    let old=format!("alpine1 0 120 0 0 0 0 {} 5 5 7109","0 ".repeat(12));
    for (stars,met) in [("4 0",1),("0 3",2),("0 0",0)] {
        let rated=format!("alpine1 0 120 0 0 0 0 {stars} {} 5 5 7109","0 ".repeat(10));
        assert_eq!(Wallet::load(&rated)[0].met,met);
    }
    s.job.wallet=Wallet::load(&old)[0];
    for (skip,name,met) in [(true,"LARCH",0),(false,"LARCH",1),(false,"MOSS",2)] {
        s.job.wallet.guided=s.job.wallet.visit;
        s.ready();
        assert_eq!(s.client().name,name);
        if skip {
            s.read(DeviceInput{keys_pressed:key::J,..Default::default()});
            assert!(s.job.client>=clients::HUMAN);
        }
        let companion=s.job.party(1);
        s.begin();
        s.settle();
        s.settle();
        assert_eq!(s.job.party(1),companion);
        let pair=Wallet::load(&Wallet::save([s.job.wallet,Wallet::default()]));
        assert_eq!(pair[0].met,met);
        assert_eq!(pair[1],Wallet::default());
        s.job.wallet=pair[0];
    }
    for id in 0..clients::HUMAN {
        s.job.wallet.guided=s.job.wallet.visit;
        s.job.wallet.luck=(id as u32)<<10 | (id as u32)<<18;
        s.ready();
        assert_eq!(s.job.client,id);
        assert_eq!(s.job.party(1),clients::HUMAN+id);
    }
}

#[test]
fn newcomers_get_human_parties_and_rare_guests_never_bring_another() {
    let mut s=Seat::new(GUIDE,0.);
    let mut visits=vec![];
    for outing in 0..100 {
        s.ready();
        let guest=s.job.client;
        if guest<clients::HUMAN {visits.push(outing);}
        assert!(s.job.party(1)>=clients::HUMAN);
        for _ in 0..clients::PEOPLE {
            if outing<5 {assert!(s.job.client>=clients::HUMAN);}
            s.read(DeviceInput{keys_pressed:key::J,..Default::default()});
        }
        assert_eq!(guest,s.job.client);
        let pair=[s.job.wallet,Wallet::default()];
        s.job.wallet=Wallet::load(&Wallet::save(pair))[0];
        s.ready();
        assert_eq!(guest,s.job.client);
        s.begin();
        s.ticks=3900+outing;
        s.settle();
    }
    assert_eq!(visits[0],5);
    assert!((9..=17).contains(&visits.len()));
    assert!(visits.windows(2).all(|p|(6..=11).contains(&(p[1]-p[0]))));
}

#[test]
fn either_rider_can_practise_and_keep_both_balances_when_the_other_leaves() {
    for keep in 0..2 {
        let mut w = Wheels::free_drive(&Plain, None);
        w.add_second_player(&Plain);
        w.begin_snow(&Plain, 0);
        let mut wallets = [Wallet::default(); 2];
        wallets[0].cash = 0;
        wallets[1].cash = 14;
        let snow = w.winter.as_mut().unwrap();
        snow.sync(&mut wallets);
        for (i, seat) in snow.seats.iter_mut().enumerate() {
            seat.gear = i;
            seat.ready();
            seat.begin();
            assert_eq!(seat.phase, Phase::Riding);
            assert_eq!(seat.job.wallet.cash, wallets[i].cash);
        }
        w.play_solo(keep);
        w.winter.as_mut().unwrap().sync(&mut wallets);
        assert_eq!(wallets.map(|w| w.cash), if keep == 0 { [0,14] } else { [14,0] });
        assert_eq!(Wallet::load(&Wallet::save(wallets)), wallets);
    }
}

#[test]
fn chairs_pivot_at_the_grip_and_settle_before_the_next_tower() {
    for i in 0..LIFTS.len() {
        let line=lift::rope(i);
        for sign in [-1.,1.] {
            let mut last=0.;
            let mut peak=0_f64;
            let mut passes=0;
            let mut active=false;
            for k in 0..=(line.seconds*120.) as usize {
                let t=k as f64/120./line.seconds;
                let (seat,up,forward)=line.carrier(t,sign);
                let grip=line.at(t)+line.side*(2.5*sign)+V3::UP*lift::HANGER;
                assert!((seat+up*lift::HANGER-grip).length()<1e-7);
                assert!(up.dot(forward).abs()<1e-8 && (up.length()-1.).abs()<1e-8);
                let angle=line.pitch(t,sign);
                if k>0 {assert!((angle-last).abs()<0.0012);}
                last=angle;
                peak=peak.max(angle.abs());
                let seconds=line.crossing(t,sign);
                if seconds.abs()>4. {assert_eq!(angle,0.);}
                // A 5 Hz listener must observe every tower on either lane.
                if k%24==0 {
                    let on=guns_audio::tower_approach(seconds)>0.;
                    if on && !active {passes+=1;}
                    active=on;
                }
            }
            assert_eq!(passes,(line.nodes.len()-1)/lift::STEPS+1);
            assert!((0.03..0.055).contains(&peak));
        }
    }
}

#[test]
fn both_lanes_clear_the_snow_and_return_to_the_start() {
    for i in 0..LIFTS.len() {
        let line=lift::rope(i);
        let mut last=line.at(0.);
        for k in 0..=2000 {
            let p=line.at(k as f64/2000.);
            assert!((p-last).length()<=line.length/2000.+1e-7);
            for lane in [-2.5,2.5] {
                let q=p+line.side*lane;
                assert!(q.y-height(q.x,q.z)>=6.3,"line {i}, sample {k}");
            }
            last=p;
        }
    }
    let action=DeviceInput{keys_pressed:key::SPACE,..Default::default()};
    for (run,&index) in LIFT.iter().enumerate() {
        let mut s=Seat::new(0,0.);
        s.run=run;
        s.ready();
        let cash=s.job.wallet.cash;
        s.phase=Phase::Finish;
        s.read(action);
        s.read(DeviceInput{keys:key::RIGHT,keys_pressed:key::C,..Default::default()});
        s.tick(false);
        assert!(s.look>0. && s.first_person);
        let ticks=(lift::rope(index).seconds/DT).ceil() as usize;
        for _ in 1..ticks-1 {s.tick(false);}
        assert_eq!(s.phase,Phase::Lift);
        s.tick(false);
        s.tick(false);
        assert_eq!(s.phase,Phase::Ready);
        assert_eq!((s.run,s.job.wallet.cash),(run,cash));
    }
}

#[test]
fn chairmates_can_look_and_skip_independently() {
    let mut r=Resort::new(&Plain,3);
    let board=DeviceInput {keys_pressed:key::SPACE,..Default::default()};
    for s in &mut r.seats {s.phase=Phase::Finish;}
    r.seats[0].read(board);
    for _ in 0..90 {r.tick(2);}
    r.seats[1].read(board);
    r.seats[1].read(DeviceInput {keys_pressed:key::C,keys:key::LEFT,..Default::default()});
    r.tick(2);
    let [a,b]=&r.seats;
    assert_eq!(a.lift,b.lift);
    assert!(b.first_person && !a.first_person && b.look<a.look);
    let progress=b.lift;
    r.seats[0].read(board);
    r.tick(2);
    assert_eq!(r.seats[0].phase,Phase::Ready);
    assert!(r.seats[1].lift>progress);
}

#[test]
fn snow_contact_follows_a_real_park_lap_and_lift() {
    let mut resort=Resort::new(&Plain,3);
    let frame=|r:&mut Resort|{
        r.tick(1);
        let mut h=guns_audio::Heard::default();
        r.sound(1,&mut h);
        h
    };
    resort.seats[0].begin();
    let mut events=[false;3];
    for _ in 0..8000 {
        let h=frame(&mut resort);
        let s=&resort.seats[0];
        if s.phase==Phase::Finish {break}
        assert_eq!(h.snow_skis,0.);
        if !s.rider.grounded {
            assert_eq!((h.snow_board,h.snow_powder,h.snow_landing),(0.,0.,0.));
            events[1]|=h.snow_wind>0.3;
        } else {
            events[0]|=h.snow_board>0.1;
            events[2]|=h.snow_landing>0.1;
        }
    }
    assert_eq!(events,[true;3]);
    assert_eq!(resort.seats[0].phase,Phase::Finish);
    resort.seats[0].read(DeviceInput{keys_pressed:key::SPACE,..Default::default()});
    let mut crossings=0;
    let mut previous=false;
    for _ in 0..1800 {
        let h=frame(&mut resort);
        assert!(h.snow_cable>0. && h.snow_board==0.);
        let over=h.snow_sheaves>0.2;
        if over && !previous {crossings+=1;}
        previous=over;
    }
    assert_eq!(crossings,2); // departure and the first full crossarm
    resort.seats[1].gear=SLED;
    resort.seats[1].motor.speed=29.;
    resort.seats[1].input.lean=1.;
    resort.seats[1].phase=Phase::Riding;
    let mut h=guns_audio::Heard::default();
    resort.sound(2,&mut h);
    assert!(h.snow_cable>0. && h.snow_sled>0.99 && h.snow_rotor==0.);
}

#[test]
fn linked_park_line_pays_once_and_the_forecast_matches_release() {
    for gear in 0..2 {
        let mut s=Seat::new(gear,0.);
        s.run=PARK;
        s.ready();
        s.job.rival=3;
        s.begin();
        let mut predictions=vec![];
        for _ in 0..9000 {
            let keys=if s.air==0 {0}else if s.air<60 {key::RIGHT|key::SPACE}else{0};
            s.read(DeviceInput{device:Device::Keyboard as u32,keys,..Default::default()});
            if s.air==60 {
                let (angle,miss)=s.release();
                assert_eq!(miss,park::Miss::None);
                assert!((angle.to_degrees()-180.).abs()<6.);
                predictions.push(s.ticks+s.line.remaining);
            }
            let air=s.air;
            s.tick(false);
            if air>25 && s.rider.grounded {
                assert_eq!(predictions.last(),Some(&s.ticks));
                assert_eq!(s.switch,predictions.len()%2==1);
                assert_eq!(s.last.switch,!s.switch);
            }
            if s.phase==Phase::Finish {break}
        }
        assert_eq!(s.phase,Phase::Finish);
        assert_eq!((s.falls,s.chain,predictions.len()),(0,4,4));
        assert_eq!(s.line.card.map(|e|e.unwrap().points),[280,455,480,655]);
        assert_eq!(s.points,1870);
        assert_eq!((s.job.wallet.wins,s.job.wallet.cash),(1,135));
        assert!(!s.switch);
    }
}

#[test]
fn park_scoring_needs_a_real_lip_and_consecutive_jumps() {
    let mut line=park::Line::default();
    let mut chain=0;
    let turn=Trick{spin:1,..Default::default()};
    assert_eq!(line.record(turn,&mut chain),None);
    for i in [0,0,2,3] {
        let z=hill::JUMPS[i];
        line.cross(-205.,z-0.1,z+0.01);
        if i==3 {line.miss=park::Miss::Spin;}
        let points=line.record(turn,&mut chain);
        if i==2 {assert_eq!(points,Some(180));}
    }
    assert_eq!(line.card.map(|e|e.map(|v|v.points)),[Some(180),None,Some(180),Some(0)]);
    assert_eq!(chain,0);
}

#[test]
fn brake_trigger_does_not_start_a_flip_and_countersteer_checks_spin() {
    let mut s=Seat::new(1,0.);
    s.run=PARK;
    s.ready();
    s.begin();
    let mut pad=DeviceInput{device:Device::Pad as u32,left:[0.,1.],triggers:[1.,0.],..Default::default()};
    s.read(pad);
    for _ in 0..2000 {s.tick(false);if s.air>5 {break}}
    assert!(s.line.remaining>40);
    pad.triggers=[0.;2];
    s.read(pad);
    assert_eq!(s.flip,0);
    pad.left[1]=0.;s.read(pad);
    pad.left[1]=1.;s.read(pad);
    assert_eq!(s.flip,1);
    let (mut coast,mut check)=(6.4,6.4);
    for _ in 0..20 {
        park::rotate(&mut 0.,&mut coast,0.);
        park::rotate(&mut 0.,&mut check,-1.);
    }
    assert!(check.abs()<coast*0.5);
}

#[test]
fn park_forecasts_and_scorecards_fit_each_screen() {
    let mut resort=Resort::new(&Plain,3);
    for seat in &mut resort.seats {
        seat.begin();
        for _ in 0..2400 {
            seat.tick(false);
            if seat.air>45 {break}
        }
        assert!(!seat.rider.grounded);
        seat.flip=1;
        seat.grab=true;
    }
    for finished in [false,true] {
        if finished {
            for seat in &mut resort.seats {
                seat.phase=Phase::Finish;
                seat.line.card.fill(Some(park::Entry {
                    trick:Trick{spin:-4,flips:-2,switch:true,grab:true,grip:Grip::Back},points:2095,bonus:300,miss:park::Miss::None,
                }));
                seat.points=8380;
                seat.high[seat.gear]=8380;
            }
        }
        for size in [(390,844),(844,390),(1366,768),(1920,1080)] {
            for seats in 1..=2 {
                let [l,t,r,b]=resort.overlay(size,seats).text_bounds();
                assert!(l>=0. && t>=0. && r<=size.0 as f32 && b<=size.1 as f32);
            }
        }
    }
}

#[test]
fn wing_laps_cross_the_line_and_settle_on_skis_before_payment() {
    for run in [0,PARK] {
        let mut s=Seat::new(2,-1.6);
        s.run=run;
        s.ready();
        s.job.rival=1;
        let press=DeviceInput{keys_pressed:key::SPACE,..Default::default()};
        s.read(press);
        s.tick(false);
        s.read(press);
        let mut over_line=false;
        let mut flared=false;
        for _ in 0..15000 {
            let f=&s.flight;
            let flare=!flared && f.airborne>200 && f.closing>0.6 && f.clearance<f.closing*1.15;
            if flare {flared=true;}
            s.read(DeviceInput{keys:if flare {key::DOWN}else{0},..Default::default()});
            s.tick(false);
            if s.rider.z>=ENDS[run] && !s.rider.grounded {
                over_line=true;
                assert_eq!(s.phase,Phase::Riding);
                assert_eq!(s.job.wallet.cash,100);
            }
            if s.phase==Phase::Finish {break}
        }
        assert_eq!(s.phase,Phase::Finish,"run {run} {:?}",s.rider);
        assert_eq!(s.falls,0);
        assert!(flared && s.flight.peak>2. && s.flight.airborne>240);
        if run==PARK {assert!(over_line && s.flight.peak>40.);}
        assert!(s.rider.grounded && s.flight.settled(&s.rider));
        s.read(press);
        assert_eq!(s.phase,Phase::Lift);
        s.read(press);
        assert_eq!(s.phase,Phase::Ready);
        assert_eq!(s.flight.airborne,0);
    }
}

#[test]
fn wing_brake_has_a_flare_range_and_a_skim_resets_rollout() {
    let mut s=Seat::new(2,0.);
    let f=&mut s.flight;
    let r=&mut s.rider;
    r.grounded=false;
    r.wing=1.;
    for t in 1..=150 {
        let mut input=Input{lean:-1.,..Default::default()};
        f.controls(r,&mut input,ENDS[1]);
        if t<=90 {assert_eq!(input.lean,-0.45);}
        if t==150 {assert_eq!(input.lean,-1.);}
    }
    r.wing=0.;
    r.grounded=true;
    for _ in 0..41 {f.record(r);}
    assert!(!f.settled(r));
    r.grounded=false;
    f.record(r);
    r.grounded=true;
    f.record(r);
    assert!(!f.settled(r));
}

#[test]
fn meadow_is_packed_through_rollout_and_accuracy_uses_first_contact() {
    for z in 2180..=2540 {
        for x in -232..=-178 {
            assert!(hill::distance(x.into(),z.into())<=27.);
        }
        assert!(hill::depth(-205.,z.into(),false)<0.06);
    }
    let mut f=wing::Flight::default();
    let mut r=Rider::new(Sport::Wing,-202.,height(-202.,2471.)+4.,2471.);
    r.wing=1.;
    r.grounded=false;
    f.record(&r);
    r.grounded=true;
    f.record(&r);
    assert_eq!(f.touchdown,Some(5.));
    r.x = -205.;
    r.z=2475.;
    f.record(&r);
    assert_eq!(f.touchdown,Some(5.));
    r.grounded=false;
    f.record(&r);
    assert_eq!(f.touchdown,None);
    r.grounded=true;
    f.record(&r);
    assert_eq!(f.touchdown,Some(0.));
    f.recover();
    assert_eq!(f.touchdown,None);
}

#[test]
fn digital_turns_reach_every_gate_course_in_both_weathers() {
    for storm in [false,true] {
        for gear in 0..2 {
            for run in [0,1,2,4] {
                let mut s=Seat::new(gear,-1.6);
                s.run=run;s.ready();s.begin();
                let mut slow=0;
                let mut max_error=0_f64;
                for n in 0..120*260 {
                    if n%24==0 {
                        let r=&s.rider;
                        let angle=s.bearing();
                        let turn=if !r.grounded {0}else if angle>0.14 {key::RIGHT}else if angle< -0.14 {key::LEFT}else{0};
                        let pace=if r.speed()<8. {key::UP}else if r.speed()>14. {key::DOWN}else{0};
                        s.read(DeviceInput{keys:turn|pace,..Default::default()});
                    }
                    s.tick(storm);
                    let r=&s.rider;
                    if n>600 && r.speed()<1. {slow+=1;}
                    max_error=max_error.max((r.x-line(run,r.z)).abs());
                    if s.phase==Phase::Finish {break}
                }
                assert_eq!(s.phase,Phase::Finish,"run {run} gear {gear} storm {storm}");
                assert_eq!((s.falls,slow),(0,0));
                assert!(s.gates*4>=s.next as u32*3 && max_error<22.);
                println!("storm {storm} gear {gear} run {run} {:?} {:.1}s stopped {:.1}s falls {} gates {}/{} offset {max_error:.1} end {:.0} {:.0}",s.phase,s.ticks as f64*DT,slow as f64*DT,s.falls,s.gates,s.next,s.rider.x,s.rider.z);
            }
        }
    }
}

#[test]
fn forward_strokes_restart_on_level_snow_and_taper_at_glide_speed() {
    let flat=|_,_|Surface{height:0.,dx:0.,dz:0.,powder:0.1,wind:[0.;3]};
    for sport in [Sport::Ski,Sport::Board] {
        let mut r=Rider::new(sport,0.,0.,0.);
        let mut stroke=traverse::Stroke::default();
        for lean in [0.,1.,-1.,1.] {
            let start=r.z;
            for _ in 0..600 {
                let input=Input{lean,..Default::default()};
                stroke.step(&mut r,input,flat);
                r.step(input,flat);
                assert!(r.speed()<5.1 && r.grounded);
            }
            if lean>0. {assert!(r.z-start>9.,"{sport:?} {r:?}");}
            else {assert_eq!(r.speed(),0.);}
        }
        r.grounded=false;
        r.vz=0.;
        for _ in 0..240 {stroke.step(&mut r,Input{lean:1.,..Default::default()},flat);}
        assert_eq!(r.vz,0.);
    }
}

#[test]
fn controller_loss_matches_lean() {
    let mut rows = String::new();
    for connected in [false, true] {
        for on_lift in [false, true] {
            rows.push_str(&format!("{}\n", advances(connected, on_lift)));
        }
    }
    assert_eq!(rows, include_str!("../../../../../lean/vectors/rider.txt"));
}

#[test]
fn either_rider_can_lose_a_pad_without_losing_the_run_or_stopping_the_other() {
    for lost in 0..2 {
        let mut w = Wheels::free_drive(&Plain, None);
        w.add_second_player(&Plain);
        w.begin_snow(&Plain, 0);
        let pad = |pressed| Some(DeviceInput { device: Device::Pad as u32, pressed, ..Default::default() });
        w.read_snow(&[pad(0), pad(button::RIGHT), None, None]);
        w.read_snow(&[pad(button::A), pad(button::A), None, None]);
        let snow = w.winter.as_mut().unwrap();
        for _ in 0..180 { snow.tick(2); }
        snow.seats[lost].first_person = true;
        let at = |s: &Seat| (s.rider.x, s.rider.z, s.ticks, s.gear, s.job.wallet.cash, s.first_person, s.balance.pose);
        let before = snow.seats.each_ref().map(at);
        let mut hands = [pad(0), pad(0), None, None];
        hands[lost] = None;
        w.read_snow(&hands);
        let snow = w.winter.as_mut().unwrap();
        for _ in 0..120 { snow.tick(2); }
        assert_eq!(at(&snow.seats[lost]), before[lost]);
        assert_eq!(snow.feedback(lost), [0.; 2]);
        assert!(snow.seats[1-lost].rider.z > before[1-lost].1);
        hands[lost] = pad(0);
        w.read_snow(&hands);
        let snow = w.winter.as_mut().unwrap();
        for _ in 0..60 { snow.tick(2); }
        assert!(snow.seats[lost].rider.z > before[lost].1);
        assert_eq!(snow.seats[lost].ticks, before[lost].2 + 60);
        assert!(snow.seats[lost].first_person && !snow.seats[1-lost].first_person);
        for s in &mut snow.seats { s.ride_lift(0.25); }
        hands[lost] = None;
        w.read_snow(&hands);
        let snow = w.winter.as_mut().unwrap();
        snow.tick(2);
        assert!(snow.seats[lost].lift > 0.25);
        assert_eq!(snow.seats[0].lift, snow.seats[1].lift);
    }
}

#[test]
fn guests_carve_their_own_lines_and_stop_on_snow() {
    let mut s=Seat::new(GUIDE,0.);
    s.run=PARK;s.ready();s.begin();
    let mut edges=[0.0_f64;2];
    let mut air=[0;2];
    let mut land=[false;2];
    for _ in 0..3500 {
        s.tick(false);
        for (i,g) in s.job.guests.iter().enumerate() {
            let skier=g.rider.as_ref().unwrap();
            edges[i]=edges[i].max((skier.edge-s.rider.edge).abs());
            if !skier.grounded {air[i]+=1;}
            if g.compression>0.1 {land[i]=true;}
            assert!(skier.y>=height(skier.x,skier.z)-1e-6);
        }
        assert!(s.job.trail.len()<70);
    }
    assert!(edges.into_iter().all(|edge|edge>0.15),"{edges:?}");
    assert!(air.into_iter().all(|frames|frames>20),"{air:?}");
    assert!(land.into_iter().all(|hit|hit),"{land:?}");
    for _ in 0..600 {s.follow_guests();}
    let stopped=s.job.guests.each_ref().map(|g|g.rider.unwrap());
    for _ in 0..600 {s.follow_guests();}
    for (g,before) in s.job.guests.iter().zip(stopped) {
        let after=g.rider.unwrap();
        assert!(after.grounded && after.speed()<0.001);
        assert!((before.x-after.x).abs()<0.001 && (before.z-after.z).abs()<0.001);
        assert_eq!(g.tracks.len(),84);
    }
}

#[test]
fn guide_commits_at_the_mark_and_only_once() {
    for (speed,grounded,safe) in [(8.,true,true),(10.,true,false),(6.,false,false)] {
        let mut s=Seat::new(GUIDE,0.);
        s.run=PARK;s.ready();s.begin();s.job.risk=3;
        s.follow_guests();
        let z=s.job.cliff.unwrap().z-clients::CHECK;
        s.rider.z=z-0.1;
        s.follow_guests();
        assert!(s.check_distance().unwrap()>0. && s.job.bypass.is_none());
        s.rider.z=z;s.rider.vz=speed;s.rider.grounded=grounded;
        s.rider.y=height(s.rider.x,z)+if grounded {0.}else{1.};
        s.follow_guests();
        assert_eq!(s.job.bypass,Some(safe));
        s.rider.vz=if safe {20.}else{1.};
        s.rider.grounded=true;
        s.follow_guests();
        assert_eq!(s.job.bypass,Some(safe));
    }
}

#[test]
fn guests_land_without_bouncing_and_leave_no_tracks_in_the_air() {
    let mut s=Seat::new(GUIDE,0.);
    s.run=PARK;s.ready();s.begin();
    let mut flight=0;
    let mut landed=None;
    let mut frames=0;
    let mut fall=0;
    for _ in 0..7000 {
        if s.job.offer>0 {s.answer(true);}
        let tracks=s.job.guests[0].tracks.back().copied();
        let before=s.job.guests[0].rider;
        let launched=s.job.hazard>0.;
        s.tick(false);
        let g=&s.job.guests[0];
        let r=g.rider.unwrap();
        if launched {
            fall+=1;
            assert_eq!(tracks,g.tracks.back().copied());
            assert!((r.z-before.unwrap().z-r.vz*DT).abs()<1e-8);
        }else if let Some(t)=landed {
            if s.ticks-t<=45 {
                assert!(r.grounded,"second takeoff after {} frames",s.ticks-t);
                frames+=1;
            }
        }else if !r.grounded {
            flight+=1;
        }else if flight>30 {
            landed=Some(s.ticks);
            assert!(g.compression>0.);
        }else {flight=0;}
        if s.phase==Phase::Finish {break}
    }
    assert_eq!(frames,45);
    assert!(fall>30 && s.job.failed);
    assert_eq!(s.job.wallet.cash,25);
}

#[test]
fn the_coach_holds_a_tighter_line_than_the_beginner() {
    let mut lead=Seat::new(GUIDE,0.);
    lead.run=PARK;lead.ready();
    let mut widths=[0.0_f64;2];
    let mut gaps=[0.0_f64;2];
    for (i,skill) in [1,5].into_iter().enumerate() {
        lead.ready();
        lead.job.client=clients::CLIENTS.iter().enumerate().skip(clients::HUMAN)
            .find(|(_,client)|client.skill==skill).unwrap().0;
        let mut inside=f64::MAX;
        let mut outside=f64::MIN;
        for tick in 0..720 {
            lead.rider.z=1580.+tick as f64*0.1;
            lead.follow_guests();
            if tick>180 {
                let guest=lead.job.guests[0].rider.unwrap();
                inside=inside.min(guest.x);
                outside=outside.max(guest.x);
                gaps[i]=lead.rider.z-guest.z;
            }
        }
        widths[i]=outside-inside;
    }
    assert!(widths[0]>2.*widths[1],"{widths:?}");
    assert!(gaps[0]>gaps[1]+1.,"{gaps:?}");
}

#[test]
fn a_portrait_guide_can_see_both_guests() {
    let mut s=Seat::new(GUIDE,0.);
    s.run=PARK;s.ready();s.begin();
    for _ in 0..6000 {
        s.tick(false);
        if s.ticks.is_multiple_of(12) {
            for aspect in [390./844.,844./390.,0.4,1.] {
                let camera=s.camera(aspect);
                for guest in &s.job.guests {
                    let r=guest.rider.unwrap();
                    for y in [0.,1.85] {
                        let (x,y)=camera.project(aspect,v3(r.x,r.y+y,r.z)).unwrap();
                        assert!(x.abs()<0.94 && y.abs()<0.84,"{} aspect {aspect} at {x} {y}",s.ticks);
                    }
                }
            }
        }
        if s.phase==Phase::Finish {break}
    }
    assert_eq!(s.phase,Phase::Finish);
}

#[test]
fn the_cabin_clears_the_instruments_through_the_whole_approach() {
    for run in 0..RUNS.len() {
        for (gear,climb) in [(HELI,false),(PILOT,false),(PILOT,true)] {
            let mut s=Seat::new(gear,-1.6);
            s.run=run;s.ready();s.begin();
            for _ in 0..12000 {
                if climb {
                    if s.job.offer>0 {s.answer(true);}
                    s.input.lean=1.;
                    s.input.turn= -(s.job.risk as f64)*2.5/26.;
                }
                s.tick(false);
                if s.motor.flight<0.73 {continue}
                let r=&s.rider;
                let p=v3(r.x,r.y,r.z);
                let tail=p+V3::UP*2.02-V3::from_heading(r.yaw,0.)*6.58;
                for aspect in [16./9.,8./9.,390./844.] {
                    let cam=s.camera(aspect);
                    for point in [p,p+V3::UP*1.4,p+V3::UP*3.1,tail] {
                        let (x,y)=cam.project(aspect,point).unwrap();
                        assert!(x.abs()<0.90 && (-0.54..0.62).contains(&y),
                            "run {run} gear {gear} climb {climb} aspect {aspect} flight {} at {x} {y}",s.motor.flight);
                    }
                }
                if s.motor.flight>=motor::FINAL {break}
            }
            assert!(s.motor.flight>=motor::FINAL && !s.job.failed);
            if climb {assert_eq!(s.job.bonus,215);}
        }
    }
}

#[test]
fn pilot_recovers_a_miss_or_breaks_the_skids_on_contact() {
    for (dive,cash) in [(false,200),(true,45)] {
        let mut s=Seat::new(PILOT,0.);
        s.run=PARK;s.ready();s.begin();
        while s.motor.flight<motor::FINAL {s.tick(false);assert!(s.ticks<6000);}
        if !dive {
            s.input.turn=1.;
            for _ in 0..240 {s.tick(false);}
            s.input.turn=0.;
            for _ in 0..840 {s.tick(false);}
            assert_eq!(s.phase,Phase::Riding);
            assert!(s.motor.landing.height>3. && s.motor.landing.height<4.);
            assert_eq!(s.job.wallet.cash,120);
            s.input.turn= -1.;
            while s.motor.landing.deck.x-s.rider.x>2. {s.tick(false);assert!(s.ticks<8000);}
            s.input.turn=0.;
        }else{s.input.lean= -1.;}
        for _ in 0..900 {s.tick(false);if s.phase==Phase::Finish {break}}
        assert_eq!(s.phase,Phase::Finish);
        assert_eq!(s.job.failed,dive);
        assert_eq!(s.rider.y,s.motor.landing.deck.y);
        assert!(s.rider.grounded && s.motor.landing.impact>0.);
        assert_eq!(s.job.wallet.cash,cash);
        assert_eq!(s.job.wallet.passes,u32::from(!dive));
        let stamp=(s.ticks,s.motor.landing.elapsed,s.job.wallet.jobs);
        for _ in 0..240 {s.tick(false);}
        assert_eq!(s.motor.landing.parked,if dive {0}else{240});
        assert_eq!((s.ticks,s.motor.landing.elapsed,s.job.wallet.jobs),stamp);
        assert!(s.motor.landing.impact<0.001);
        assert_eq!(s.job.wallet.cash,cash);
    }
}

#[test]
fn every_drop_connects_the_helipad_to_a_paid_or_included_ride() {
    for (run,(_,_,start)) in RUNS.iter().copied().enumerate() {
        for gear in [HELI,PILOT] {
            let mut s=Seat::new(gear,-1.6);
            s.run=run;s.ready();s.begin();
            for _ in 0..12000 {
                if gear==PILOT && s.motor.flight>=motor::FINAL {
                    s.input.lean=if s.motor.landing.manual {0.}else{1.};
                }
                s.tick(false);
                if s.phase==Phase::Finish {break}
            }
            assert_eq!(s.phase,Phase::Finish);
            assert!(s.rider.grounded && !s.job.failed);
            assert!((s.rider.y-s.motor.landing.deck.y).abs()<0.001);
            assert!(s.motor.landing.aligned(s.rider.x));
            let paid=s.job.wallet.cash;
            s.unload();s.begin();
            assert_eq!(s.phase,Phase::Riding);
            assert_eq!(s.job.wallet.passes,0);
            assert_eq!(s.job.wallet.cash,paid);
            assert_eq!(s.rider.z,start);
        }
    }
}

#[test]
fn pilot_carries_velocity_into_the_hover_and_checks_skid_speed() {
    let mut s=Seat::new(PILOT,0.);
    s.run=PARK;s.ready();s.begin();
    for _ in 0..5000 {
        s.tick(false);
        if s.motor.flight>=motor::FINAL {break}
    }
    assert_eq!(s.motor.landing.sink,-s.rider.vy);
    assert!(s.motor.landing.height>7.);
    s.job.risk=3;
    s.input.lean=0.2;
    s.tick(false);
    s.input.lean=0.;
    for _ in 1..120 {s.tick(false);}
    assert!(s.motor.landing.manual);
    assert!(s.motor.landing.slide>1.);
    s.motor.landing.slide=3.;
    s.motor.landing.height=0.006;
    s.rider.y=s.motor.landing.deck.y+0.006;
    s.tick(false);
    assert!(s.job.failed && s.job.receipt.starts_with("SKID STRIKE"));
    assert_eq!(s.job.wallet.cash,45);
}

#[test]
fn a_pilot_must_take_over_on_final_to_collect_the_fare() {
    for run in 0..RUNS.len() {
        for noise in [0.,0.08] {
            let mut s=Seat::new(PILOT,0.);
            s.run=run;s.ready();s.begin();
            let before=s.job.wallet;
            // An earlier climb does not count as flying the approach.
            for _ in 0..12000 {
                s.input.lean=if s.motor.flight<0.4 {1.}else{noise};
                if s.motor.flight>=motor::FINAL {s.input.turn=noise;}
                s.tick(false);
            }
            assert_eq!(s.phase,Phase::Riding);
            assert!(!s.motor.landing.manual && (s.motor.landing.height-3.5).abs()<0.01);
            assert_eq!(s.job.wallet,before);
            assert!(s.job.receipt.is_empty());
            s.input.turn=0.;
            s.input.lean=1.;
            for _ in 0..20 {s.tick(false);}
            s.input.lean=0.;
            for _ in 0..600 {s.tick(false);}
            assert_eq!(s.phase,Phase::Finish);
            assert_eq!(s.job.wallet.cash,before.cash+80);
            assert_eq!(s.job.wallet.passes,before.passes+1);
            s.ready();
            assert!(!s.motor.landing.manual);
        }
    }
}

#[test]
fn hover_assist_tracks_the_terrain_outside_every_pad() {
    for run in 0..RUNS.len() {
        for dx in [-18.,18.] {
            let mut s=Seat::new(PILOT,0.);
            s.run=run;s.ready();s.begin();
            s.motor.flight=motor::FINAL;
            let a=&mut s.motor.landing;
            s.rider.x=a.deck.x+dx;
            s.rider.z=a.deck.z;
            s.rider.y=a.floor(s.rider.x).max(a.deck.y)+8.;
            a.height=s.rider.y-a.deck.y;
            for _ in 0..1000 {s.tick(false);}
            assert_eq!(s.phase,Phase::Riding);
            let a=&s.motor.landing;
            assert!((s.rider.y-a.floor(s.rider.x).max(a.deck.y)-3.5).abs()<0.1);
            assert_eq!(s.job.wallet.cash,120);
        }
    }
}


#[test]
fn shuttle_boards_and_delivers_on_every_route() {
    for run in 0..RUNS.len() {
        for storm in [false,true] {
            let mut s=Seat::new(CAT,0.);
            s.run=run;
            s.ready();
            s.begin();
            for _ in 0..60000 {
                s.input.lean=if s.in_bay() {-1.}else{1.};
                s.tick(storm);
                if s.phase==Phase::Finish {break}
            }
            assert!(s.motor.aboard && s.phase==Phase::Finish,"run {run} {:?}",s.rider);
            for _ in 0..60 {s.tick(storm);}
            assert_eq!((s.job.wallet.cash,s.job.wallet.jobs,s.job.wallet.passes),(180,1,1));
            s.unload();
            s.begin();
            assert_eq!((s.job.wallet.cash,s.job.wallet.passes),(180,0));
        }
    }
}

#[test]
fn shuttle_can_miss_reverse_and_retry() {
    let mut s=Seat::new(CAT,0.);
    s.run=PARK;
    s.ready();
    s.begin();
    s.input.lean=1.;
    for _ in 0..3600 {
        s.tick(false);
        if s.rider.z<s.stop_z()-12. {break}
    }
    assert!(!s.in_bay() && !s.motor.aboard && s.motor.dwell==0);
    s.motor_action();
    for _ in 0..1800 {
        if s.in_bay() {s.input.lean= -1.;}
        s.tick(false);
        if s.motor.aboard {break}
    }
    assert!(s.motor.aboard && !s.motor.reverse);
    assert_eq!(s.job.wallet.jobs,0);
    s.ready();
    assert!(!s.motor.aboard && s.motor.dwell==0);
}

#[test]
fn refinery_shuttle_brake_windows() {
    let mut s=Seat::new(CAT,0.);
    s.run=PARK;
    s.ready();
    s.begin();
    for _ in 0..2 {
        s.input.lean=1.;
        let start=s.ticks;
        while s.rider.z>s.stop_z()+3. && s.ticks-start<12000 {s.tick(false);}
        eprintln!("Refinery drive {} s",f64::from(s.ticks-start)*DT);
        s.input.lean= -1.;
        for _ in 0..360 {s.tick(false);}
        assert!(s.motor.aboard);
    }
    assert_eq!(s.phase,Phase::Finish);
}

#[test]
fn park_has_two_grounded_bypasses_for_skis_and_board() {
    for gear in 0..2 {
        for offset in [-17.,17.] {
            let mut s=Seat::new(gear,offset);
            s.run=PARK;
            s.ready();
            s.begin();
            for _ in 0..18000 {
                s.tick(false);
                assert!(s.rider.grounded,"{gear} {offset} {:?}",s.rider);
                if s.phase==Phase::Finish {break}
            }
            assert_eq!(s.phase,Phase::Finish);
            assert_eq!((s.falls,s.points),(0,0));
            assert!(s.line.card.iter().all(Option::is_none));
        }
    }
}

#[test]
fn shoulders_fall_away_evenly_and_only_the_face_scores() {
    for z in hill::JUMPS {
        let top=height(-205.,z);
        for side in [-1.,1.] {
            let at=|d:f64|height(-205.+side*d,z);
            assert_eq!(at(hill::FACE),top);
            assert!(at(10.)<top && at(10.)>at(hill::BYPASS));
            assert_eq!(at(hill::BYPASS),at(18.));
            let mut s=Seat::new(1,0.);
            s.line.cross(-205.+side*10.,z-0.1,z);
            assert!(s.line.lip.is_none());
            s.line.cross(-205.+side*hill::FACE,z-0.1,z);
            assert!(s.line.lip.is_some());
        }
    }
}

#[test]
fn locals_earn_their_park_scores_on_snow() {
    for gear in 0..2 {
        for storm in [false,true] {
            for (local,offset) in (1..=3).flat_map(|id|[-1.6,1.6].map(|side|(id,side))) {
                let mut s=Seat::new(gear,offset);
                s.run=PARK;s.ready();s.job.rival=local;s.begin();
                for _ in 0..9000 {
                    s.tick(storm);
                    if s.phase==Phase::Finish && !s.awaiting_result() {break}
                }
                let p=s.job.opponent.as_ref().unwrap();
                assert_eq!(p.points,park::preview(local),"gear {gear} storm {storm} local {local} falls {} {:?}",p.falls,p.line.card.map(|v|v.map(|e|(e.trick,e.points,e.miss))));
                assert!(p.line.card.iter().all(Option::is_some));
                assert_eq!(p.falls,0);
                assert_eq!((s.job.wallet.losses,s.job.wallet.cash),(1,105-s.stake()));
                assert!(p.job.opponent.is_none());
                s.ready();
                assert!(s.job.opponent.is_none());
            }
        }
    }
}


#[test]
fn early_park_finish_waits_for_last_trick_and_pays_once() {
    let mut s=Seat::new(1,0.);
    s.run=PARK;s.ready();s.job.rival=1;s.begin();
    s.phase=Phase::Finish;
    s.points=200;
    s.read(DeviceInput{keys_pressed:key::SPACE,..Default::default()});
    assert!(s.awaiting_result());
    for _ in 0..800 {s.tick(false);}
    assert!(!s.awaiting_result());
    assert_eq!((s.job.wallet.cash,s.job.wallet.wins,s.job.wallet.losses),(105,0,0));
    assert!(s.job.receipt.contains("DRAW"));
    s.ready();s.begin();
    let p=s.job.opponent.as_mut().unwrap();
    p.ticks=90*120-1;
    s.phase=Phase::Finish;
    s.points=100;
    s.tick(false);
    assert_eq!((s.job.wallet.cash,s.job.wallet.wins),(95,1));
}

#[test]
fn locals_drive_every_gate_course() {
    let mut failures=vec![];
    for run in [0,1,2,4] {
        for gear in 0..2 {
            for (storm,offset) in [false,true].into_iter().flat_map(|w|[-3.4,3.4].map(|x|(w,x))) {
                let mut last=u32::MAX;
                for local in 1..=3 {
                    let mut s=Seat::new(gear,offset);
                    s.run=run;s.ready();s.begin();
                    for _ in 0..120*390 {
                        s.race_input(local);
                        s.tick(storm);
                        if s.phase==Phase::Finish {break}
                    }
                    let time=s.race_time();
                    println!("trial {run} {gear} {storm} {offset} {local} {} {}/{} falls {} time {}",s.ticks,s.gates,s.next,s.falls,time);
                    if s.phase!=Phase::Finish || s.gates*4<s.next as u32*3 || s.falls!=0 || time>=last {
                        failures.push((run,gear,storm,local,time,s.gates,s.next,s.falls));
                    }
                    last=time;
                }
            }
        }
    }
    assert!(failures.is_empty(),"{failures:?}");
}

#[test]
fn gate_penalties_settle_after_the_last_shared_split() {
    for (player_misses,peer_misses,margin,cash) in [(0,0,0,105),(1,0,80,100),(0,1,-80,110)] {
        let mut s=Seat::new(0,0.);
        s.job.rival=1;s.begin();
        let p=s.job.opponent.as_mut().unwrap();
        p.phase=Phase::Finish;
        p.ticks=(3000_i32+margin) as u32;
        p.next=3;p.gates=3-peer_misses;
        p.job.splits=vec![1000,2000,2700];
        s.ticks=3000;s.next=3;s.gates=3-player_misses;
        s.job.splits=vec![1010,1920];
        assert_eq!(s.split(s.job.opponent.as_ref().unwrap()),Some((2,-80)));
        s.settle();
        assert_eq!(s.job.wallet.cash,cash);
        s.ready();
        assert!(s.job.splits.is_empty());
    }
}

#[test]
fn local_brakes_beyond_the_finish_without_changing_the_result() {
    for run in [0,1,2,4] {
        let mut s=Seat::new(1,-1.6);
        s.run=run;s.ready();s.job.rival=3;s.begin();
        for _ in 0..120*390 {
            s.advance_opponent(false);
            if s.job.opponent.as_ref().unwrap().phase==Phase::Finish {break}
        }
        let peer=s.job.opponent.as_ref().unwrap();
        let finish=peer.race_time();
        let z=peer.rider.z;
        for _ in 0..600 {s.advance_opponent(false);}
        let peer=s.job.opponent.as_ref().unwrap();
        assert_eq!(peer.race_time(),finish);
        assert!(peer.rider.z>z+2. && peer.rider.speed()<0.1,"{run} {z} {:?}",peer.rider);
    }
}

#[test]
fn local_wings_launch_fly_and_settle_on_all_runs() {
    assert_eq!(ENDS.len(),RUNS.len());
    for (run,end) in ENDS.into_iter().enumerate() {
        for (storm,offset) in [false,true].into_iter().flat_map(|w|[-1.6,1.6].map(|x|(w,x))) {
            let mut last=u32::MAX;
            for local in 1..=3 {
                let mut s=Seat::new(2,offset);
                s.run=run;s.ready();s.job.rival=local;s.begin();
                for _ in 0..120*391 {
                    s.advance_opponent(storm);
                    if s.job.opponent.as_ref().unwrap().phase==Phase::Finish {break}
                }
                let p=s.job.opponent.as_ref().unwrap();
                assert!(p.phase==Phase::Finish && !p.job.failed && p.flight.qualified() &&
                    p.flight.settled(&p.rider) && p.rider.z>=end && p.falls==0 && p.ticks<last,
                    "run {run} storm {storm} lane {offset} rival {local} {} ticks after {last}, {} falls, {} air {:?}",p.ticks,p.falls,p.flight.airborne,p.rider);
                assert_eq!(p.race_time(),p.ticks);
                last=p.ticks;
            }
        }
    }
}

#[test]
fn wing_requires_flight_and_does_not_count_park_tricks_or_ground_gates() {
    for run in [0,PARK] {
        for (air,delta,cash) in [(239,50,75),(240,50,135),(240,0,105),(240,-50,75)] {
            let mut s=Seat::new(2,0.);
            s.run=run;s.ready();s.job.rival=3;s.begin();
            s.next=3;s.ticks=1000;s.flight.airborne=air;s.phase=Phase::Finish;
            let peer=s.job.opponent.as_mut().unwrap();
            peer.ticks=(1000_i32+delta) as u32;
            peer.phase=Phase::Finish;
            peer.flight.airborne=800;
            assert!(!s.awaiting_result());
            s.settle();
            s.settle();
            assert_eq!(s.job.wallet.cash,cash);
        }
    }
}

#[test]
fn personal_requests_need_real_skiing_and_a_safe_finish() {
    for (slot,tip) in [(0,40),(2,35),(4,25),(5,30)] {
        for claim in [false,true] {
            let mut s=Seat::new(GUIDE,0.);
            s.job.slot=slot;
            s.run=PARK;s.ready();s.begin();
            for _ in 0..18000 {
                if s.job.offer>0 {s.answer(claim);}
                if s.request_tip()==0 {
                    if slot==0 && s.rider.speed()>4. {
                        s.input.turn=if (s.ticks/70).is_multiple_of(2) {0.64}else{-0.64};
                    }
                    if slot==4 {s.input.lean=((7.-s.rider.speed())*0.6).clamp(-1.,0.7);}
                    if slot==5 {s.input.lean=1.;}
                }else{
                    s.input.turn=0.;
                    s.input.lean=0.;
                }
                s.tick(false);
                if s.phase==Phase::Finish {break}
                assert_eq!(s.job.wallet.cash,120);
            }
            assert_eq!(s.phase,Phase::Finish,"slot {slot} claim {claim}");
            assert_eq!(s.request_tip(),tip,"slot {slot} claim {claim} {} falls {}",s.request_status(),s.falls);
            let settled=s.job.wallet;
            s.settle();
            assert_eq!(s.job.wallet,settled);
            assert_eq!(s.job.wallet.cash,if claim {25}else{175+tip},"slot {slot} claim {claim}");
            s.ready();
            assert_eq!(s.request_tip(),0);
        }
    }
}

#[test]
fn a_circle_a_bail_and_a_broken_speed_streak_do_not_earn_tips() {
    let mut s=Seat::new(GUIDE,0.);
    s.ready();s.begin();
    s.rider.vz=7.;
    for edge in [0.7,-0.7,0.7,0.7] {
        s.rider.edge=edge;
        for _ in 0..120 {s.clients();}
    }
    assert_eq!(s.request_tip(),0);
    s.job.slot=2;s.ready();s.begin();
    s.rider.grounded=false;
    s.air=80;s.clients();
    assert_eq!(s.request_tip(),0);
    s.phase=Phase::Down(144);
    s.rider.grounded=true;
    s.clients();
    s.phase=Phase::Riding;s.air=0;s.clients();
    assert_eq!(s.request_tip(),0);
    s.job.slot=4;s.ready();s.begin();
    for _ in 0..2 {
        s.rider.vz=7.;
        for _ in 0..479 {s.clients();}
        assert_eq!(s.request_tip(),0);
        s.rider.vz=0.;s.clients();
    }
}

#[test]
fn nearby_riders_follow_the_view_and_lose_contact_in_flight() {
    let mut resort=Resort::new(&Plain,3);
    let s=&mut resort.seats[0];
    s.job.rival=1;
    s.begin();
    s.camera_yaw=0.;
    s.rider.yaw=guns_core::math::PI;
    let mut peer=s.job.opponent.as_ref().unwrap().rider;
    peer.vz=20.;
    peer.y=s.rider.y;
    peer.z=s.rider.z;
    peer.x=s.rider.x+4.;
    let point=v3(peer.x,peer.y,peer.z);
    assert!(s.camera(1.78).project(1.78,point).unwrap().0>0.);
    let hear=|resort:&mut Resort,peer:Rider| {
        let other=resort.seats[0].job.opponent.as_mut().unwrap();
        other.rider=peer;
        other.impact=0.8;
        let mut h=guns_audio::Heard::default();
        resort.sound(1,&mut h);
        h
    };
    let right=hear(&mut resort,peer);
    assert!(right.nearby_board_r>3.*right.nearby_board_l && right.nearby_hit_r>0.4);
    assert_eq!(right.nearby_ski_r,0.);
    resort.seats[0].first_person=true;
    let left=hear(&mut resort,peer);
    assert!((left.nearby_board_l-right.nearby_board_r).abs()<0.001);
    peer.y+=18.;
    let far=hear(&mut resort,peer);
    assert!(far.nearby_board_l<left.nearby_board_l*0.5);
    peer.grounded=false;
    peer.wing=1.;
    let flying=hear(&mut resort,peer);
    assert!(flying.nearby_wing_l>0.);
    assert_eq!((flying.nearby_board_l,flying.nearby_hit_l,flying.snow_wing),(0.,0.,0.));
    peer.y+=40.;
    assert_eq!(hear(&mut resort,peer).nearby_wing_l,0.);
}

#[test]
fn guide_hears_the_party_and_board_race_has_separate_landings() {
    let mut resort=Resort::new(&Plain,3);
    let [guide,board]=&mut resort.seats;
    guide.gear=GUIDE;
    guide.ready();
    guide.begin();
    board.job.rival=1;
    board.begin();
    let mut contacts=0;
    let mut jumps=0;
    let mut last=false;
    for _ in 0..7200 {
        resort.tick(2);
        let mut h=guns_audio::Heard::default();
        resort.sound(2,&mut h);
        if h.nearby_ski_l>0.04 && h.nearby_ski_r>0.04 && h.nearby_board_l>0.04 {contacts+=1;}
        let other=resort.seats[1].job.opponent.as_ref().unwrap();
        let mut alone=guns_audio::Heard::default();
        resort.sound(1,&mut alone);
        assert_eq!(alone.nearby_board_l,0.);
        if !other.rider.grounded {assert_eq!(h.nearby_board_l,0.);}
        let impact=h.nearby_hit_l>alone.nearby_hit_l+0.05;
        if impact && !last {jumps+=1;}
        last=impact;
        if resort.seats[1].phase==Phase::Finish {break}
    }
    assert!(contacts>300 && jumps>=3,"{contacts} contact ticks and {jumps} impacts");
    for s in &mut resort.seats {s.ready();}
    let mut quiet=guns_audio::Heard::default();
    resort.sound(2,&mut quiet);
    assert_eq!((quiet.nearby_ski_l,quiet.nearby_board_l,quiet.nearby_hit_l),(0.,0.,0.));
}

#[test]
fn selecting_a_grip_does_not_jump_or_steal_a_flip() {
    for (device,pressed,keys_pressed) in [(Device::Keyboard,0,key::J),(Device::Pad,button::LB,0),
        (Device::Remote,button::DOWN,0),(Device::Touch,button::A,0)] {
        let mut s=Seat::new(1,0.);
        s.run=PARK;s.ready();s.begin();
        let change=DeviceInput{device:device as u32,pressed,keys_pressed,touch:[0.,-0.63],..Default::default()};
        s.read(change);
        assert!(!s.input.jump && matches!(s.line.grip,Grip::Front));
        s.read(change);
        assert!(!s.input.jump && matches!(s.line.grip,Grip::Back));
        for _ in 0..2000 {s.tick(false);if s.air>5 {break}}
        assert!(s.air>5);
        s.read(change);
        assert!(matches!(s.line.grip,Grip::Back));
        assert_eq!(s.flip,if device==Device::Remote {-1}else{0});
        assert_eq!(s.grab,device==Device::Touch);
    }
}

#[test]
fn long_grabs_need_one_unbroken_hold_and_never_chain_without_a_turn() {
    for gear in 0..2 {
        let mut s=Seat::new(gear,0.);
        s.run=PARK;s.ready();s.job.rival=1;s.begin();
        let mut count=0;
        for _ in 0..9000 {
            let change=s.rider.grounded && count<4 && s.line.card.iter().flatten().count()==count;
            if change {count+=1;}
            let hold=if count==4 {(1..=24).contains(&s.air) || (32..=60).contains(&s.air)}
                else {(1..=36).contains(&s.air)};
            s.read(DeviceInput{keys_pressed:if change {key::J}else{0},keys:if hold {key::SPACE}else{0},..Default::default()});
            s.tick(false);
            if s.phase==Phase::Finish {break}
        }
        assert_eq!(s.line.card.map(|e|e.unwrap().points),[150,150,100,0]);
        assert_eq!((s.points,s.chain,s.job.wallet.cash),(400,0,110));
        let names=s.line.card.map(|e|e.unwrap().trick.name(gear==1));
        assert_eq!(names,if gear==1 {["NOSE","TAIL","INDY","STRAIGHT AIR"]}else{["LEFT TIP","RIGHT TIP","DOUBLE","STRAIGHT AIR"]});
    }
}

#[test]
fn helmet_switch_is_local_to_each_pane_and_does_not_change_the_run() {
    let mut resort=Resort::new(&Plain,3);
    for s in &mut resort.seats {s.gear=0;s.run=PARK;s.ready();s.begin();}
    let [a,b]=&mut resort.seats;
    a.read(DeviceInput{keys_pressed:key::C,..Default::default()});
    assert!(a.first_person && !b.first_person);
    assert!(a.camera(0.89).fov_y>b.camera(0.89).fov_y);
    for _ in 0..480 {
        a.tick(false);b.tick(false);
    }
    assert_eq!(a.ticks,b.ticks);
    assert_eq!(a.job.wallet,b.job.wallet);
    b.read(DeviceInput{device:Device::Pad as u32,pressed:button::Y,..Default::default()});
    assert!(a.first_person && b.first_person);
    for size in [(390,844),(1366,768),(844,390)] {
        let [x,y,r,b]=resort.overlay(size,2).text_bounds();
        assert!(x>=0. && y>=0. && r<=size.0 as f32 && b<=size.1 as f32);
    }
}

#[test]
fn phone_camera_tap_preserves_the_ticket_and_right_corner_resets() {
    let mut w=Wheels::free_drive(&Plain,None);
    w.winter=Some(Box::new(Resort::new(&Plain,3)));
    w.winter.as_mut().unwrap().seats[0].begin();
    for (x,helmet,phase) in [(-0.7,true,Phase::Riding),(-0.7,false,Phase::Riding),(0.7,false,Phase::Ready)] {
        let mut party=[None;PLACES];
        party[0]=Some(DeviceInput{device:Device::Touch as u32,pressed:button::A,touch:[x,0.88],..Default::default()});
        assert!(w.read_snow(&party).is_empty());
        let seat=&w.winter.as_ref().unwrap().seats[0];
        assert_eq!((seat.first_person,seat.phase,seat.job.wallet.cash),(helmet,phase,105));
        assert!(!seat.input.jump);
    }
}

#[test]
fn public_laps_share_locals_without_entering_a_race_or_changing_the_fare() {
    let mut resort=Resort::new(&Plain,3);
    for s in &mut resort.seats {s.begin();}
    let mut heard=[false;2];
    for _ in 0..1600 {
        resort.tick(2);
        let [a,b]=&resort.seats;
        let mut riders=resort.traffic.nearby(a);
        assert!(std::ptr::eq(riders.next().unwrap(),resort.traffic.nearby(b).next().unwrap()));
        let mut h=guns_audio::Heard::default();
        resort.sound(1,&mut h);
        heard[0]|=h.nearby_ski_l>0.05 && h.nearby_ski_l>h.nearby_ski_r*1.35;
        heard[1]|=h.nearby_board_r>0.05 && h.nearby_board_r>h.nearby_board_l*1.35;
    }
    assert_eq!(heard,[true,true]);
    let [a,b]=&mut resort.seats;
    assert_eq!((a.job.wallet.cash,b.job.wallet.cash),(105,105));
    a.ready();a.job.rival=1;a.begin();
    let mut h=guns_audio::Heard::default();
    resort.sound(1,&mut h);
    assert_eq!((h.nearby_ski_l,h.nearby_ski_r),(0.,0.));
    resort.seats[1].ready();
    resort.tick(2);
    assert_eq!(resort.traffic.nearby(&resort.seats[0]).count(),0);
}

#[test]
fn a_judged_fall_slides_once_then_finishes_the_contest() {
    for gear in 0..2 {
        for storm in [false,true] {
            let mut resort=Resort::new(&Plain,3);
            resort.storm=storm;
            let s=&mut resort.seats[0];
            s.gear=gear;s.run=PARK;s.ready();s.job.rival=1;s.begin();
            for _ in 0..2400 {
                s.input.turn=if s.air>0 && s.air<31 {1.}else{0.};
                let old=s.ticks;
                s.tick(storm);
                if s.falls>0 {assert_eq!(s.ticks-old,145);break}
            }
            assert_eq!(s.phase,Phase::Down(144));
            assert!(s.on_runout());
            let hit=s.rider;
            let charged=s.ticks;
            let rival=s.job.opponent.as_ref().unwrap().ticks;
            let other=resort.seats[1].rider;
            for i in 0..144 {
                let s=&mut resort.seats[0];
                s.read(DeviceInput{keys_pressed:key::SPACE,keys:key::RIGHT,..Default::default()});
                s.tick(storm);
                assert!(s.rider.fallen && s.rider.grounded);
                assert_eq!(s.ticks,charged);
                assert!((s.rider.y-height(s.rider.x,s.rider.z)).abs()<1e-6);
                if i==93 {
                    let mut h=guns_audio::Heard::default();
                    resort.sound(1,&mut h);
                    assert!(h.snow_powder>0.1 && h.snow_landing<0.025);
                    assert_eq!((h.snow_board,h.snow_skis),(0.,0.));
                    assert!(h.nearby_board_r+h.nearby_ski_r>0.03);
                }
            }
            assert_eq!(resort.seats[1].rider,other);
            let s=&mut resort.seats[0];
            let end=s.rider;
            assert!(end.speed()<hit.speed() && end.z>hit.z+5.);
            assert_eq!(s.job.opponent.as_ref().unwrap().ticks,rival+144);
            s.tick(storm);
            assert_eq!(s.phase,Phase::Riding);
            assert_eq!((s.rider.x,s.rider.z),(end.x,end.z));
            assert!(s.rider.speed()>0. && s.rider.speed()<=8.00001 && !s.rider.fallen);
            assert_eq!((s.falls,s.air,s.points,s.chain,s.ticks),(1,0,0,0,charged));
            for _ in 0..10000 {
                s.grab=s.air>0;
                s.tick(storm);
                let peer=s.job.opponent.as_ref().unwrap();
                if peer.landed==210 && !storm {
                    let (a,b)=(&s.rider,&peer.rider);
                    assert!(v3(a.x-b.x,a.y-b.y,a.z-b.z).length()>=48.);
                }
                if s.phase==Phase::Finish && !s.awaiting_result() {break}
            }
            assert_eq!(s.phase,Phase::Finish);
            assert_eq!(s.line.card[0].unwrap().miss,park::Miss::Spin);
            assert_eq!(s.line.card.map(|e|e.unwrap().points),[0,100,100,100]);
            assert_eq!((s.falls,s.job.wallet.wins,s.job.wallet.cash),(1,1,110));
        }
    }
}

#[test]
fn recovery_never_skips_a_jump_or_the_finish() {
    let mut s=Seat::new(1,0.);
    s.run=PARK;s.ready();s.begin();
    for (lip,z,x) in [(0,hill::JUMPS[1]-8.,-205.),(3,ENDS[PARK]+1.,-205.),(0,hill::JUMPS[0]+25.,-180.)] {
        s.line.spill=Some(lip);
        s.rider.fallen=true;
        s.rider.z=z;s.rider.x=x;
        s.phase=Phase::Down(0);
        s.tick(false);
        assert_eq!([s.rider.x,s.rider.z],s.safe);
        assert!(s.line.spill.is_none() && !s.rider.fallen);
    }
}

#[test]
fn released_wing_meets_its_forecast_on_the_exact_tick() {
    for (storm,skyline) in [(false,false),(true,false),(false,true),(true,true)] {
        for turn in [-0.45,0.,0.45] {
            let mut s=Seat::new(2,0.);
            s.run=PARK;s.event.active=skyline;s.ready();s.begin();
            let r=&mut s.rider;
            r.x= -205.;r.z=2390.;r.y=height(r.x,r.z)+19.;
            r.vz=10.;r.vy= -2.6;r.grounded=false;r.wing=1.;
            s.flight.airborne=300;
            s.input.turn=turn;
            for _ in 0..30 {s.tick(storm);}
            s.input=Input::default();
            let mut forecast=None;
            // Ridge lift can extend either approach. Keep the same exact
            // timing and position requirements under both wind profiles.
            for _ in 0..1800 {
                s.tick(storm);
                if s.rider.grounded {break}
                if let Some(hit)=s.flight.predicted {
                    let touchdown=(hit.point,s.ticks+hit.ticks,hit.hard);
                    assert_eq!(*forecast.get_or_insert(touchdown),touchdown);
                }
            }
            assert!(s.rider.grounded && s.flight.predicted.is_none(),"storm {storm} event {skyline} turn {turn} {:?} {:?} {:?}",s.rider,s.phase,forecast);
            assert_eq!(forecast,Some((v3(s.rider.x,s.rider.y,s.rider.z),s.ticks,s.rider.fallen)));
        }
    }
}

#[test]
fn glide_updates_on_brake_release_weather_and_fold_in_each_pane() {
    let mut resort=Resort::new(&Plain,3);
    for (i,s) in resort.seats.iter_mut().enumerate() {
        s.gear=2;s.run=PARK;s.ready();s.begin();
        s.first_person=i==1;
        let r=&mut s.rider;
        r.x= -205.;r.z=2440.;r.y=height(r.x,r.z)+8.;
        r.vz=10.;r.vy= -2.6;r.grounded=false;r.wing=1.;
        s.flight.airborne=300;
        s.tick(false);
        let before=s.flight.predicted.unwrap();
        s.input.lean= -1.;
        for _ in 0..34 {s.tick(false);}
        s.input.lean=0.;
        s.tick(false);
        let released=s.flight.predicted.unwrap();
        assert_ne!(released.point,before.point);
        s.tick(true);
        // An updraft can put contact outside the five-second window.
        assert_ne!(s.flight.predicted,Some(released));
        for _ in 0..240 {
            if s.flight.predicted.is_some() {break}
            s.tick(true);
        }
        let revised=s.flight.predicted.unwrap();
        assert_ne!(revised.point,released.point);
        let mut ghost=s.rider;
        let mut sail=s.flight.sail;
        for dt in 1..=revised.ticks {
            assert!(!ghost.grounded);
            let section=s.air_at_tick(true).later(dt).section(&ghost,&sail);
            ghost.step(Input::default(),|x,z|Surface{wind:section.mean,..surface(x,z,true)});
            sail.advance(&ghost,section,(sail.pull-DT*5.).max(0.));
        }
        assert!(ghost.grounded);
        assert_eq!(revised.point,v3(ghost.x,ghost.y,ghost.z));
    }
    for size in [(390,844),(844,390),(1366,768),(1920,1080)] {
        for seats in 1..=2 {
            let [l,t,r,b]=resort.overlay(size,seats).bounds();
            assert!(l>=0. && t>=0. && r<=size.0 as f32 && b<=size.1 as f32,"{size:?} {l} {t} {r} {b}");
        }
    }
    resort.seats[0].input.jump=true;
    resort.tick(2);
    assert!(resort.seats[0].flight.predicted.is_none());
    assert!(resort.seats[1].flight.predicted.is_some());
}

#[test]
fn touchdown_warning_distinguishes_an_impact_from_a_clean_ring_hit() {
    let mut s=Seat::new(2,0.);
    s.run=PARK;s.ready();s.begin();
    let r=&mut s.rider;
    r.x= -205.;r.z=2475.;r.y=height(r.x,r.z)+0.2;
    r.vz=10.;r.vy= -19.;r.grounded=false;r.wing=1.;
    s.flight.airborne=300;
    s.tick(false);
    let hit=s.flight.predicted.unwrap();
    assert!(hit.in_ring() && hit.hard);
    assert!(s.flight.cue(&s.rider,PARK,"SPACE","DOWN").contains("FLARE NOW"));
    for _ in 0..hit.ticks {s.tick(false);}
    assert!(s.rider.fallen && s.flight.predicted.is_none());
}

#[test]
fn a_sliding_edge_chatters_only_while_in_contact() {
    let mut resort=Resort::new(&Plain,3);
    for (gear,s) in resort.seats.iter_mut().enumerate().take(2) {
        s.gear=gear;
        s.ready();
        s.begin();
    }
    let flat=|_,_|Surface::default();
    let sample=|resort:&mut Resort,side:f64,edge:f64,powder:f64,jump:bool| {
        for s in &mut resort.seats[..2] {
            let mut rider=Rider::new(SPORTS[s.gear],0.,0.,0.);
            rider.vx=side;
            rider.vz=(400.-side*side).sqrt();
            rider.edge=edge;
            rider.step(Input::default(),flat);
            if jump {rider.step(Input{jump:true,..Default::default()},flat);}
            s.snow_depth=powder;
            s.rider=rider;
        }
        let mut h=guns_audio::Heard::default();
        resort.sound(2,&mut h);
        [h.ski_skid,h.board_skid]
    };
    assert_eq!(sample(&mut resort,0.,0.5,0.,false),[0.;2]);
    assert_eq!(sample(&mut resort,0.1,0.5,0.,false),[0.;2]);
    assert!(sample(&mut resort,5.,0.,0.,false).iter().all(|v|*v>0.5));
    let slip=sample(&mut resort,1.,0.5,0.,false);
    let hard=sample(&mut resort,7.,0.5,0.,false);
    let reverse=sample(&mut resort,-7.,0.5,0.,false);
    let soft=sample(&mut resort,7.,0.5,1.,false);
    for i in 0..2 {
        assert!(slip[i]>0.1 && hard[i]>slip[i] && reverse[i]>0.6 && soft[i]<hard[i]*0.1);
    }
    assert_eq!(sample(&mut resort,7.,0.5,0.,true),[0.;2]);
    assert!(resort.seats[..2].iter().all(|s|!s.rider.grounded && s.rider.skid==0.));
}

#[test]
fn chase_keeps_the_tails_above_the_instruments_through_a_hairpin() {
    use guns_core::math::PI;
    for gear in [0,1] {
        let mut s=Seat::new(gear,0.);
        for (run,z) in [(0,1970.),(1,630.),(2,1720.),(PARK,1690.),(4,1110.)] {
            s.run=run;
            s.ready();
            s.begin();
            let x=line(run,z);
            let ground=surface(x,z,false);
            let p=v3(x,ground.height,z);
            let limit=if run==PARK {0.715}else{0.784};
            for speed in [0.,14.,28.] {
                for step in -36..=36 {
                    let yaw=step as f64*PI/36.;
                    let axis=V3::from_heading(yaw,0.);
                    let rise=axis.x*ground.dx+axis.z*ground.dz;
                    let nose=v3(axis.x,rise,axis.z).unit();
                    let side=v3(-ground.dx,1.,-ground.dz).cross(nose).unit();
                    s.rider=Rider::new(SPORTS[gear],x,p.y,z);
                    s.rider.yaw=yaw;
                    s.rider.edge=if step<0 {-0.9}else{0.9};
                    s.rider.vz=speed;
                    s.camera_yaw=yaw-s.rider.edge*0.22;
                    s.camera_pitch=s.pitch_target();
                    for aspect in [1.78,0.89,0.46] {
                        let cam=s.camera(aspect);
                        let half=if gear==0 {1.10}else{0.82};
                        for end in [-half,0.,half] {
                            for offset in [-0.19,0.19] {
                                let q=p+nose*end+side*offset;
                                let (u,v)=cam.project(aspect,q).unwrap();
                                let row=0.5-0.5*v;
                                assert!(row<limit && u.abs()<1.,"run {run} gear {gear} at {yaw} speed {speed} {u} {row}");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn skyline_summit_cable_park_and_town() {
    let mut s=Seat::new(2,0.);
    s.run=PARK;
    s.ready();
    s.read(DeviceInput{keys_pressed:key::DOWN,..Default::default()});
    assert!(s.event.active);
    s.begin();
    let mut deployed=false;
    let mut ski=false;
    for _ in 0..43000 {
        let z=s.rider.z;
        let open=z>=1812. && !deployed;
        let keys=if z<1080. {key::UP}else{0};
        s.read(DeviceInput{keys,keys_pressed:if open {key::SPACE}else{0},..Default::default()});
        deployed|=open;
        s.tick(false);
        if s.rider.grounded && (1270.0..1600.).contains(&z) {ski=true;}
        if s.phase!=Phase::Riding {break}
    }
    assert_eq!(s.phase,Phase::Finish);
    assert!(ski && s.event.relaunch && s.event.cable_metres>125. && s.event.hits>=5);
    assert!(s.flight.touchdown.is_some_and(|d|d<15.));
    assert!(s.event.landing>0 && s.event.applause>0.4);
    let cash=s.job.wallet.cash;
    s.settle();
    assert_eq!(cash,s.job.wallet.cash);
    s.read(DeviceInput{keys_pressed:key::SPACE,..Default::default()});
    assert_eq!(s.phase,Phase::Lift);
    s.read(DeviceInput{keys_pressed:key::SPACE,..Default::default()});
    assert!(s.event.active && s.event.best>0 && s.event.hits==0 && s.rider.z==skyline::START);
}

#[test]
fn skyline_wind_can_be_flown_against_and_sail_recovers() {
    let mut s=Seat::new(2,-1.6);
    s.run=PARK;s.event.active=true;s.ready();s.begin();
    let mut opened=false;
    let mut range=[0_f64;5];
    for _ in 0..36000 {
        let r=&s.rider;
        let aim=guns_core::math::atan2(-205.-r.x,35.);
        let yaw=guns_core::math::atan2(r.vx,r.vz);
        let turn=if s.event.riding {-0.08}else{((aim-yaw)*1.5).clamp(-1.,1.)};
        let jump=r.z>=1812. && !opened;
        opened|=jump;
        s.input=Input{turn,jump,lean:if r.z<1090. {1.}else{0.}};
        s.tick(true);
        for (peak,value) in range.iter_mut().zip(s.flight.sail.shape) {
            assert!(value.is_finite() && value.abs()<=1.);
            *peak=peak.max(value.abs());
        }
        if s.phase!=Phase::Riding {break}
    }
    assert_eq!(s.phase,Phase::Finish);
    assert_eq!(s.falls,0);
    assert!(range.iter().all(|v|*v>0.001));
    assert!(s.event.cable_metres>125. && s.event.hits>=6 && s.event.relaunch);
    assert!(s.flight.touchdown.is_some_and(|d|d<10.),"{:?}",s.flight.touchdown);
    assert_eq!(s.flight.sail.shape,[0.;5]);
}

#[test]
fn skyline_misses_do_not_pay_for_a_ring_or_repeated_cable() {
    let mut event=skyline::Event::default();
    let mut r=Rider::new(Sport::Wing,skyline::X,780.,319.9);
    let mut after=r;after.z+=0.2;
    event.cross(&r,&mut after,0,&Default::default());
    assert_eq!((event.next,event.hits),(1,0));
    r.grounded=false;r.wing=1.;r.vz=10.;
    r.z=skyline::ON-0.05;r.y=skyline::cable(skyline::ON);
    for x in [skyline::X+6.,skyline::X] {
        r.x=x;after=r;after.z+=0.1;
        event.cross(&r,&mut after,1,&Default::default());
        assert!(!event.riding);
    }
    assert_eq!(event.finish(None,0),0);
    assert_eq!(event.finish(Some(25.),0),0);
    assert_eq!(event.finish(Some(0.),1),900);
    assert_eq!(event.finish(Some(0.),0),1000);
}

#[test]
fn skyline_falls_consume_gates_and_summit_restart_clears_score() {
    let mut s=Seat::new(2,1.6);
    s.run=PARK;s.event.active=true;s.ready();s.begin();
    let mut r=s.rider;
    r.z=319.9;r.y=780.;r.wing=1.;
    let mut after=r;after.z=320.1;after.fallen=true;
    s.event.cross(&r,&mut after,10,&Default::default());
    assert_eq!((s.event.next,s.event.hits),(1,0));
    r.z=519.9;r.y=698.;r.x=skyline::X-14.;
    after=r;after.z=520.1;
    s.event.cross(&r,&mut after,20,&Default::default());
    assert_eq!((s.event.next,s.event.hits),(2,1));
    s.event.cable_metres=88.;
    s.respawn();
    assert_eq!((s.event.next,s.event.score()),(0,0));
    assert_eq!(s.rider.y,skyline::deck_height());
    assert_eq!(s.rider.yaw,0.);
}

#[test]
fn skyline_gusts_are_continuous_and_terrain_sensitive() {
    let mut strongest=0_f64;
    let mut change=0_f64;
    for z in (120..2475).step_by(25) {
        let z=f64::from(z);
        let x=skyline::X;
        let y=height(x,z)+9.;
        let at=|x,y,t|breeze::wind(x,y,z,t,true);
        let local=at(x,y,900);
        let near=at(x+0.1,y,901);
        let aloft=at(x,y+180.,900);
        let later=at(x,y,1500);
        assert_eq!(local,at(x,y,900));
        for i in 0..3 {
            assert!((local[i]-near[i]).abs()<0.1);
            change=change.max((later[i]-local[i]).abs());
        }
        strongest=strongest.max((aloft[1]-local[1]).abs());
    }
    assert!(strongest>0.25 && change>0.5);
}

#[test]
fn skyline_both_lanes_start_on_the_deck_and_finish_in_frame() {
    for offset in [-1.6,1.6] {
        let mut s=Seat::new(2,offset);
        s.run=PARK;s.event.active=true;s.ready();
        assert_eq!(s.rider.y,skyline::deck_height());
        assert_eq!(s.rider.x,skyline::X+offset);
        s.begin();
        let mut opened=false;
        for _ in 0..43000 {
            let z=s.rider.z;
            let jump=z>=1812. && !opened;
            opened|=jump;
            s.input=Input{turn:0.,lean:if z<1090. {1.}else{0.},jump};
            s.tick(false);
            if s.phase!=Phase::Riding {break}
        }
        assert_eq!(s.phase,Phase::Finish);
        assert!(s.event.cable_metres>125. && s.event.relaunch && s.event.landing>0,"lane {offset} {} {:?}",s.event.cable_metres,s.flight.touchdown);
        let cash=s.job.wallet.cash;
        for t in 0..640 {
            if t%20==0 {
                for aspect in [0.46,0.89,1.78] {
                    let cam=s.camera(aspect);
                    let r=&s.rider;
                    for y in [0.,0.95,1.92] {
                        let (u,v)=cam.project(aspect,v3(r.x,r.y+y,r.z)).unwrap();
                        assert!(u.abs()<0.8 && (0.26..0.705).contains(&(0.5-v*0.5)),"{offset} {t} {u} {v}");
                    }
                }
            }
            s.tick(false);
        }
        assert_eq!(s.job.wallet.cash,cash);
        assert_eq!(s.event.applause,0.);
        assert_eq!(s.event.celebration,600);
    }
}

#[test]
fn open_air_tracks_the_terrain_clock_and_the_pilots_heading() {
    for storm in [false,true] {
        let mut s=Seat::new(2,0.);
        s.run=PARK;s.ready();s.begin();
        let r=&mut s.rider;
        r.x= -205.;r.z=2440.;r.y=height(r.x,r.z)+5.;
        r.vz=10.;r.vy= -2.6;r.grounded=false;r.wing=1.;
        let expected=s.air_at_tick(storm).later(1).rider(&s.rider);
        s.tick(storm);
        assert_eq!(s.flight.wind,expected);
        assert_ne!(expected[1],0.);
        assert!(!s.flight.cue(&s.rider,PARK,"SPACE","DOWN").contains("FLARE"));
        assert!(s.flight.wind_label(0.).starts_with("HEAD"));
        assert!(s.flight.wind_label(std::f64::consts::PI).starts_with("TAIL"));
        assert_ne!(expected,s.air_at_tick(storm).later(600).rider(&s.rider));
        s.flight.airborne=300;
        s.tick(storm);
        let first=s.flight.predicted.unwrap();
        s.ticks+=300;
        s.tick(storm);
        let revised=s.flight.predicted.unwrap();
        assert_ne!(first.point,revised.point);
        for _ in 0..revised.ticks {s.tick(storm);}
        assert!(s.rider.grounded);
        assert_eq!(v3(s.rider.x,s.rider.y,s.rider.z),revised.point);
    }
}

#[test]
fn tuck_can_rescue_a_late_flip_but_cannot_save_an_impossible_one() {
    for gear in 0..=1 {
        for direction in [key::UP,key::DOWN] {
            for (left,hold,points) in [(92,false,0),(92,true,550),(56,true,0)] {
                let mut s=Seat::new(gear,0.);
                s.run=PARK;s.ready();s.begin();
                while s.air==0 || s.line.remaining>left {
                    s.tick(false);
                    assert!(s.ticks<2000);
                }
                assert_eq!(s.line.remaining,left);
                s.read(DeviceInput{device:Device::Keyboard as u32,keys_pressed:direction,..Default::default()});
                assert_eq!(s.release().1,park::Miss::Flip);
                assert_eq!(s.tuck_lands(0.),left==92);
                let mut opened=false;
                for tick in 0..left {
                    s.read(DeviceInput{keys:if hold {key::SPACE}else{0},..Default::default()});
                    let prediction=s.line.projected(s.flip_phase,s.air,hold);
                    if s.release().1==park::Miss::None {opened=true;}
                    assert_eq!(park::judge(0.,s.flip,prediction,false)==park::Miss::None,points>0);
                    s.tick(false);
                    assert_eq!(s.rider.grounded,tick+1==left);
                }
                assert_eq!(opened,points>0);
                assert_eq!(s.points,points);
                assert_eq!(s.falls,u32::from(points==0));
                assert_eq!(s.line.reach,0.);
            }
        }
    }
}

#[test]
fn double_requires_a_second_push_and_a_second_landing_rotation() {
    for gear in 0..=1 {
        for direction in [key::UP,key::DOWN] {
            let mut s=Seat::new(gear,0.);
            s.run=PARK;s.ready();s.begin();
            while s.air==0 {s.tick(false);assert!(s.ticks<2000);}
            let hold=DeviceInput{device:Device::Keyboard as u32,keys:key::SPACE,..Default::default()};
            let push=DeviceInput{keys_pressed:direction,..hold};
            s.read(push);
            for _ in 0..90 {s.tick(false);s.read(hold);}
            assert!(s.can_double());
            let angle=s.flip_angle();
            s.read(DeviceInput{keys_pressed:if direction==key::UP {key::DOWN}else{key::UP},..hold});
            assert!(s.can_double());
            assert!(s.tuck_lands(0.));
            s.read(push);
            assert_eq!(angle,s.flip_angle());
            assert_eq!(s.flip.abs(),2);
            while !s.rider.grounded {
                s.tick(false);
                if s.flip_phase>=park::FULL {s.read(push);}
                assert!(s.flip.abs()<=2 && s.ticks<2000);
            }
            assert_eq!((s.falls,s.points),(0,1000));
            assert!(s.last.name(gear==1).starts_with("DOUBLE "));
            assert_eq!(s.flip_angle(),0.);
        }
    }
}

#[test]
fn wing_sound_follows_the_air_and_controls_of_both_pilots() {
    let mut resort=Resort::new(&Plain,3);
    for (i,s) in resort.seats.iter_mut().take(2).enumerate() {
        s.gear=2;s.run=PARK;s.ready();s.begin();
        s.rider.grounded=false;
        s.rider.wing=1.;
        s.rider.vx=0.;s.rider.vy=0.;s.rider.vz=10.;
        s.flight.wind=[0.,0.,if i==0 {-3.}else{4.}];
        s.flight.toggle=if i==0 {-1.}else{1.};
        s.flight.sail.load[i]= -0.12;
    }
    let listen=|resort:&Resort,n|{
        let mut h=guns_audio::Heard::default();
        resort.sound(n,&mut h);
        [h.wing_flow,h.wing_brake_l,h.wing_brake_r,h.wing_luff_l,h.wing_luff_r]
    };
    let solo=listen(&resort,1);
    assert_eq!(solo,[0.5,0.78,0.,0.432,0.]);
    assert_eq!(listen(&resort,2),[0.5,0.78,0.78,0.432,0.432]);
    resort.seats.swap(0,1);
    assert_eq!(listen(&resort,2),[0.5,0.78,0.78,0.432,0.432]);
    assert!(listen(&resort,1)[0]<solo[0]*0.5);
    resort.seats[0].rider.wing=0.;
    assert_eq!(listen(&resort,1),[0.;5]);
    resort.seats[1].phase=Phase::Lift;
    assert_eq!(listen(&resort,2),[0.;5]);
}

#[test]
fn skyline_storm_sound_follows_reversal_flare_and_release() {
    use guns_audio::{Heard,Place,Wearing};
    let mut resort=Resort::new(&Plain,3);
    resort.storm=true;
    let s=&mut resort.seats[0];
    s.gear=2;
    s.run=PARK;s.event.active=true;s.ready();s.begin();
    let mut frames=Vec::new();
    for tick in 0..1200 {
        resort.seats[0].input=Input{
            turn:match tick {300..390=>1.,390..480=>-1.,_=>0.},
            lean:if (552..744).contains(&tick) {-1.}else{0.},
            jump:false,
        };
        resort.tick(1);
        if tick%2!=0 {continue}
        let mut h=Heard{clock:tick as f32/120.,outside:1.,playing:1.,alive:1.,stopped:1.,
            volume:((1200-tick) as f32/60.).min(1.),..Default::default()};
        h.set_place(Place::CarPark);
        h.wear(Wearing::Nothing);
        resort.sound(1,&mut h);
        frames.push(h);
    }
    let sample=|n:usize|[frames[n].wing_brake_l,frames[n].wing_brake_r];
    assert_eq!(sample(120),[0.;2]);
    assert!(sample(182)[1]>0.65 && sample(182)[0]==0.);
    assert!(sample(230)[0]>0.65 && sample(230)[1]==0.);
    assert!(sample(364)[0]>0.75 && sample(364)[0]==sample(364)[1]);
    assert_eq!(sample(400),[0.;2]);
    assert!(frames.iter().any(|h|(h.wing_luff_l-h.wing_luff_r).abs()>0.02));
    // Feed this 60 Hz flight into the same offline renderer as a cockpit capture.
    if let Some(path)=std::env::var_os("GUNS_WING_HEARD") {
        let bytes:Vec<u8>=frames.iter().flat_map(|h|h.to_array()).flat_map(f32::to_le_bytes).collect();
        std::fs::write(path,bytes).unwrap();
    }
}

#[test]
fn moving_geometry_matches_unculled_views_and_shadows() {
    use guns_core::{Quat,math::PI};
    let mut resort=Resort::new(&Plain,3);
    resort.seats[1]=Seat::new(0,1.6);
    for s in &mut resort.seats {s.begin();}
    let mut reduced=Mesh::default();
    let mut sent=[0usize;2];
    let sun=v3(-0.844,0.435,0.314);
    let right=V3::UP.cross(sun).unit();
    let up=sun.cross(right);
    for k in 0..6 {
        resort.storm=k%2==1;
        if k==4 {
            resort.seats[0].ride_lift(0.35);
            resort.seats[1].ride_lift(0.62);
        }
        for _ in 0..180 {resort.tick(2);}
        for i in 0..2 {
            for (aspect,yaw) in [(0.46,0.),(1.78,0.),(0.88,PI),(2.4,PI*0.5)] {
                let mut camera=resort.seats[i].camera(aspect);
                if yaw!=0. {camera.att=Quat::from_heading_pitch_bank(yaw,-0.23,0.26);}
                let mut full=Mesh::default();
                reduced.begin_view(&camera,aspect);
                let finish=resort.moving(&mut full,camera,aspect,i,2);
                assert_eq!(finish,resort.moving(&mut reduced,camera,aspect,i,2));
                let matrix=camera.view_proj(aspect);
                for (stream,(a,b)) in full.streams().into_iter().zip(reduced.streams()).enumerate() {
                    sent[0]+=a.len();
                    sent[1]+=b.len();
                    assert!(b.len()<=a.len());
                    // Independently project every triangle. A primitive is
                    // invisible only if all corners fail the same clip plane.
                    let visible=|tri:&&[[[f32;3];3];3]| {
                        let mut view=0b11111;
                        let mut shadow=0b111111;
                        for [p,_,_] in *tri {
                            let d=v3(p[0].into(),p[1].into(),p[2].into())-camera.eye;
                            let clip=|j:usize|d.x*matrix[0][j] as f64+d.y*matrix[1][j] as f64+d.z*matrix[2][j] as f64;
                            let (x,y,w)=(clip(0),clip(1),clip(3));
                            let mask=|v:&[f64]|v.iter().fold(0,|bits,&a|(bits<<1)|i32::from(a<0.));
                            view&=mask(&[w+x,w-x,w+y,w-y,w]);
                            let (x,y,z)=(d.dot(right),d.dot(up),d.dot(sun));
                            shadow&=mask(&[16.1+x,16.1-x,16.1+y,16.1-y,64.+z,64.-z]);
                        }
                        view==0 || (stream==0 && shadow==0)
                    };

                    assert!(a.len().is_multiple_of(3));
                    assert!(b.len().is_multiple_of(3));
                    assert!(a.as_chunks::<3>().0.iter().filter(visible).eq(b.as_chunks::<3>().0.iter().filter(visible)),
                        "missing triangle in pane {i} sample {k} aspect {aspect} yaw {yaw} stream {stream}");
                }
            }
        }
    }
    println!("48 resort views: {} source vertices, {} submitted",sent[0],sent[1]);
    assert!(sent[1]*10<sent[0]*9);
}

#[test]
fn skyline_soft_rims_yield_once_and_wide_misses_never_pull_you_in() {
    let [z,_,y,radius]=skyline::GATES[0];
    for side in [-1.,1.] {
        for (off,score,clip) in [(0.,1,false),(radius-1.6,0,true),(radius+0.3,0,true),(radius+6.,0,false)] {
            let mut e=skyline::Event::default();
            let mut r=Rider::new(Sport::Wing,skyline::X+off*side,y-1.,z-0.04);
            r.grounded=false;r.wing=1.;r.vz=12.;
            let before=r;
            r.z=z+0.06;
            e.cross(&before,&mut r,70,&Default::default());
            assert_eq!((e.next,e.hits,e.brush.is_some()),(1,score,clip));
            if !clip {
                assert_eq!((r.vx,r.vz,e.pulse(70)),(0.,12.,0.));
                continue
            }
            let hit=e.brush.unwrap();
            if off<radius {
                assert!(hit.cloth && hit.side*side>0.8 && side*r.vx<0.);
                assert!(e.cue(&r,75,"SPACE").contains("WINGTIP"));
            }else{
                assert!(!hit.cloth && hit.side*side<0. && side*r.vx>0.);
            }
            assert!(r.vz<12. && r.vz>10. && !r.fallen && r.wing==1.);
            let speed=(r.vx,r.vz);
            e.cross(&before,&mut r,71,&Default::default());
            assert_eq!(speed,(r.vx,r.vz));
            assert_eq!((e.next,e.hits),(1,0));
            assert!(e.pulse(70)>e.pulse(80) && e.pulse(94)==0.);
            assert_eq!(e.brace(70),[0.;2]);
            assert!(e.brace(82)[1]>0.5 && e.brace(82)[0]*hit.side>0.);
            assert_eq!(e.brace(152),[0.;2]);
            e.reset();
            assert!(e.brush.is_none() && e.last.is_none());
        }
    }
}

#[test]
fn skyline_pole_hits_keep_the_skis_down_and_can_be_steered_out_of() {
    let [z,dx,_,radius]=skyline::GATES[4];
    for side in [-1.,1.] {
        let mut e=skyline::Event::default();
        e.next=4;
        let x=skyline::X+dx+side*(radius-0.05);
        let mut r=Rider::new(Sport::Wing,x,height(x,z),z-0.08);
        r.vz=19.;
        let before=r;
        r.z=z+0.08;
        e.cross(&before,&mut r,10,&Default::default());
        assert!(e.brush.is_some() && e.cue(&r,15,"SPACE").contains("POLE"));
        assert_eq!((e.next,e.hits),(5,0));
        assert!(r.vx*side<0. && r.vz<19. && r.grounded && !r.fallen);
        let grade=surface(x,r.z,false);
        assert_eq!(r.vy,grade.dx*r.vx+grade.dz*r.vz);
        for _ in 0..36 {
            r.step(Input{turn:-side*0.6,..Default::default()},|x,z|surface(x,z,false));
        }
        assert!(r.x*side<x*side && r.grounded && !r.fallen && r.wing==0.);
    }
}

#[test]
fn skyline_tip_load_sound_and_feedback_are_local_to_the_pilot() {
    let mut resort=Resort::new(&Plain,3);
    let [z,_,y,radius]=skyline::GATES[0];
    for (i,s) in resort.seats.iter_mut().enumerate() {
        s.gear=2;s.run=PARK;s.event.active=true;s.ready();s.begin();
        let r=&mut s.rider;
        r.x=skyline::X+if i==0 {radius-1.6}else{0.};
        r.z=z-0.025;r.y=y-1.;r.wing=1.;r.vz=12.;
        s.tick(false);
    }
    let mut h=guns_audio::Heard::default();
    resort.sound(1,&mut h);
    assert!(h.wing_luff_r>0.45 && h.wing_luff_r>h.wing_luff_l && h.snow_landing>0.25);
    assert!(resort.feedback(0)[1]>0.5 && resort.feedback(1)[1]==0.);
    assert_eq!(resort.seats[1].event.hits,1);
    let s=&mut resort.seats[0];
    assert!(s.flight.sail.load[1]<s.flight.sail.load[0]);
    let mut down=0.;
    for i in 0..150 {
        s.tick(false);
        if i==5 {down=s.flight.sail.load[1];}
    }
    assert!(down< -0.025 && s.flight.sail.load[1]>down);
    assert!(s.event.pulse(s.ticks)==0. && s.event.brace(s.ticks)==[0.;2]);
}


#[test]
fn skyline_a_small_correction_clears_the_wingtip_from_either_lane() {
    for offset in [-1.6,1.6] {
        for correct in [false,true] {
            let mut s=Seat::new(2,offset);
            s.run=PARK;s.event.active=true;s.ready();s.begin();
            for _ in 0..11000 {
                let r=&s.rider;
                let turn=if correct {
                    let aim_x=skyline::X+skyline::GATES[s.event.next][1]*0.17;
                    let aim=guns_core::math::atan2(aim_x-r.x,35.);
                    ((aim-guns_core::math::atan2(r.vx,r.vz))*1.5).clamp(-1.,1.)
                }else{0.};
                s.input=Input{turn,lean:1.,jump:false};
                s.tick(false);
                if s.event.next==4 {break}
            }
            assert_eq!(s.event.next,4);
            if correct {
                assert_eq!(s.event.hits,4);
                assert!(s.event.brush.is_none());
            }else{
                assert_eq!(s.event.hits,3);
                let b=s.event.brush.unwrap();
                assert!(b.cloth && b.side*offset>0. && b.force>0.5);
            }
        }
    }
}

#[test]
fn skyline_banked_crown_contact_does_not_fold_a_tip_or_steer_the_pilot() {
    let [z,_,y,rad]=skyline::GATES[0];
    for bank in [-0.65,0.65] {
        let mut r=Rider::new(Sport::Wing,skyline::X,y,z-0.05);
        r.grounded=false;r.wing=1.;r.edge=bank;r.vz=12.;
        let crown=breeze::arch(&r,&Default::default())[0];
        r.x+=skyline::X-crown.x;
        // Centre the crown on the tube. In a bank the high tip can
        // also clip, so keep the centre contact first on equal depth.
        r.y+=y+rad+skyline::RIM*0.5-crown.y;
        let before=r;
        r.z=z+0.05;
        let hit=skyline::strike(0,&before,&r,1,&Default::default()).unwrap();
        assert!(hit.cloth && hit.side==0. && hit.normal[1]>0.99 && hit.outward>0.);
        hit.deflect(&mut r);
        assert_eq!(r.vx,0.);
        assert!(r.vz<12.);
    }
}

#[test]
fn skyline_early_pop_needs_a_fresh_pull_and_banks_only_contact() {
    for (delay,wait) in [(0,0),(8,2),(16,10),(24,25)] {
        let mut s=Seat::new(2,-1.6);
        s.run=PARK;s.event.active=true;s.ready();s.begin();
        for n in 0..13400 {
            let r=s.rider;
            s.read(DeviceInput{keys:if n>=delay {key::UP}else{0},..Default::default()});
            s.tick(false);
            if s.event.riding {
                assert!((s.rider.x-r.x).abs()<0.09 && (s.rider.y-r.y).abs()<0.09);
                break
            }
        }
        assert!(s.event.riding,"delay {delay}, z {}",s.rider.z);
        s.read(DeviceInput::default());
        for _ in 0..wait {s.tick(false);}
        let distance=s.event.cable_metres;
        let wing=s.rider.wing;
        assert!(wing>0.5 && !s.rider.canopy_requested());
        let press=DeviceInput{keys_pressed:key::SPACE,..Default::default()};
        s.read(press);s.tick(false);
        assert!(!s.event.riding && !s.rider.grounded && s.event.tow.pulse>0.5);
        for _ in 0..8 {
            s.tick(false);
            assert!(!s.rider.canopy_requested() && s.rider.wing<wing);
        }
        let low=s.rider.wing;
        s.read(press);s.tick(false);
        assert!(s.rider.canopy_requested() && s.rider.wing>low);
        assert_eq!(distance,s.event.cable_metres);
    }
}

#[test]
fn skyline_tower_load_is_local_and_the_camera_eases_out() {
    let mut resort=Resort::new(&Plain,3);
    let s=&mut resort.seats[0];
    s.gear=2;s.run=PARK;s.event.active=true;s.ready();s.begin();
    s.read(DeviceInput{keys:key::UP,..Default::default()});
    let mut pulses=vec![];
    let mut on=0;
    let mut previous=0.;
    for n in 0..14000 {
        let s=&mut resort.seats[0];
        let last=s.camera(1.78);
        s.tick(false);
        if s.rider.z<skyline::ON {continue}
        if s.event.riding {
            if on==0 {on=n;s.read(DeviceInput::default());}
            if s.event.tow.pulse>previous {
                pulses.push((s.rider.z,n-on));
                let mut heard=guns_audio::Heard::default();
                resort.sound(1,&mut heard);
                assert!(heard.snow_grind>0.25 && heard.snow_landing>0.32);
                assert!(resort.feedback(0)[1]>0.65 && resort.feedback(1)[1]==0.);
            }
        }else if s.rider.z>skyline::OFF+16. {break}
        let s=&resort.seats[0];
        let next=s.camera(1.78);
        previous=s.event.tow.pulse;
        let turn=(last.att.forward()-next.att.forward()).length();
        assert!(turn<0.022 && (last.eye-next.eye).length()<0.4,"z {} turn {turn} move {}",s.rider.z,(last.eye-next.eye).length());
    }
    assert_eq!(pulses.len(),2,"{pulses:?}");
    assert!((pulses[0].0-skyline::ON).abs()<0.2 && (pulses[1].0-1155.).abs()<0.2);
    assert_eq!(resort.seats[0].flight.tow_view,0.);
}

#[test]
fn skyline_dual_tow_separates_the_ski_lines_and_releases_one_rider() {
    let mut resort=Resort::new(&Plain,3);
    for s in &mut resort.seats {
        for pressed in [button::RIGHT,button::DOWN,button::A] {
            s.read(DeviceInput{device:Device::Pad as u32,pressed,..Default::default()});
        }
        s.read(DeviceInput{left:[0.,1.],..Default::default()});
        assert!(s.event.active);
    }
    for _ in 0..13200 {
        resort.tick(2);
        if resort.seats.iter().all(|s|s.event.cable_metres>24.) {break}
    }
    let [a,b]=&mut resort.seats;
    assert!(a.event.riding && b.event.riding);
    assert!((b.rider.x-a.rider.x-tow::SECOND).abs()<0.12);
    for s in [&*a,&*b] {
        let r=s.rider;
        assert_eq!(s.event.tow.point(r.z),v3(r.x,r.y,r.z));
        let cam=s.camera(0.89);
        for y in [0.,1.8] {
            let (u,v)=cam.project(0.89,v3(r.x,r.y+y,r.z)).unwrap();
            assert!(u.abs()<0.75 && v.abs()<0.62);
        }
    }
    let distance=a.event.cable_metres;
    a.read(DeviceInput{pressed:button::A,..Default::default()});
    b.read(DeviceInput::default());
    for _ in 0..120 {resort.tick(2);}
    let [a,b]=&resort.seats;
    assert!(!a.event.riding && b.event.riding);
    assert_eq!(a.event.cable_metres,distance);
    assert!(b.event.cable_metres>distance+10.);
    assert_eq!(a.flight.tow_view,0.);
    assert_eq!(b.flight.tow_view,1.);
}

#[test]
fn skyline_short_correction_recovers_but_a_held_brake_refuses_the_line() {
    for brake in [false,true] {
        let mut s=Seat::new(2,-1.6);
        s.run=PARK;s.event.active=true;s.ready();s.begin();
        let mut corrected=false;
        let mut resumed=false;
        for _ in 0..13400 {
            let close=s.rider.z>=skyline::ON-5.;
            let steer=close && !corrected && !brake;
            s.input=Input{turn:if steer {1.}else{0.},jump:false,lean:if close && brake {-1.}else{1.}};
            s.tick(false);
            if s.rider.z>=skyline::ON {break}
            if close && (!corrected || brake) {
                assert_eq!((s.event.tow.reach,s.event.tow.entry),(0.,0.));
                corrected=true;
            }else if corrected && s.event.tow.reach>0. {resumed=true;}
        }
        assert!(corrected && s.rider.z>=skyline::ON);
        assert_eq!(resumed,!brake);
        assert_eq!(s.event.riding,!brake);
        if !brake {
            assert!(s.rider.grounded && s.air==0 && s.event.cable_metres>0.);
            for _ in 0..20 {s.tick(false);}
            let loaded=s.event.tow.bend;
            s.input.jump=true;
            for _ in 0..12 {s.tick(false);}
            assert!(loaded>0. && s.event.tow.bend<loaded*0.4);
        }
    }
}

#[test]
fn the_pad_tracks_each_seats_snow_load_without_masking_impact() {
    let mut resort=Resort::new(&Plain,3);
    for (i,s) in resort.seats.iter_mut().enumerate() {
        *s=Seat::new(i,0.);
        s.phase=Phase::Riding;
        s.rider.vz=21.;
        s.rider.edge=0.8;
        s.rider.normal_g=if i==0 {0.12}else{1.7};
    }
    let [pace,light]=resort.feedback(0);
    let [same,heavy]=resort.feedback(1);
    assert_eq!(pace,same);
    assert!(heavy>2.*light && heavy<=1.);
    resort.seats[0].impact=0.93;
    assert_eq!(resort.feedback(0)[1],0.93);
    resort.seats[0].rider.grounded=false;
    assert_eq!(resort.feedback(0)[1],0.);
    assert_eq!(resort.feedback(1)[1],heavy);
}
