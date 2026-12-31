//! The wave can be replayed, but a result and its payout happen only once.
use super::*;

fn result_seat()->Seat {
    let mut s=Seat::new(2,0.);
    s.run=PARK;
    s.event.active=true;
    s.ready();
    s.begin();
    s.phase=Phase::Finish;
    s.points=s.event.finish(Some(0.),0);
    s
}

fn gestures()->[(DeviceInput,DeviceInput);4] {
    let input=|device:Device,keys_pressed,pressed,touch|DeviceInput{
        device:device as u32,keys_pressed,pressed,touch,..Default::default()
    };
    [
        (input(Device::Keyboard,key::J,0,[0.;2]),input(Device::Keyboard,key::SPACE,0,[0.;2])),
        (input(Device::Pad,0,button::LB,[0.;2]),input(Device::Pad,0,button::A,[0.;2])),
        (input(Device::Remote,0,button::UP,[0.;2]),input(Device::Remote,0,button::CLICK,[0.;2])),
        (input(Device::Touch,0,button::A,[0.25,0.62]),input(Device::Touch,0,button::A,[0.,-0.68])),
    ]
}

#[test]
fn skyline_result_wave_accepts_every_player_control_once() {
    for (wave,lift) in gestures() {
        for elapsed in [0,37,211,599,880] {
            let mut s=result_seat();
            for _ in 0..elapsed {s.tick(false);}
            let result=|s:&Seat|(s.points,s.ticks,s.job.wallet.cash,s.event.best);
            let before=result(&s);
            let applause=s.event.applause;
            s.read(wave);
            assert_eq!(s.event.wave,1);
            assert_eq!(s.event.applause,applause);
            for _ in 0..93 {s.tick(false);}
            s.read(wave);
            assert_eq!(s.event.wave,94);
            assert_eq!(s.phase,Phase::Finish);
            assert_eq!(result(&s),before);
            s.read(lift);
            assert_eq!(s.phase,Phase::Lift);
            assert_eq!(s.job.wallet.cash,before.2);
            s.read(lift);
            assert_eq!(s.phase,Phase::Ready);
            assert_eq!(s.event.wave,0);
            assert_eq!(s.job.wallet.cash,before.2);
        }
    }
}

#[test]
fn the_wave_belongs_only_to_the_skyline_result() {
    for (wave,_) in gestures() {
        let mut s=result_seat();
        s.ready();
        s.begin();
        s.read(wave);
        assert_eq!(s.event.wave,0);
        s.event.active=false;
        s.phase=Phase::Finish;
        s.read(wave);
        assert_eq!(s.event.wave,0);
    }
}

#[test]
fn the_reply_follows_the_hand_and_settles_without_restarting_the_clock() {
    let mut s=result_seat();
    for _ in 0..800 {s.tick(false);}
    assert_eq!(s.event.applause,0.);
    for _ in 0..2 {
        s.read(gestures()[0].0);
        for t in 1..=395 {
            assert_eq!(s.event.wave,t);
            assert_eq!(s.event.celebration,600);
            let [look,arm,_]=s.event.wave_motion(-1.);
            if t==24 {assert!(look<arm && arm<0.);}
            if !(35..346).contains(&t) {assert_eq!(s.event.response(),0.);}
            if t==84 {assert_eq!(s.event.response(),0.52);}
            s.tick(false);
        }
        assert_eq!(s.event.wave,0);
        assert_eq!(s.event.wave_motion(-1.),[0.;3]);
    }
}
