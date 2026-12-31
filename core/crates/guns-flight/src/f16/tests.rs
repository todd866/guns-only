use super::*;

#[test]
fn reproduces_published_controller_equilibrium() {
    let t = Flight::level(1000.0*FT,502.0*FT).unwrap();
    println!("{t:?}");
    // AeroBench's tabulated equilibrium uses a different atmosphere and
    // rounded controls. Compare in the original units, not against our solver.
    assert!((t.flight.pitch-0.0389).abs()<0.001);
    assert!((to_deg(t.tail)+0.7496).abs()<0.02);
    assert!((t.lever-0.1395).abs()<0.003);
    assert!((t.flight.power-9.0567).abs()<0.2);
}

#[test]
fn a_level_start_balances_all_three_equations() {
    for feet in [1000.0,10000.0,20000.0,30000.0] {
        for fps in [500.0,650.0,800.0] {
            let t = Flight::level(feet*FT,fps*FT).unwrap();
            let mut f = t.flight;
            for _ in 0..1200 { f.step(t.tail,t.lever).unwrap(); }
            assert!((f.height-t.flight.height).abs()<0.01,"{f:?}");
            assert!((f.speed-t.flight.speed).abs()<0.01);
            assert!(f.pitch_rate.abs()<0.00001);
        }
    }
}

#[test]
fn engine_maps_keep_ram_drag_and_the_afterburner_break() {
    assert_eq!(deck(10000.0*FT,0.8),[-1900.0,10176.0,21075.0].map(|v| v*LBF));
    assert_eq!(deck(50000.0*FT,1.0),[700.0,2310.0,5057.0].map(|v| v*LBF));
    let d = deck(5000.0*FT,0.1);
    assert!((d[0]/LBF-697.5).abs()<1e-8);
    assert_eq!(command(0.77),50.0);
    assert_eq!(command(1.0),100.0);
    assert_eq!(thrust(d,50.0),d[1]);
    let mut power = 0.0;
    for _ in 0..120 { power+=DT*spool_rate(power,1.0); }
    assert!((5.0..7.0).contains(&power));
    for _ in 0..1200 { power+=DT*spool_rate(power,1.0); }
    assert!(power>99.9);
    for _ in 0..120 { power+=DT*spool_rate(power,0.0); }
    assert!(power<50.0 && power>0.0);
}

#[test]
fn stabilator_and_pitch_damping_have_the_expected_sense() {
    let t = Flight::level(1000.0*FT,502.0*FT).unwrap();
    let mut f = t.flight;
    assert!(f.loads(t.tail-deg(1.0)).unwrap().pitch_moment>0.0);
    assert!(f.loads(t.tail+deg(1.0)).unwrap().pitch_moment<0.0);
    f.pitch_rate = 0.1;
    assert!(f.loads(t.tail).unwrap().pitch_moment<0.0);
}

#[test]
fn outside_the_deck_is_not_a_trim_point() {
    for (h,v) in [(-1.,200.),(16000.,200.),(0.,0.),(0.,400.),(10000.,30.),(f64::NAN,100.)] {
        assert!(Flight::level(h,v).is_none());
    }
    let mut f = Flight::level(1000.0*FT,502.0*FT).unwrap().flight;
    let saved = f;
    assert!(f.step(deg(25.0),0.5).is_none());
    assert!(f.step(0.0,f64::NAN).is_none());
    assert_eq!(saved,f);
}

#[test]
fn transients_follow_an_independent_body_axis_integration() {
    // Fourth-order 1 ms reference in body velocities u,w rather than
    // speed and path angle. Compare separately from the equilibrium test.
    let t = Flight::level(1000.0*FT,502.0*FT).unwrap();
    let mut f = t.flight;
    for i in 0..360 {
        f.step(t.tail-if i<30 { deg(1.0) } else { 0.0 },t.lever).unwrap();
        if i==29 { assert!((to_deg(f.pitch_rate)-2.16486).abs()<0.002); }
    }
    assert!((to_ft(f.height)-1030.065).abs()<0.02);
    assert!((to_deg(f.pitch-f.path)-3.07629).abs()<0.002);
    let mut f = t.flight;
    for i in 0..960 {
        f.step(t.tail,if i<600 { 1.0 } else { t.lever }).unwrap();
        if i==599 { assert!((guns_core::units::to_kt(f.speed)-350.576).abs()<0.2); }
    }
    assert!((guns_core::units::to_kt(f.speed)-362.159).abs()<0.2);
    assert!((to_ft(f.height)-989.798).abs()<0.4);
    assert!((to_deg(f.pitch_rate)+2.19063).abs()<0.02);
}

