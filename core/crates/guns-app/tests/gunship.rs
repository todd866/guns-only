use guns_app::{Craft, Go, helo_play::HeloPlay, helo_view, land::Plain};
use guns_core::{Device, DeviceInput, JetKind};
use guns_flight::helo::Help;
use guns_render::overlay::Overlay;

#[test]
fn tandem_starts_and_sight() {
    for go in [Go::Turnagain, Go::TandemArm, Go::TandemRamp, Go::TandemValley] {
        assert_eq!(Go::read(go.word().unwrap()), Some(go));
        assert_eq!(go.craft(), Craft::Gunship);
        let mut play = HeloPlay::new(go.sortie().unwrap(), Help::Steady, &Plain);
        let airborne = play.flight.sortie().height > 0.0;
        let input = DeviceInput { device: Device::Pad as u32, left: [0.0,0.8], right: [0.0,0.6], ..Default::default() };
        for _ in 0..600 {
            play.read(&input, guns_core::DT);
            play.step(&Plain);
        }
        let jet = play.frame(&Plain).player;
        assert_eq!(jet.kind, JetKind::Gunship);
        assert!(jet.alive && jet.agl > 4.0, "{go:?} {:?}", jet.pos);
        if airborne { assert!(jet.vel.flat().length() > 35.0); }
        for front in [false,true] {
            let camera = helo_view::tandem(&jet, Default::default(), front).0;
            let mut o = Overlay::new((640,720));
            helo_view::helmet(&mut o,&jet,&camera);
            assert!(o.projected_lines().count()>10);
            assert_eq!(o.projected_cards(),0);
        }
    }
}

use guns_app::{App, Land, wheels::{Wheels,save::DriveSave}};
use guns_core::{V3, button, key};
use guns_render::guns_world::{Map,maps};

struct Apron;
impl Land for Apron {
    fn height(&self, _: f64, _: f64) -> f64 { 0.0 }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 { 0.0 }
    fn map(&self) -> &'static Map { &maps::ALASKA }
    fn runways(&self) -> &[guns_app::runway::Runway] { guns_app::runways(self.map()) }
}

struct Visit {
    app: App,
    hand: DeviceInput,
    device: Device,
    frame: usize,
}

impl Visit {
    fn go(&mut self, forward: i32, side: i32, climb: i32, press: bool) {
        let mut h = self.hand;
        if self.device == Device::Remote { h.touching = guns_app::remote::TURNED; }
        let walk = self.app.driving().is_some_and(Wheels::is_walking);
        let action = match self.device {
            Device::Remote if walk => button::CLICK,
            Device::Remote => button::UP,
            Device::Keyboard => 0,
            _ => button::A,
        };
        if press {
            h.pressed = action;
            h.buttons = action;
            if self.device == Device::Keyboard { h.keys_pressed = key::ENTER; h.keys = key::ENTER; }
            h.touch = [0.0,-0.765];
        }
        match self.device {
            Device::Keyboard => {
                for (d,a,b) in [(forward,key::UP,key::DOWN),(side,key::RIGHT,key::LEFT),(climb,key::W,key::S)] {
                    h.keys |= if d>0 {a} else if d<0 {b} else {0};
                }
            }
            device => {
                h.left = [side as f32, forward as f32];
                match device {
                    Device::Pad => h.right[1] = climb as f32,
                    Device::Touch => h.triggers = [(-climb).max(0) as f32,climb.max(0) as f32],
                    _ => h.buttons |= if climb>0 {button::CLICK} else if climb<0 {button::PLAY_PAUSE} else {0},
                }
            }
        }
        self.frame += 1;
        self.app.advance(self.frame as f64/30.0,&h);
    }
    fn hold(&mut self, frames: usize, forward: i32, climb: i32) {
        for _ in 0..frames { self.go(forward,0,climb,false); }
    }
    fn press(&mut self) { self.go(0,0,0,true); }
    fn pos(&self) -> V3 { self.app.frame().player.pos }
}

