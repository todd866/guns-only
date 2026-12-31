use super::*;
use guns_core::math::wrap_pi;

fn on(soft: f64) -> impl Fn(V3) -> Surface {
    move |_| Surface { soft, stones: 0.5, ..Surface::level(0.0) }
}

fn short_final() -> (Cub, Hands) {
    let c = flying(56.0, deg(-3.5), 1.0, 25.0);
    (c, Hands { flaps: 1.0, ..Default::default() })
}

#[test]
fn it_stops_about_where_the_book_says_and_sooner_in_soft_gravel() {
    let run = |ground: &dyn Fn(V3) -> Surface, brakes: f64| {
        let (mut c, mut h) = short_final();
        land(&mut c, &mut h, brakes, ground)
    };
    let (grass, firm, soft) = (run(&field, 0.7), run(&on(0.0), 0.0), run(&on(0.8), 0.0));
    println!("landing run, ft: grass with some brake {grass:?}, firm gravel without {firm:?}, soft {soft:?}");
    assert!((200.0..450.0).contains(&grass.unwrap()), "350 in the book, by somebody in more of a hurry");
    assert!(firm.unwrap() > 1.5 * soft.unwrap());
    assert!((300.0..650.0).contains(&soft.unwrap()));
}

/// Hard on the brakes, its tail comes up and the propeller digs in; and in soft gravel with less.
#[test]
fn brakes_put_it_on_its_nose() {
    let stop = |brakes: f64, pull: f64, soft: f64| {
        let mut c = standing(1.0);
        c.vel = V3::FORWARD * 11.0;
        let h = Hands { brakes: [brakes; 2], pull, flaps: 1.0, ..Default::default() };
        let ground = on(soft);
        for _ in 0..6 * 120 { c.step(&h, calm, &ground) }
        c.broken
    };
    assert_eq!(stop(1.0, 0.0, 0.0), Some(Broken::Nose));
    assert_eq!(stop(0.3, 1.0, 0.0), None);
    assert_eq!(stop(0.0, 1.0, 1.0), None, "soft ground alone does not");
    assert_eq!(stop(0.75, 1.0, 1.0), Some(Broken::Nose));
}

#[test]
fn full_power_swings_it_left_and_a_foot_holds_it() {
    let swing = |foot: bool| {
        let mut c = standing(0.0);
        let mut h = Hands { throttle: 1.0, pull: -0.35, ..Default::default() };
        for _ in 0..4 * 120 {
            let heading = wrap_pi(c.att.heading_pitch_bank().0);
            h.yaw = if foot { (-4.0 * heading - 1.5 * c.rates.z).clamp(-1.0, 1.0) } else { 0.0 };
            c.step(&h, calm, &field);
        }
        (to_deg(wrap_pi(c.att.heading_pitch_bank().0)), h.yaw)
    };
    let (alone, held) = (swing(false), swing(true));
    println!("after 4 s of full power: {:.0} degrees with no feet, {:.1} with them, pedal {:.2}", alone.0, held.0, held.1);
    assert!(alone.0 < -8.0);
    assert!(held.0.abs() < 5.0 && held.1 > 0.02);
}

/// The weight is behind the wheels: a swing that is left alone grows until it goes round.
#[test]
fn it_ground_loops_if_you_let_it() {
    let loops = |feet: bool| {
        let mut c = standing(0.0);
        c.vel = V3::from_heading(0.0, 0.0) * 13.0;
        c.rates.z = 0.36;
        let mut most: f64 = 0.0;
        for _ in 0..5 * 120 {
            let heading = wrap_pi(c.att.heading_pitch_bank().0);
            let h = Hands { yaw: if feet { (-5.0 * heading - 2.5 * c.rates.z).clamp(-1.0, 1.0) } else { 0.0 }, pull: if feet { 0.6 } else { 0.0 }, ..Default::default() };
            c.step(&h, calm, &field);
            most = most.max(wrap_pi(c.att.heading_pitch_bank().0).abs());
        }
        to_deg(most)
    };
    let (alone, held) = (loops(false), loops(true));
    println!("a nudge at 29 mph: {alone:.0} degrees round alone, {held:.0} with feet");
    assert!(alone > 80.0);
    assert!(held < 25.0);
}

