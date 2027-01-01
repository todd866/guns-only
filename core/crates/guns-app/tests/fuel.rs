//! A run that no hit ends is ended by the fuel: home, down, parked, and into the truck that stands there.

use guns_app::dogfight::fight::Phase;
use guns_app::{App, Terrain};
use guns_core::math::{cos, sin};
use guns_core::{Device, DeviceInput, button, key, v3};
use guns_render::guns_world::{base, Ground, Pack, roads::Roads, towns::Towns};
use std::sync::Arc;

fn alaska() -> Terrain {
    let read = |name: &str| std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/world").join(name)).unwrap();
    let ground = Arc::new(Ground::read(&Pack::open(&read("alaska.gwp")).unwrap()).unwrap());
    let towns = Arc::new(Towns::read(&read("alaska.gwt")).unwrap());
    Terrain::new(ground, Some(towns)).with_roads(Some(Arc::new(Roads::read(&read("alaska.gwr")).unwrap())))
}

/// A game, what is in the hands, and the pictures so far.
struct Play {
    app: App,
    input: DeviceInput,
    frame: u32,
}

impl Play {
    /// In the fight, after the pass, with hardly any fuel.
    fn nearly_dry(land: &Terrain, device: Device) -> Play {
        let mut p = Play { app: App::new(Box::new(land.clone()), b"begun yes\nover alaska-knik", false), input: DeviceInput { device: device as u32, pads: 1, ..Default::default() }, frame: 0 };
        p.app.advance(0.0, &p.input);
        p.app.fight_at(0);
        p.until(30.0, |app| app.dogfight().phase == Phase::Fight);
        p.app.nearly_dry();
        p
    }
    fn step(&mut self) {
        self.frame += 1;
        self.app.advance(f64::from(self.frame) / 60.0, &self.input);
    }
    /// Nothing is pressed until this is so. How long it took, seconds.
    fn until(&mut self, most: f64, mut so: impl FnMut(&App) -> bool) -> f64 {
        let began = self.frame;
        while !so(&self.app) {
            assert!(f64::from(self.frame - began) / 60.0 < most, "still not so after {most} s: {:?} {:?}", self.app.asks(), self.app.frame().player.pos);
            self.step();
        }
        f64::from(self.frame - began) / 60.0
    }
    /// The button that every page asks for.
    fn press(&mut self) {
        let keys = self.input.device == Device::Keyboard as u32;
        (self.input.pressed, self.input.keys_pressed) = match Device::from_u32(self.input.device) {
            Device::Remote => (button::CLICK, 0),
            _ if keys => (0, key::SPACE),
            _ => (button::A, 0),
        };
        // A finger goes to the words.
        self.input.touch = [0.0, 1.0 - 2.0 * 0.86];
        self.step();
        (self.input.pressed, self.input.keys_pressed) = (0, 0);
    }
    /// On foot, the way the camera looks being ahead on the stick.
    fn walk_to(&mut self, [east, north]: [f64; 2]) {
        for _ in 0..60 * 20 {
            let to = v3(east, 0.0, north) - self.app.driving().unwrap().person().unwrap().pos.flat();
            if to.length() < 1.0 { break; }
            let turn = to.heading() - self.app.scene().camera.att.forward().heading();
            self.input.left = [sin(turn) as f32, cos(turn) as f32];
            self.step();
        }
        self.input.left = [0.0; 2];
    }
    fn parked(land: &Terrain, device: Device) -> Play {
        let mut p = Play::nearly_dry(land, device);
        p.until(20.0, |app| app.asks() == Some("GO HOME"));
        p.press();
        p.until(160.0, |app| app.asks() == Some("PARK"));
        p.press();
        p
    }
}