/// A car beside the tail of the helicopter on the apron, its nose north.
fn beside() -> DriveSave {
    let (x,z) = guns_app::helo::Sortie::APRON;
    DriveSave { has_saved: true, at: [x+3.0,z-8.0], heading: 0.0, ..Default::default() }
}

fn visit(device: Device) {
    let save = beside();
    let mut app = App::new(Box::new(Apron), b"begun yes\n", false);
    app.fly_free();
    app.drive(Wheels::free_drive(&Apron,Some(&save)));
    app.set_shape((1280,720));
    let hand = DeviceInput { device: device as u32, pads: 1, ..Default::default() };
    let mut v = Visit { app,hand,device,frame:0 };
    v.hold(30,0,0);
    let car = v.pos();
    v.press();
    v.hold(6,0,0);
    assert!(v.app.driving().unwrap().is_walking(), "{device:?} {:?}",v.pos());
    for _ in 0..150 {
        if v.app.driving().unwrap().prompt()==Some(guns_app::words::TANDEM) { break; }
        v.hold(1,1,0);
    }
    v.press();
    assert_eq!(v.app.wants(),Some(Craft::Gunship),"{device:?} {:?} {car:?}",v.pos());
    v.app.arrives(Craft::Gunship,true);
    v.hold(20,0,0);
    let start = v.pos();
    v.hold(180,0,1);
    assert!(v.pos().y>10.0, "{device:?} {:?}",v.pos());
    v.hold(1300,1,0);
    v.hold(900,0,0);
    assert!((v.pos()-start).flat().length()>2000.0,"{device:?} {:?}",v.pos());

    v.hold(720,0,-1);
    v.hold(30,0,0);
    assert!(v.app.helicopter().unwrap().flight.helo.standing(), "{device:?} {:?}",v.pos());
    let mut yaw = v.app.frame().player.att.forward().heading();
    v.press();
    v.hold(15,0,0);
    let w = v.app.driving().unwrap();
    assert!(w.is_walking() && (w.car.pos-car).flat().length()<0.5);
    for _ in 0..19500 {
        let w = v.app.driving().unwrap();
        if w.prompt().is_some_and(|p| p.starts_with("DRIVE")) { break; }
        // Home along the open lane, north of the row of transports, and not through them.
        let person = w.person().unwrap().pos;
        let lane = guns_core::math::v3(-35_200.0,0.0,-6_436.0);
        let delta = if person.x > lane.x+2.0 { lane-person } else { car-person };
        let error = guns_core::math::wrap_pi(delta.heading()-yaw);
        if device == Device::Pad {
            let (s,c) = guns_core::math::sin_cos(error);
            v.go((1.42*c).round() as i32,(1.42*s).round() as i32,0,false);
        } else if error.abs() > 0.06 {
            let side = error.signum() as i32;
            v.go(0,side,0,false);
            yaw += side as f64 * 2.1 / 30.0;
        } else {
            v.hold(1,1,0);
        }
    }
    v.press();
    assert!(!v.app.driving().unwrap().is_walking(), "{device:?} {:?} {car:?}",v.pos());
}

#[test]
fn free_drive_visit() {
    for device in [Device::Pad,Device::Keyboard,Device::Remote,Device::Touch] { visit(device); }
}