/// It does not drop out of the sky: held right back with a little power it sinks with its nose up and can be steered.
#[test]
fn its_stall_mushes_and_it_comes_back_by_itself() {
    let mut c = flying(50.0, 0.0, 0.0, 600.0);
    let mut h = Hands { throttle: 0.0, ..Default::default() };
    let (mut sinks, mut banks): (f64, f64) = (0.0, 0.0);
    for i in 0..14 * 120 {
        let bank = c.att.heading_pitch_bank().2;
        h.pull = (i as f64 / 360.0).min(1.0);
        level(&c, &mut h, bank);
        c.step(&h, calm, &field);
        if i > 5 * 120 { (sinks, banks) = (sinks.max(-c.vel.y), banks.max(bank.abs())) }
    }
    println!("held in the stall: sinks at up to {:.0} ft a minute, rocks {:.0} degrees", sinks / FT * 60.0, to_deg(banks));
    assert!((3.0..12.0).contains(&sinks));
    assert!(banks < deg(45.0));
    let from = c.pos.y;
    for _ in 0..4 * 120 {
        steady(&c, &mut h, 60.0 * MPH);
        h.throttle = 1.0;
        c.step(&h, calm, &field);
    }
    println!("and is flying again {:.0} ft lower", (from - c.pos.y) / FT);
    assert!(c.stalled.iter().all(|s| *s < 0.1) && from - c.pos.y < 60.0);
}

#[test]
fn aileron_alone_drags_the_nose_the_wrong_way() {
    let mut c = flying(50.0, 0.0, 0.0, 600.0);
    let h = Hands { throttle: c.throttle, roll: 1.0, ..Default::default() };
    let mut wrong: f64 = 0.0;
    for _ in 0..120 {
        c.step(&h, calm, &field);
        wrong = wrong.min(c.rates.z);
    }
    let quick = {
        let mut c = flying(75.0, 0.0, 0.0, 600.0);
        let mut h = Hands { throttle: c.throttle, roll: 1.0, ..Default::default() };
        for _ in 0..120 {
            h.yaw = (h.yaw + (3.0 * c.beta() - 2.0 * (c.rates.z - 0.2)) * DT * 2.0).clamp(-1.0, 1.0);
            c.step(&h, calm, &field);
        }
        to_deg(c.rates.x)
    };
    println!("full aileron with feet at 75 mph: {quick:.0} degrees a second");
    println!("full right aileron at 50 mph: rolls at {:.0} degrees a second, nose first goes left at {:.1}", to_deg(c.rates.x), to_deg(-wrong));
    assert!(c.rates.x > deg(18.0) && c.rates.x < deg(75.0));
    assert!(wrong < deg(-1.0));
}

/// Let go, it stays as it was for long enough to look at a map.
#[test]
fn it_flies_by_itself_for_a_while() {
    let mut c = flying(80.0, 0.0, 0.0, 600.0);
    let h = Hands { throttle: c.throttle, ..Default::default() };
    for _ in 0..12 * 120 { c.step(&h, calm, &field) }
    let (_, nose, bank) = c.att.heading_pitch_bank();
    println!("twelve seconds alone from 80 mph: nose {:.0}, bank {:.0}, {:.0} mph, {:.0} ft", to_deg(nose), to_deg(bank), c.tas() / MPH, (c.pos.y - 600.0) / FT);
    assert!(bank.abs() < deg(40.0) && nose.abs() < deg(15.0));
}

