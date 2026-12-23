//! Up beside a leader who is turning, from every place it can begin, with every kind of hands.

use guns_app::mission::Stage;
use guns_app::mission::rejoin::{LINE, Verdict};
use guns_app::scripted::{Player, Skill, fly};
use guns_app::{App, Craft, Glass, Go};
use guns_core::units::{to_ft, to_kt};
use guns_core::{Device, DeviceInput, JetKind, button, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

fn in_a(go: Go, more: &str) -> App {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    let ground = GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    });
    let mut app = App::new(Box::new(ground.clone()), format!("begun yes\nview chase\n{more}").as_bytes(), false);
    app.fly_to(go, &DeviceInput::default());
    if go == Go::SchoolFollow {
        assert_eq!(app.wants(), Some(Craft::Swift));
        app.arrives(Craft::Swift, true);
        assert_eq!(app.frame().player.kind, JetKind::Swift);
    }
    assert!(app.run().is_some_and(|r| r.rejoin().is_some()));
    app
}

/// The press that asks for another go, and what is there a moment later.
fn again(app: &mut App, device: Device, time: &mut f64) {
    for i in 0..56 {
        *time += 1.0 / 60.0;
        let mut press = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
        if i == 45 {
            match device {
                Device::Keyboard => press.keys_pressed = key::ENTER,
                Device::Touch => (press.touch, press.pressed, press.buttons) = (app.pressed_at(0).unwrap(), button::CLICK | button::A, button::CLICK | button::A),
                _ => press.pressed = button::A | button::CLICK,
            }
        }
        app.advance(*time, &press);
    }
}

#[test]
fn everybody_gets_there_and_whoever_is_too_fast_goes_past_first() {
    everybody(Go::Follow);
}

/// The numbers are the trainer's own, and it can be flown to them.
#[test]
fn and_in_the_trainer_the_numbers_are_for() {
    everybody(Go::SchoolFollow);
}

fn everybody(seat: Go) {
    let (mut went_past, mut not_well) = (0, 0);
    for device in [Device::Pad, Device::Keyboard, Device::Touch, Device::Remote] {
        for skill in [Skill::First, Skill::Expert] {
            let mut app = in_a(seat, "");
            if device == Device::Touch {
                app.set_glass(Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }));
                app.set_shape((844, 390));
            }
            let mut time = 1_000.0;
            for go in 0..6 {
                let mut player = Player::new(device, skill);
                assert!(fly(&mut app, &mut player, 5.0, |a| {
                    assert!(a.frame().player.alive, "{device:?} {skill:?} {go}");
                }), "{device:?} {skill:?} {go}: {:?}", app.frame().wing);
                let r = app.run().unwrap().rejoin().unwrap();
                let (c, took) = (r.closing, r.took.unwrap());
                println!(
                    "{device:?} {skill:?} {go}: {:?} in {took:.0} s, {:.0} kt where {:.0} is the most, {:.0} ft low, {:.0} degrees, past {:?} {:?}",
                    r.verdict(), to_kt(c.speed), to_kt(c.most), to_ft(r.below()), r.line(), r.past, app.record().unwrap().notes
                );
                went_past += u32::from(r.verdict() == Verdict::WentPast);
                // Anybody may get it wrong now and then, and is told how.
                let well = matches!(r.verdict(), Verdict::Joined | Verdict::WentPast);
                not_well += u32::from(!well);
                assert!((25.0..200.0).contains(&took), "{took}");
                // Whoever is far too fast has little time to think about the line.
                assert!(go % 2 == 1 || seat == Go::SchoolFollow && device == Device::Remote || (r.line() - LINE).abs() < 20.0, "{}", r.line());
                again(&mut app, device, &mut time);
                let run = app.run().unwrap();
                assert!(run.stage == Stage::Fly && run.age < 1.0, "a press and it begins again");
            }
        }
    }
    println!("{went_past} went past, {not_well} not well");
    assert!(not_well <= 3, "{not_well}");
    // The trainer is light, and most are rid of the speed before they would have to.
    assert!(went_past >= if seat == Go::Follow { 8 } else { 5 }, "{went_past}");
}

/// Slowly and well, and then as fast as it goes and never told to stop: the end says which was which.
#[test]
fn the_end_says_what_the_book_says() {
    use guns_app::mission::rejoin::{Past, most};
    use guns_core::units::KT;
    assert!((most(0.0) / KT, most(45.0) / KT, most(90.0) / KT) == (50.0, 30.0, 10.0));
    assert!(Past { behind: 45.0, below: 15.0, length: 18.9 }.is_well_done() && !Past { behind: 20.0, below: 15.0, length: 18.9 }.is_well_done());
}