#[test]
fn coupled_response_matches_body_axis_reference() {
    // 1 ms RK4, forward/right/down velocity, Euler angles and the
    // benchmark's rounded inverse inertia constants. Columns are rates
    // at release, then bank, pitch and heading after a further 0.75 s.
    let trim = Flight::level(1000.0*FT,502.0*FT).unwrap();
    for (ail,rud,release,attitude) in [
        (-5.,0.,[34.00731,0.06354,1.92096],[14.28206,2.16159,1.16609]),
        (0.,-5.,[-4.54276,-0.03065,3.67101],[2.31955,2.22564,0.72744]),
        (5.,3.,[-31.23937,0.16782,-4.13214],[-15.67203,2.32741,-1.63817]),
    ] {
        let (mut plane,neutral) = trim.aircraft(0.0);
        let input = Controls { aileron:deg(ail), rudder:deg(rud), ..neutral };
        for tick in 0..120 {
            plane.step(if tick<30 { input } else { neutral }).unwrap();
            if tick==29 {
                let p = plane.rates;
                for (rate,want) in [p.x,p.y,p.z].into_iter().zip(release) {
                    assert!((to_deg(rate)-want).abs()<0.03,"{ail} {rud} {p:?} vs {release:?}");
                }
            }
        }
        let (yaw,pitch,bank) = plane.att.heading_pitch_bank();
        for (angle,want) in [bank,pitch,wrap_pi(yaw)].into_iter().zip(attitude) {
            assert!((to_deg(angle)-want).abs()<0.02,"{ail} {rud} {} vs {want}",to_deg(angle));
        }
    }
}

#[test]
fn coupled_trim_holds_any_heading_and_rejects_invalid_controls_atomically() {
    let trim = Flight::level(10000.0*FT,650.0*FT).unwrap();
    for heading in [-179.,0.,85.,163.] {
        let (mut plane,neutral) = trim.aircraft(deg(heading));
        let initial = plane;
        for _ in 0..1200 { plane.step(neutral).unwrap(); }
        assert!((plane.pos-initial.pos-initial.vel*10.0).length()<1e-4);
        assert!(plane.rates.length()<1e-6);
        assert!((plane.att.length_sq()-1.0).abs()<1e-12);
        let held = plane;
        assert!(plane.step(Controls { rudder:deg(31.), ..neutral }).is_none());
        assert!(plane.step(Controls { aileron:f64::NAN, ..neutral }).is_none());
        assert_eq!(held,plane);
    }
}

#[test]
fn vertical_crossings_do_not_require_an_euler_heading() {
    let trim = Flight::level(10000.0*FT,650.0*FT).unwrap();
    for sign in [-1.,1.] {
        let (mut plane,c) = trim.aircraft(0.0);
        plane.att = guns_core::Quat::from_heading_pitch_bank(0.0,deg(90.0*sign),deg(72.0));
        plane.vel = plane.att.forward()*trim.flight.speed;
        plane.rates.y = sign*0.2;
        for _ in 0..12 { plane.step(c).unwrap(); }
        assert!(plane.pos.is_finite() && plane.att.is_finite());
        assert!((plane.pos.y-trim.flight.height)*sign>18.0);
    }
}

#[test]
fn surface_commands_move_at_distinct_rates_and_reverse_without_a_jump() {
    let (mut plane,mut actual) = Flight::level(1000.0*FT,502.0*FT).unwrap().aircraft(0.0);
    let initial = actual;
    let demand = Controls { tail:deg(-12.),aileron:deg(-10.),rudder:deg(15.),lever:1.0 };
    plane.step_command(&mut actual,demand).unwrap();
    assert!((to_deg(initial.tail-actual.tail)-0.5).abs()<1e-10);
    assert!((to_deg(actual.aileron)+2.0/3.0).abs()<1e-10);
    assert!((to_deg(actual.rudder)-1.0).abs()<1e-10);
    assert_eq!(actual.lever,1.0);
    assert!(plane.power>9.057 && plane.power<10.0);
    // With 4.36 degrees remaining, the aileron changes regime
    // after 5 ms, part way through the next 1/120 s sample.
    let mut crossing = initial;
    let small = Controls { aileron:deg(4.36), ..initial };
    let mut copy = plane;
    copy.step_command(&mut crossing,small).unwrap();
    let expected = 4.36-3.96*guns_core::math::exp(-(DT-0.005)/0.0495);
    assert!((to_deg(crossing.aileron)-expected).abs()<1e-10);
    let old = actual;
    plane.step_command(&mut actual,initial).unwrap();
    let remaining = guns_core::math::exp(-DT/0.0495);
    assert!((actual.aileron-old.aileron*remaining).abs()<1e-12);
    assert!((actual.rudder-old.rudder*remaining).abs()<1e-12);
    assert!((actual.tail-initial.tail-(old.tail-initial.tail)*remaining).abs()<1e-12);
}

