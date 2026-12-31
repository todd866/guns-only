//! Drive from the ticket desk with ordinary inputs. A fall charges one
//! recovery, even if its slide crosses a gate or the player bails out.
use super::*;

fn catch(gear:usize,offset:f64,right:bool,storm:bool,race:bool)->Seat {
    let mut s=Seat::new(gear,offset);
    s.job.rival=usize::from(race);
    s.begin();
    for k in 0..670 {
        let turn=if right {key::RIGHT}else{key::LEFT};
        s.read(DeviceInput{keys:if k<480 {key::UP}else if (485..515).contains(&k) {turn}else{0},
            keys_pressed:if k==480 {key::SPACE}else{0},..Default::default()});
        let before=s.ticks;
        s.tick(storm);
        if s.falls!=0 {
            assert_eq!(s.ticks,before+145);
            assert_eq!(s.phase,Phase::Down(144));
            assert!(s.open_slide && s.on_runout());
            assert_eq!(s.line.miss,park::Miss::Spin);
            return s
        }
    }
    panic!("did not fall on gear {gear}, storm {storm}")
}

#[test]
fn the_low_hand_follows_the_caught_edge_and_the_rider_can_jump_again() {
    for gear in 0..2 {
        for storm in [false,true] {
            let mut side=0.;
            for right in [true,false] {
                let mut s=catch(gear,if storm {1.6}else{-1.6},right,storm,false);
                let hand=s.line.catch.side;
                assert_eq!(hand.abs(),1.);
                if !right {assert_eq!(hand,-side);}
                side=hand;
                let contact=s.rider;
                let ticket=s.job.wallet.cash;
                let time=s.ticks;
                for n in (0..144).rev() {
                    s.read(DeviceInput{keys:key::SPACE|key::LEFT,..Default::default()});
                    let last=s.rider;
                    s.tick(storm);
                    assert_eq!(s.phase,Phase::Down(n));
                    let r=&s.rider;
                    assert!(r.z>=last.z && r.z-last.z<0.20 && r.fallen && r.grounded);
                    assert!((r.y-height(r.x,r.z)).abs()<1e-6);
                    assert_eq!((s.falls,s.points,s.ticks,s.line.catch.side),(1,0,time,hand));
                }
                let end=s.rider;
                assert!(end.z>contact.z+3. && end.speed()<contact.speed() && end.speed()>0.);
                s.tick(storm);
                let r=s.rider;
                assert_eq!(s.phase,Phase::Riding);
                assert_eq!((r.x,r.y,r.z,r.yaw),(end.x,end.y,end.z,end.yaw));
                assert!(!r.fallen && !s.open_slide && (r.speed()-end.speed()).abs()<1e-6);
                assert_eq!((s.spin,s.rate,s.air,s.ticks,s.job.wallet.cash),(0.,0.,0,time,ticket));
                for k in 0..3000 {
                    s.read(DeviceInput{keys:if k>110 {key::UP}else{0},
                        keys_pressed:if k==22 {key::SPACE}else{0},..Default::default()});
                    s.tick(storm);
                    if k==28 {assert!(s.air>0 && !s.rider.grounded);}
                    if k==110 {assert!(s.rider.grounded && s.air==0);}
                    if s.phase==Phase::Finish {break}
                }
                assert_eq!((s.phase,s.falls,s.next),(Phase::Finish,1,3));
                assert_eq!(s.job.wallet.cash,ticket);
                for _ in 0..360 {
                    s.tick(storm);
                    let r=&s.rider;
                    // Leave space for both the skier and the tripod.
                    for aspect in [0.46,1.78] {
                        let eye=s.camera(aspect).eye;
                        for (x,z) in [(eye.x,eye.z),(r.x,r.z)] {
                            for dx in [-5.,5.] {
                                assert!(hill::christmas_runout(x+dx,z),"{gear} {storm} {x} {z}");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn even_a_centred_gate_passed_on_your_side_is_one_miss() {
    let mut s=Seat::new(0,0.);
    s.begin();
    let [x,z]=gate(s.run,0);
    s.rider=Rider::new(Sport::Ski,x,height(x,z-2.),z-2.);
    s.rider.fallen=true;s.rider.vz=12.;
    s.phase=Phase::Down(144);s.open_slide=true;s.ticks=862;
    for _ in 0..144 {s.tick(false);}
    assert!(s.rider.z>z && s.on_runout());
    assert!(s.job.splits.is_empty());
    s.tick(false);
    assert_eq!((s.gates,s.next,s.stroke.gate),(0,1,Some((862,false))));
    assert_eq!(s.job.splits,[862+120*traverse::MISS_SECONDS]);
    s.tick(false);
    assert_eq!((s.next,s.job.splits.len()),(1,1));
}

#[test]
fn shortcuts_cannot_skip_a_race_penalty_or_make_a_new_checkpoint() {
    let mut s=catch(1,-1.6,true,false,false);
    let reset=DeviceInput{keys_pressed:key::SPACE,..Default::default()};
    let old=s.safe;
    s.read(reset);
    assert_eq!(s.phase,Phase::Riding);
    assert_eq!([s.rider.x,s.rider.z],old);
    assert!(!s.open_slide && !s.rider.fallen);
    let mut paid=catch(0,-1.6,true,false,true);
    let rival=paid.job.opponent.as_ref().unwrap().ticks;
    for _ in 0..144 {paid.read(reset);paid.tick(false);}
    assert_eq!(paid.phase,Phase::Down(0));
    assert_eq!(paid.job.opponent.as_ref().unwrap().ticks,rival+144);
    paid.tick(false);
    assert_eq!((paid.phase,paid.falls),(Phase::Riding,1));
    assert!(paid.rider.z>old[1]+25.);
}

#[test]
fn crossing_the_finish_or_leaving_the_trail_rolls_the_slide_back() {
    for (z,offset) in [(ENDS[0]-4.05,0.),(RUNS[0].2+40.,49.)] {
        let mut s=catch(1,-1.6,true,false,false);
        let x=line(0,z)+offset;
        s.rider.x=x;s.rider.z=z;s.rider.y=height(x,z);
        s.rider.vz=16.;
        let old=s.safe;
        for _ in 0..145 {s.tick(false);}
        assert_eq!(s.phase,Phase::Riding);
        assert_eq!([s.rider.x,s.rider.z],old);
        assert_eq!((s.next,s.gates,s.job.splits.len()),(0,0,0));
        assert!(s.stop.is_none());
    }
    let mut s=catch(0,-1.6,true,false,false);
    for gear in [2,GUIDE,CAT,PILOT] {s.gear=gear;assert!(!s.open_landing());}
    s.gear=0;s.boxes.active=true;assert!(!s.open_landing());
    s.boxes.active=false;s.event.active=true;assert!(!s.open_landing());
    s.event.active=false;s.run=PARK;assert!(!s.open_landing());
}

#[test]
fn the_charter_link_packs_skis_and_a_free_run_for_each_pilot() {
    let mut world=Resort::new(&crate::land::Plain,3);
    world.select_charter();
    for s in &mut world.seats {
        assert_eq!((s.run,s.gear,s.phase),(PARK,PILOT,Phase::Ready));
        let cash=s.job.wallet.cash;
        let action=DeviceInput{keys_pressed:key::SPACE,..Default::default()};
        s.read(action);
        for _ in 0..6000 {
            if s.motor.flight>=motor::FINAL {
                let keys=if s.motor.landing.manual {0}else{key::UP};
                s.read(DeviceInput{keys,..Default::default()});
            }
            s.tick(false);
            if s.phase==Phase::Finish {break}
        }
        assert_eq!(s.phase,Phase::Finish);
        assert_eq!((s.job.wallet.cash,s.job.wallet.passes),(cash+80,1));
        s.read(action);
        assert_eq!((s.phase,s.rider.sport),(Phase::Ready,Sport::Ski));
        s.read(action);
        assert_eq!(s.phase,Phase::Riding);
        assert_eq!((s.job.wallet.cash,s.job.wallet.passes),(cash+80,0));
    }
}

#[test]
fn a_second_player_can_bail_out_without_restarting_the_other_rider() {
    let mut world=Resort::new(&crate::land::Plain,3);
    world.seats=[catch(1,-1.6,true,false,false),catch(0,1.6,false,false,false)];
    let checkpoint=world.seats[1].safe;
    let impact=world.feedback(0);
    assert_eq!(impact[1],0.94);
    for _ in 0..64 {world.tick(2);}
    world.seats[1].read(DeviceInput{device:Device::Pad as u32,pressed:button::A,..Default::default()});
    let p=&world.seats[1];
    assert_eq!([p.rider.x,p.rider.z],checkpoint);
    assert_eq!(world.feedback(1),[0.,0.]);
    let scrape=world.feedback(0);
    assert!(scrape[1]>0. && scrape[1]<impact[1]);
    let mut h=guns_audio::Heard::default();
    world.sound(2,&mut h);
    assert!(h.snow_powder>0.03 && h.snow_landing<0.1);
    assert_eq!((h.snow_board,h.snow_skis),(0.,0.));
    for _ in 64..145 {world.tick(2);}
    let mut h=guns_audio::Heard::default();
    world.sound(1,&mut h);
    assert!(h.snow_board>0. && h.snow_landing==0.);
    assert_eq!(world.seats[0].phase,Phase::Riding);
    assert!(world.seats[0].rider.z>checkpoint[1]+25.);
}
