//! A jet is towed round the corner and into line, by some who can and some who cannot.

use guns_app::Land;
use guns_app::runway::Runway;
use guns_app::tow::rules::NEAR;
use guns_app::tow::{Stage, Tow, spots};
use guns_app::wheels::guest::Guest;
use guns_core::{Device, DeviceInput, button};
use guns_render::guns_world::{Map, maps};

struct Apron;
impl Land for Apron {
    fn height(&self, _: f64, _: f64) -> f64 {
        65.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        80.0
    }
    fn map(&self) -> &'static Map {
        &maps::ALASKA
    }
    fn runways(&self) -> &[Runway] {
        &[]
    }
}

fn picture(t: &mut Tow, all: [Option<DeviceInput>; 4]) {
    t.read(&all, &Apron);
    t.tick(&Apron, None);
    t.tick(&Apron, None);
}
const NOBODY: [Option<DeviceInput>; 4] = [None; 4];
fn pad(pressed: u32) -> DeviceInput {
    DeviceInput { device: Device::Pad as u32, pads: 1, pressed, buttons: pressed, ..Default::default() }
}

fn tell(t: &Tow, seconds: f64) {
    println!("{seconds:.0} s, {:?}, off {:.1?}\n  {:?}", t.stage, t.off(), t.went);
    guns_app::tow::page::told(&t.went).iter().for_each(|(l, good)| println!("  {} {l}", if *good { " " } else { "!" }));
    t.voice.log.iter().for_each(|l| println!("  {l}"));
}

/// Along the line with a light foot, at whatever speed.
fn driven(fast: f64, foot: f32, most: f64) -> (Tow, f64) {
    let mut t = Tow::new(&Apron);
    let mut guest = Guest::new(Device::Pad, spots::beyond(), fast);
    let mut time = 0.0;
    while t.stage == Stage::Towing && time < most {
        let mut input = guest.input(&t.wheels);
        input.triggers[1] = input.triggers[1].min(foot);
        if t.stop.is_some() && !t.is_still() {
            input.triggers = [0.7, 0.0];
        }
        picture(&mut t, [Some(input), None, None, None]);
        time += 1.0 / 60.0;
    }
    (t, time)
}

#[test]
fn a_careful_driver_puts_it_in_line() {
    let (mut t, time) = driven(1.7, 0.24, 240.0);
    tell(&t, time);
    assert_eq!(t.stage, Stage::There);
    picture(&mut t, [Some(pad(button::A)), None, None, None]);
    assert!(t.chocks && t.stage == Stage::There);
    picture(&mut t, [Some(pad(button::X)), None, None, None]);
    tell(&t, time);
    assert_eq!(t.stage, Stage::Over);
    assert!(t.went.kept_the_rule() && t.went.off.0 < NEAR && t.went.bangs < 2 && t.went.watched.0 < 7.0, "{:?}", t.went);
    assert!((60.0..200.0).contains(&time), "{time}");
}

#[test]
fn nobody_at_the_controls_gets_it_there_as_well() {
    let mut t = Tow::new(&Apron);
    t.meet([true, false, false, false], [false; 4]);
    let mut time = 0.0;
    while t.stage == Stage::Towing && time < 240.0 {
        picture(&mut t, NOBODY);
        time += 1.0 / 60.0;
    }
    tell(&t, time);
    assert_eq!(t.stage, Stage::There);
}

#[test]
fn somebody_in_a_hurry_is_told_to_slow_down() {
    let (t, time) = driven(6.0, 1.0, 240.0);
    tell(&t, time);
    assert!(t.went.fast > 3.0 && t.voice.log.iter().any(|l| l.contains("Slow down")));
}

/// The bar first, and it goes back the way it came; a chock stops it.
#[test]
fn the_wrong_way_round_it_rolls() {
    let (mut t, time) = driven(1.7, 0.24, 240.0);
    picture(&mut t, [Some(pad(button::X)), None, None, None]);
    for _ in 0..90 {
        picture(&mut t, NOBODY);
    }
    assert!(t.jet.speed < -0.05 && t.stage == Stage::There, "{:?}", t.jet);
    picture(&mut t, [Some(pad(button::A)), None, None, None]);
    tell(&t, time);
    assert!(t.stage == Stage::Over && t.went.rolled > 0.05 && !t.went.kept_the_rule());
}

/// Two on a sofa: the one at the wing says stop, it stops, and they go on. Then it is run into something, and it is ten
/// feet back.
#[test]
fn the_second_one_says_stop_and_nothing_is_ever_broken() {
    let mut t = Tow::new(&Apron);
    t.meet([true, true, false, false], [true, true, false, false]);
    assert_eq!((t.driver, t.by_the_wing), (Some(0), Some(1)));
    let go = DeviceInput { triggers: [0.0, 0.24], ..pad(0) };
    for _ in 0..500 {
        picture(&mut t, [Some(go), Some(pad(0)), None, None]);
    }
    picture(&mut t, [Some(go), Some(pad(button::A)), None, None]);
    assert!(t.stop.is_some());
    for _ in 0..300 {
        picture(&mut t, [Some(DeviceInput { triggers: [0.6, 0.0], ..pad(0) }), Some(pad(0)), None, None]);
    }
    assert!(t.is_still() && t.went.ran_on < 2.0, "{:?}", t.went);
    // Past the light cart with a wing in it, whatever anybody says.
    let mut guest = Guest::new(Device::Pad, spots::into_the_cart(), 1.8);
    let mut touched = 0;
    for _ in 0..150 * 60 {
        let mut input = guest.input(&t.wheels);
        input.triggers[1] = input.triggers[1].min(0.3);
        let before = t.touch.is_some();
        picture(&mut t, [Some(input), Some(pad(0)), None, None]);
        touched += u32::from(t.touch.is_some() && !before);
    }
    tell(&t, 60.0);
    assert!(touched > 0 && t.went.touches == touched && t.went.backs > 0 && t.jet.at[0].is_finite());
    t.swap();
    assert_eq!((t.driver, t.by_the_wing), (Some(1), Some(0)));
}

#[test]
fn the_same_hands_tow_it_the_same() {
    let (a, b) = (driven(2.0, 0.3, 90.0).0, driven(2.0, 0.3, 90.0).0);
    assert_eq!((a.jet, a.wheels.car.pos), (b.jet, b.wheels.car.pos));
}