#[test]
fn second_pad_steers_the_sight() {
    let mut app = App::new(Box::new(Apron), b"begun yes", false);
    app.fly_free();
    let mut time = 5.0;
    let mut advance = |app: &mut App, buttons: [u32;2], turn: f32| {
        let hands = [0,1].map(|i| guns_core::Held {
            id: i+1, model: 0,
            input: DeviceInput {
                device: Device::Pad as u32, pads: 1, pressed: buttons[i as usize], buttons: buttons[i as usize],
                right: [if i == 1 { turn } else { 0.0 },0.0], ..Default::default()
            },
        });
        time += 1.0/60.0;
        app.advance_all(time,&hands);
    };
    for _ in 0..10 { advance(&mut app,[0,0],0.0); }
    advance(&mut app,[button::UP,0],0.0);
    app.fly_to(Go::Turnagain,&DeviceInput::default());
    app.arrives(Craft::Gunship,true);
    for _ in 0..5 { advance(&mut app,[0,0],0.0); }
    advance(&mut app,[0,button::A],0.0);
    for _ in 0..30 { advance(&mut app,[0,0],0.9); }
    assert_eq!(app.panes(),2);
    let play = app.helicopter().unwrap();
    assert!(play.crew.is_none());
    assert_eq!(play.pilot,0);
    let jet = play.frame(&Apron).player;
    assert!(jet.surfaces.rotors.look[0] > 0.2);
    let wide = play.tandem_view(&jet,1).0;
    advance(&mut app,[0,button::A],0.0);
    let play = app.helicopter().unwrap();
    assert!(play.tandem_view(&jet,1).0.fov_y < wide.fov_y);
    assert_eq!(play.pilot,0);
}

#[test]
fn alaska_departures() {
    use guns_render::guns_world::{Ground,Pack,towns::Towns};
    use std::sync::Arc;

    let read = |ext: &str| std::fs::read(format!("{}/../../assets/world/alaska.{ext}",env!("CARGO_MANIFEST_DIR"))).unwrap();
    let ground = Ground::read(&Pack::open(&read("gwp")).unwrap()).unwrap();
    let land = guns_app::Terrain::new(Arc::new(ground),Some(Arc::new(Towns::read(&read("gwt")).unwrap())));
    for go in [Go::Turnagain,Go::TandemArm,Go::TandemRamp] {
        let sortie = go.sortie().unwrap();
        let (x,z) = sortie.from;
        if sortie.height > 0.0 {
            assert_eq!(land.height(x,z),0.0,"{go:?}");
        } else {
            assert!(!land.struck(V3 { x, y: land.height(x,z)+2.0, z },7.4));
        }
        let mut play = HeloPlay::new(sortie,Help::Steady,&land);
        let input = DeviceInput { device: Device::Pad as u32, right: [0.0,0.9], ..Default::default() };
        for _ in 0..1200 {
            play.read(&input,guns_core::DT);
            play.step(&land);
        }
        let jet = play.frame(&land).player;
        assert!(jet.alive && jet.agl > 10.0,"{go:?} {:?}",jet.pos);
    }
}

fn pads(first: DeviceInput, second: DeviceInput) -> [guns_core::Held; 2] {
    [first,second].map(|input| DeviceInput { device: Device::Pad as u32, pads: 2, ..input }).into_iter().enumerate()
        .map(|(i,input)| guns_core::Held { id: i as u32+1, model: 1, input }).collect::<Vec<_>>().try_into().unwrap()
}

/// Two who begin at the cars, take two of them, drive off together and stop, get out on their feet. Nobody climbs into the helicopter.
#[test]
fn two_who_stop_by_the_cars_get_out_on_their_feet() {
    let hand = |pressed: u32| DeviceInput { pressed, buttons: pressed, ..Default::default() };
    let gas = |right: f32| DeviceInput { triggers: [0.0,right], ..Default::default() };
    for driven in [6,12,24,36,48] {
        let mut app = App::new(Box::new(Apron), b"begun yes\n", false);
        app.set_shape((1280,720));
        app.open_base();
        let mut frame = 0;
        let mut go = |app: &mut App, n: usize, first: DeviceInput, second: DeviceInput| for k in 0..n {
            frame += 1;
            let once = |h: DeviceInput| DeviceInput { pressed: if k == 0 { h.pressed } else { 0 }, ..h };
            app.advance_all(f64::from(frame)/24.0,&pads(once(first),once(second)));
        };
        go(&mut app,8,hand(0),hand(0));
        go(&mut app,1,hand(0),hand(button::A));
        go(&mut app,6,hand(0),hand(0));
        go(&mut app,1,hand(button::A),hand(button::A));
        go(&mut app,24,hand(0),hand(0));
        go(&mut app,1,hand(0),hand(button::Y));
        go(&mut app,4,hand(0),hand(0));
        go(&mut app,driven,gas(0.85),gas(0.65));
        go(&mut app,72,hand(button::RB),hand(button::RB));
        let seated = |app: &App| {
            let w = app.driving().unwrap_or_else(|| panic!("after {driven} frames somebody flies"));
            [!w.is_walking(),w.companion().expect("two play").person().is_none()]
        };
        assert_eq!(seated(&app),[true;2],"after {driven} frames");
        let w = app.driving().unwrap();
        let at = [w.car.pos,w.companion().unwrap().car.pos];
        go(&mut app,1,hand(button::A),hand(button::A));
        go(&mut app,4,hand(0),hand(0));
        assert_eq!(app.wants(),None,"after {driven} frames, from {at:?}");
        assert_eq!(seated(&app),[false;2],"after {driven} frames, from {at:?}");
    }
}