#[test]
fn releasing_the_roll_command_slows_the_roll_and_failed_steps_do_not_move_the_controls() {
    let (mut plane,mut actual) = Flight::level(1000.0*FT,502.0*FT).unwrap().aircraft(0.0);
    let neutral = actual;
    let right = Controls { aileron:deg(-5.), ..neutral };
    for _ in 0..30 { plane.step_command(&mut actual,right).unwrap(); }
    let rate = plane.rates.x;
    assert!(rate>deg(20.) && rate<deg(34.));
    for _ in 0..90 { plane.step_command(&mut actual,neutral).unwrap(); }
    assert!(plane.rates.x.abs()<rate*0.3);
    assert!(actual.aileron.abs()<deg(0.00001));
    assert!(plane.att.heading_pitch_bank().2>deg(5.));
    plane.pos.y=50000.0*FT;
    plane.vel.y=1.0;
    let saved = (plane,actual);
    assert!(plane.step_command(&mut actual,right).is_none());
    assert_eq!((plane,actual),saved);
}

#[test]
fn pilot_holds_trim_then_pulls_and_releases_without_an_override() {
    for fps in [502.,800.] {
        let t = Flight::level(1000.*FT,fps*FT).unwrap();
        let (mut plane,mut controls) = t.aircraft(0.);
        let neutral = crate::Stick { power:crate::Power::Lever(t.lever/0.77), ..Default::default() };
        for _ in 0..240 { plane.fly(&mut controls,neutral).unwrap(); }
        assert!((plane.pos.y-t.flight.height).abs()<0.01);
        for tick in 0..600 {
            let pull = if tick<240 { 1.0 } else { 0.0 };
            plane.fly(&mut controls,crate::Stick { pitch:pull, ..neutral }).unwrap();
            let g = plane.load(controls).unwrap().y;
            if tick%60==59 { println!("speed {fps} tick {tick} g {g:.3} q {:.3}",plane.rates.y); }
            assert!((0.0..9.25).contains(&g),"uncommanded load at {fps} tick {tick}: {g}");
            if tick==179 { assert!(g>if fps>700. { 8.0 } else { 4.0 }); }
            if tick>=480 { assert!((g-1.0).abs()<0.15); }
        }
    }
}

#[test]
fn pilot_can_stop_a_roll_without_levelling_the_wings() {
    let t = Flight::level(10000.*FT,650.*FT).unwrap();
    let (mut plane,mut controls) = t.aircraft(0.);
    let neutral = crate::Stick { power:crate::Power::Lever(t.lever/0.77), ..Default::default() };
    for tick in 0..300 {
        let roll = if tick<60 { 0.5 } else { 0.0 };
        plane.fly(&mut controls,crate::Stick { roll, ..neutral }).unwrap();
        if tick==59 { assert!(to_deg(plane.rates.x)>60.); }
    }
    let bank = to_deg(plane.att.heading_pitch_bank().2);
    println!("released roll bank {bank} rates {:?}",plane.rates);
    assert!((25.0..50.0).contains(&bank));
    assert!(plane.rates.x.abs()<deg(2.));
    let saved = (plane,controls);
    assert!(plane.fly(&mut controls,crate::Stick { pitch:f64::NAN, ..neutral }).is_none());
    assert_eq!(saved,(plane,controls));
}

#[test]
fn combined_stick_keeps_the_pull_and_pedals_turn_the_nose() {
    let trim = Flight::level(5000.*FT,750.*FT).unwrap();
    for sign in [-1.0,1.0] {
        let (mut plane,mut actual) = trim.aircraft(0.0);
        let neutral = crate::Stick { power:crate::Power::Lever(1.0), ..Default::default() };
        let input = crate::Stick { pitch:0.5, roll:sign*0.25, ..neutral };
        for _ in 0..180 { plane.fly(&mut actual,input).unwrap(); }
        let g = plane.load(actual).unwrap().y;
        let bank = to_deg(plane.att.heading_pitch_bank().2);
        println!("combined {sign} bank {bank:.2} g {g:.2}");
        assert!(g>4.0 && (40.0..80.0).contains(&(sign*bank)));
        assert_eq!(actual.lever,0.77);
        let (mut plane,mut actual) = trim.aircraft(0.0);
        for _ in 0..30 {
            plane.fly(&mut actual,crate::Stick { yaw:sign*0.5, ..neutral }).unwrap();
        }
        assert!(plane.rates.z*sign>deg(1.0));
    }
}
