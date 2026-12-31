use super::*;
use super::super::super::{SLED,PARK,Phase,Input,key,button,Device,DeviceInput};
use guns_core::V3;

fn sled_seat()->Seat {
    let mut s=Seat::new(SLED,0.);
    s.run=PARK;
    s.ready();s.begin();
    s
}

fn contacts(s:&Seat) {
    let d=Driver::new(s);
    let f=driver::deck(&driver::belt(s),&s.motor.saddle);
    let length=|v|dot(v,v).sqrt();
    for (side,g) in [-1.,1.].into_iter().zip(d.grips) {
        let hip=d.point(side*0.11,0.,0.);
        let ankle=[side*0.28,0.44,-0.05];
        let knee=ik2(hip,ankle,0.37,0.36,[side*0.45,0.2,1.]);
        let shoulder=d.point(side*0.205,0.41,0.01);
        let elbow=ik2(shoulder,g,0.32,0.30,[side*0.9,-0.45,-0.35]);
        for (measurement,expected) in [(sub(elbow,g),0.30),(sub(shoulder,elbow),0.32),
            (sub(hip,knee),0.37),(sub(knee,ankle),0.36)] {
            assert!((length(measurement)-expected).abs()<1e-7,"limb {expected} tick {}",s.ticks);
        }
        let foot=f.p(side*0.46,runner_height(&f,side),0.96);
        assert!((foot.y-height(foot.x,foot.z)).abs()<0.012,"runner at tick {}",s.ticks);
        for aspect in [390./844.,0.89,16./9.] {
            let cam=s.camera(aspect);
            let [dx,dy,dz]=dial(0.,-0.066,0.);
            let (px,py)=cam.project(aspect,f.p(dx,dy,dz)).expect("dial behind eye");
            assert!(px.abs()<0.92 && py.abs()<0.96,"dial tick {} aspect {aspect} x {px} y {py}",s.ticks);
            let (x,y)=cam.project(aspect,f.p(g[0],g[1],g[2])).expect("grip behind eye");
            assert!(x.abs()<0.96 && y.abs()<0.96,"tick {} lock {} aspect {aspect} grip {side} x {x} y {y}",
                s.ticks,s.motor.steer);
        }
    }
}

#[test]
fn turn_the_bars_at_rest_without_hanging_off_the_seat() {
    let mut s=sled_seat();
    s.read(DeviceInput{keys_pressed:key::C,..Default::default()});
    assert!(s.first_person);
    for _ in 0..150 {s.input.turn=1.;s.tick(false);contacts(&s);}
    assert!(s.motor.steer>0.98);
    let a=&s.motor.saddle;
    assert_eq!((a.stand,a.lean,a.pulse,a.marks.len()),(0.,0.,0.,0));
    s.read(DeviceInput{device:Device::Pad as u32,pressed:button::Y,..Default::default()});
    assert!(!s.first_person);
}

#[test]
fn absorb_the_climb_and_steer_on_both_locks_in_either_gear() {
    for side in [-1.,1.] {
        let mut s=sled_seat();
        s.first_person=true;
        let mut last=Driver::new(&s).pelvis;
        let mut peak=0_f64;
        for tick in 0..1040 {
            let turn=side*match tick {180..250|390..465|900..1010=>1.,250..390=>-1.,_=>0.};
            let lean=match tick {60..420|840..1000=>1.,420..780=>-1.,_=>0.};
            if tick==800 {s.motor_action();}
            s.input=Input{turn,lean,jump:false};
            s.tick(true);
            contacts(&s);
            let a=&s.motor.saddle;
            let p=Driver::new(&s).pelvis;
            assert!(dot(sub(p,last),sub(p,last))<0.012*0.012,"seat snapped at {tick}");
            last=p;
            peak=peak.max(a.pulse);
            if tick==249 {assert!(side*a.lean>0.44 && a.stand>0.4);}
            if tick==269 {assert!(side*s.motor.steer<0. && side*a.lean>0.);}
            if tick==385 {assert!(side*a.lean< -0.60 && a.stand>0.6);}
            if tick==520 {assert!(a.pitch< -0.7 && a.brake>0.98);}
            if tick==800 {assert!(s.motor.speed==0. && a.pulse<0.01 && a.stand<0.02);}
            if tick==970 {assert!(s.motor.speed< -4. && a.pitch< -0.3);}
        }
        assert!(peak>0.21 && peak<=0.8 && s.motor.saddle.marks.len()>75);
        s.ready();
        assert!(!s.first_person && s.motor.saddle.marks.is_empty());
    }
}