#[test]
fn low_fuel_leads_home_and_to_the_truck_with_nothing_but_the_one_button() {
    let land = alaska();
    for device in [Device::Pad, Device::Keyboard, Device::Remote, Device::Touch] {
        let mut p = Play::nearly_dry(&land, device);
        let told = p.until(20.0, |app| app.asks() == Some("GO HOME"));
        assert!(!p.app.dogfight().phase.is_on(), "{device:?}: nobody is fought on the way home");
        p.press();
        let down = p.until(160.0, |app| app.frame().player.on_ground);
        let stopped = p.until(60.0, |app| app.asks() == Some("PARK"));
        println!("{device:?}: asked after {told:.0} s, down after {down:.0} s, standing {stopped:.0} s later");
        assert!(down < 90.0 && stopped < 45.0);
        p.press();
        let w = p.app.driving().expect("he stands on the ramp");
        assert!(w.is_walking() && w.pickup_ready(), "{device:?}");
        for _ in 0..90 { p.step(); }
        let before = p.app.driving().unwrap().car.pos;
        p.press();
        assert!(!p.app.driving().unwrap().is_walking(), "{device:?} is in the truck");
        p.input.triggers[1] = 1.0;
        p.input.keys = key::W;
        if matches!(device, Device::Remote | Device::Touch) { p.input.buttons = button::A | button::CLICK; }
        for _ in 0..240 { p.step(); }
        let gone = (p.app.driving().unwrap().car.pos - before).flat().length();
        println!("{device:?}: {gone:.0} m down the lane");
        assert!(device == Device::Touch || device == Device::Remote || gone > 5.0, "{device:?} {gone}");
    }
}

/// The jet that he came in is where he left it, and takes him up again.
#[test]
fn he_can_climb_back_in() {
    let land = alaska();
    let mut p = Play::parked(&land, Device::Pad);
    for _ in 0..30 { p.step(); }
    // Round the truck, and back to the jet: see guns_world::base::OWN.
    let ([east, north], _) = base::OWN;
    p.walk_to([east - 17.0, north - 9.0]);
    p.walk_to([east - 5.0, north - 3.6]);
    p.step();
    assert_eq!(p.app.driving().unwrap().prompt(), Some("FLY"));
    p.press();
    for _ in 0..10 { p.step(); }
    assert!(p.app.driving().is_none());
    assert_eq!(p.app.dogfight().phase, Phase::Merge);
    assert!(p.app.frame().sortie.fuel > 8_900.0, "with a full tank, and not {:.0}", p.app.frame().sortie.fuel);
}

/// Whoever likes to fly there is left alone, and nobody comes after him.
#[test]
fn he_may_fly_home_himself() {
    let land = alaska();
    let mut p = Play::nearly_dry(&land, Device::Pad);
    p.until(20.0, |app| app.asks() == Some("GO HOME"));
    for _ in 0..60 * 40 {
        p.step();
        assert!(!p.app.dogfight().phase.is_on());
    }
    assert!(!p.app.frame().player.on_ground);
}

/// The tank is not filled between one and the next, so a run ends. With the burners lit all the way, as a remote has them, that is
/// minutes, and not seconds or half an hour.
#[test]
fn a_run_lasts_some_minutes() {
    let land = alaska();
    let mut p = Play { app: App::new(Box::new(land), b"begun yes\nover alaska-knik", false), input: DeviceInput { device: Device::Remote as u32, pads: 1, ..Default::default() }, frame: 0 };
    p.app.advance(0.0, &p.input);
    p.app.fight_at(0);
    p.step();
    let full = p.app.frame().sortie.fuel;
    for k in 0..60 * 240 {
        p.input.left = [0.7, if k % 600 < 400 { -0.6 } else { 0.2 }];
        p.step();
        if !p.app.frame().player.alive { break; }
    }
    let (minutes, burnt) = (f64::from(p.frame) / 3600.0, full - p.app.frame().sortie.fuel);
    let lasts = (full - guns_app::dogfight::fight::ENOUGH[0]) / burnt * minutes;
    println!("{burnt:.0} lb in {minutes:.1} minutes: a run lasts {lasts:.0}");
    assert!((4.0..15.0).contains(&lasts));
}