/// Beside the helicopter the button belongs to an open list, and to the helicopter once the list is away.
#[test]
fn an_open_list_keeps_its_button_beside_the_helicopter() {
    let mut app = App::new(Box::new(Apron), b"begun yes\n", false);
    app.fly_free();
    app.drive(Wheels::free_drive(&Apron,Some(&beside())));
    app.set_shape((1280,720));
    let mut frame = 0;
    let mut go = |app: &mut App, pressed: u32, forward: f32| {
        frame += 1;
        let first = DeviceInput { pressed, buttons: pressed, left: [0.0,forward], ..Default::default() };
        app.advance_all(f64::from(frame)/30.0,&pads(first,Default::default()));
    };
    for _ in 0..30 { go(&mut app,0,0.0); }
    app.advance_all(1.05,&pads(Default::default(),DeviceInput { pressed: button::A, buttons: button::A, ..Default::default() }));
    for _ in 0..30 { go(&mut app,0,0.0); }
    assert_eq!(app.panes(),2);
    go(&mut app,button::A,0.0);
    for _ in 0..150 {
        if app.driving().unwrap().prompt()==Some(guns_app::words::TANDEM) { break; }
        go(&mut app,0,1.0);
    }
    assert_eq!(app.driving().unwrap().prompt(),Some(guns_app::words::TANDEM));
    for _ in 0..10 { go(&mut app,0,0.0); }
    go(&mut app,button::X,0.0);
    for _ in 0..10 { go(&mut app,0,0.0); }
    go(&mut app,button::A,0.0);
    go(&mut app,0,0.0);
    assert_eq!(app.wants(),None,"the helicopter took the button from the list");
    assert!(app.driving().unwrap().invitation().is_some(),"the list did not get the button");
    go(&mut app,button::B,0.0);
    for _ in 0..40 { go(&mut app,0,0.0); }
    assert!(app.driving().unwrap().invitation().is_none());
    go(&mut app,button::A,0.0);
    assert_eq!(app.wants(),Some(Craft::Gunship));
}

/// It is not driven or walked through.
#[test]
fn the_parked_helicopter_is_solid() {
    let (x,z) = guns_app::helo::Sortie::APRON;
    let save = DriveSave { has_saved: true, at: [x-16.0,z], heading: guns_core::units::deg(90.0), ..Default::default() };
    let mut app = App::new(Box::new(Apron), b"begun yes\n", false);
    app.fly_free();
    app.drive(Wheels::free_drive(&Apron,Some(&save)));
    for frame in 1..240 {
        app.advance(f64::from(frame)/60.0,&DeviceInput { device: Device::Pad as u32, pads: 1, triggers: [0.0,0.5], ..Default::default() });
        let at = app.driving().unwrap().car.pos;
        assert!(at.x < x+1.0 || (at.z-z).abs() > 6.0,"the car drove through it: {at:?}");
    }
}