/// Trimmed at one speed it flies hands off for 20 s in calm air; at another speed (or with power or flaps changed)
/// it needs a push or a pull until trimmed again.
#[test]
fn trimmed_flies_hands_off_and_another_speed_needs_stick_or_retrim() {
    // 1. Trimmed at 75 mph: flies hands off for 20 s in calm air.
    let mut c = flying(75.0, 0.0, 0.0, 600.0);
    let h = Hands { throttle: c.throttle, ..Default::default() };
    for _ in 0..20 * 120 {
        c.step(&h, calm, &field);
    }
    let (_, nose, bank) = c.att.heading_pitch_bank();
    let dh = (c.pos.y - 600.0) / FT;
    println!("20 s hands off trimmed at 75 mph: nose {:.1} deg, bank {:.1} deg, {:.1} mph, {:+.0} ft (trim {:.3}, rudder_trim {:.3})", to_deg(nose), to_deg(bank), c.tas() / MPH, dh, c.trim, c.rudder_trim);
    assert!(c.broken.is_none() && nose.abs() < deg(12.0) && bank.abs() < deg(30.0) && (c.tas() / MPH - 75.0).abs() < 8.0, "nose {:.1}, bank {:.1}, mph {:.1}, dh {:.0}", to_deg(nose), to_deg(bank), c.tas() / MPH, dh);

    // 2. Measure the steady elevator stick needed to hold level flight at 55 mph and 100 mph while still trimmed for 75 mph.
    let trim_75 = flying(75.0, 0.0, 0.0, 600.0).trim;
    let stick_needed = |mph: f64, flaps: f64, trim: f64| {
        let mut c = flying(mph, 0.0, flaps, 600.0);
        c.trim = trim;
        let mut h = Hands { throttle: c.throttle, flaps, ..Default::default() };
        let mut arm = Arm::default();
        for _ in 0..15 * 120 {
            arm.climb(&c, &mut h, 0.0);
            arm.bank(&c, &mut h, 0.0);
            arm.speed(&c, &mut h, mph * MPH);
            c.step(&h, calm, &field);
        }
        h.pull
    };
    let at_75 = stick_needed(75.0, 0.0, trim_75);
    let at_55 = stick_needed(55.0, 0.0, trim_75);
    let at_100 = stick_needed(100.0, 0.0, trim_75);
    let with_flaps = stick_needed(55.0, 1.0, trim_75);
    println!("trimmed for 75 mph ({trim_75:+.3}): stick pull needed at 75 mph {at_75:+.3}, at 55 mph {at_55:+.3}, at 100 mph {at_100:+.3}, at 55 mph full flap {with_flaps:+.3}");
    // Slower needs a pull (+), faster needs a push (-).
    assert!(at_75.abs() < 0.03, "trimmed at 75 mph: {at_75}");
    assert!(at_55 > 0.05, "slower needs a pull: {at_55}");
    assert!(at_100 < -0.04, "faster needs a push: {at_100}");
    assert!((with_flaps - at_55).abs() > 0.03, "flaps change the trim balance: {with_flaps} vs {at_55}");
}

#[test]
fn the_same_flight_comes_out_the_same() {
    let fly = || {
        let (mut c, mut h) = short_final();
        land(&mut c, &mut h, 0.0, &on(0.3));
        (c.pos, c.att, c.spin)
    };
    assert_eq!(fly(), fly());
}

/// With one brake, a little power and full pedal it goes round one wheel.
#[test]
fn it_turns_in_its_own_length() {
    let mut c = standing(1.0);
    c.vel = V3::FORWARD * 3.0;
    let from = c.pos;
    let (mut round, mut was, mut wide): (f64, f64, f64) = (0.0, 0.0, 0.0);
    let mut h = Hands { yaw: 1.0, brakes: [0.0, 0.8], pull: 1.0, ..Default::default() };
    let mut time = 0.0;
    while round < deg(180.0) && time < 20.0 {
        // A burst when it is about to stop.
        h.throttle = if c.vel.length() < 1.5 { 0.8 } else { 0.1 };
        c.step(&h, calm, &on(0.0));
        let heading = c.att.heading_pitch_bank().0;
        round += wrap_pi(heading - was);
        (was, time) = (heading, time + DT);
        wide = wide.max((c.pos.x - from.x).abs());
    }
    println!("half round in {time:.1} s and {wide:.1} m");
    assert!(time < 11.0 && wide < 9.0);
}