#[test]
fn changing_eyes_keeps_the_route_pass_and_pay() {
    let mut outside=sled_seat();
    let mut inside=sled_seat();
    inside.first_person=true;
    let mut compression=0_f64;
    for tick in 0..12000 {
        for s in [&mut outside,&mut inside] {s.input.lean=1.;s.tick(false);}
        assert_eq!(outside.rider,inside.rider);
        let a=&inside.motor.saddle;
        compression=compression.max(a.compression.abs());
        if inside.phase==Phase::Finish {break}
        if tick%6==0 {
            contacts(&inside);
            let c=inside.camera(16./9.);
            assert!(c.eye.y-height(c.eye.x,c.eye.z)>0.88 && c.att.forward().dot(V3::UP).abs()<0.92);
        }
    }
    assert!(compression>0.10 && inside.motor.saddle.marks.len()==280);
    assert_eq!(inside.phase,Phase::Finish);
    assert_eq!(inside.job.wallet.cash,outside.job.wallet.cash);
    assert_eq!(inside.job.wallet.passes,1);
    inside.unload();inside.begin();
    assert!(!inside.first_person && inside.job.wallet.passes==0);
}

#[test]
fn two_deliveries_follow_separate_lines_uphill() {
    use super::super::super::{Resort,RUNS};
    use crate::land::Plain;
    let mut resort=Resort::new(&Plain,3);
    for run in 0..RUNS.len() {
        for s in &mut resort.seats {
            s.gear=SLED;s.run=run;s.ready();s.begin();
            s.input.lean=1.;
        }
        let [a,b]=&resort.seats;
        assert_ne!(livery(a),livery(b));
        let mut closest=f64::INFINITY;
        for tick in 0..24000 {
            resort.tick(2);
            let [a,b]=&resort.seats;
            let gap=(a.rider.x-b.rider.x).hypot(a.rider.z-b.rider.z);
            closest=closest.min(gap);
            assert!(gap>2.0,"run {run} gap {gap} at {tick}");
            if a.phase==Phase::Finish && b.phase==Phase::Finish {break}
        }
        println!("delivery {run} closest {closest:.2} m");
        for s in &resort.seats {
            assert_eq!(s.phase,Phase::Finish,"run {run}");
            assert_eq!(s.job.wallet.passes,1);
        }
        for s in &mut resort.seats {s.unload();s.begin();}
    }
}

#[test]
fn ring_click_changes_view_without_driving_in_either_hand() {
    use crate::remote::{End,sideways};
    for (end,way,up) in [(End::Left,1.,button::RIGHT),(End::Right,-1.,button::LEFT)] {
        let mut s=sled_seat();
        let send=|s:&mut Seat,touch,buttons,pressed| {
            s.read(sideways(&DeviceInput{device:Device::Remote as u32,touching:1,
                touch,buttons,pressed,..Default::default()},end));
            s.tick(false);
        };
        send(&mut s,[way,0.],up,up);
        for _ in 0..30 {send(&mut s,[way,0.],up,0);}
        assert!(s.first_person && s.motor.speed==0. && s.input.lean==0.);
        for _ in 0..120 {send(&mut s,[way,0.],0,0);}
        assert!(s.first_person && s.motor.speed>6. && s.input.lean>0.999);
        send(&mut s,[way,0.],up,up);
        assert!(!s.first_person && s.input.lean==0.);
        for _ in 0..120 {send(&mut s,[-way,0.],0,0);}
        assert!(s.motor.speed==0. && !s.motor.reverse);
    }
}
