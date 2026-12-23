//! Training fights: the parts by themselves, with anything on the other side, and the whole of it as people fly it.

use guns_app::duel::{Circle, End, Fighter, Level, Other, Place, Round, Rules, Sight, Start};
use guns_app::mission::Stage;
use guns_app::mission::duel::{HALO, HIM, YOU};
use guns_app::scripted::{Player, Skill};
use guns_app::wing::Person;
use guns_app::{App, Glass, Go, Land, Page, Plain};
use guns_core::units::{KT, deg, to_kt};
use guns_core::{DT, Device, DeviceInput, V3, button, key, v3};
use guns_flight::Handling;
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

/// Two of anything, over flat ground, until it is over.
fn fight(a: &mut dyn Other, b: &mut dyn Other, rules: &Rules, mut each: impl FnMut([&Person; 2])) -> Round {
    let mut round = Round::default();
    loop {
        let [one, two] = [a.person(&Plain), b.person(&Plain)];
        each([&one, &two]);
        let both = [Sight::of(&one.frame), Sight::of(&two.frame)];
        if round.step(rules, &both, both.map(|s| s.pos.y)).is_some() {
            return round;
        }
        a.step(&both[1], rules, &Plain);
        b.step(&both[0], rules, &Plain);
    }
}

fn fighter(pos: V3, heading: f64, level: Level) -> Box<dyn Other> {
    Fighter::bring(&Start { pos, way: V3::from_heading(deg(heading), 0.0), cas: 350.0 * KT, level, law: Handling::Corrected })
}

/// Somebody slow that goes round and round and minds nobody. This is all that another kind of thing in the air needs.
struct Drone(Person, f64);
impl Other for Drone {
    fn step(&mut self, _: &Sight, _: &Rules, _: &dyn Land) {
        let vel = self.0.spot.vel;
        let vel = V3::from_heading(vel.heading() + self.1 * DT, 0.0) * vel.length();
        (self.0.spot.vel, self.0.spot.pos) = (vel, self.0.spot.pos + vel * DT);
        (self.0.frame.vel, self.0.frame.pos) = (vel, self.0.spot.pos);
        self.0.frame.att = guns_core::Quat::look(vel, V3::UP);
    }
    fn person(&self, _: &dyn Land) -> Person {
        self.0
    }
}

#[test]
fn a_slow_drone_is_caught_and_a_place_beside_somebody_can_be_held() {
    let mut a = fighter(v3(0.0, 4_000.0, 0.0), 0.0, HALO.rungs[0].skill);
    let mut like = fighter(v3(400.0, 4_300.0, 3_000.0), 90.0, HALO.rungs[0].skill).person(&Plain);
    like.spot.vel = V3::RIGHT * 80.0;
    let mut drone = Drone(like, 0.03);
    // From in front is as good as from behind, for something that does not look back.
    let rules = Rules { circle: Circle { head_on: 0.0, ..HALO.rules.circle }, ..HALO.rules };
    let round = fight(a.as_mut(), &mut drone, &rules, |_| {});
    assert_eq!(round.ended, Some(End::Held(0)), "{round:?}");
    // The same rule, about a place and not about an aircraft.
    let me = Sight { pos: V3::ZERO, vel: V3::FORWARD, nose: V3::FORWARD };
    let place = Sight { pos: v3(2.0, 0.0, 60.0), ..me };
    let mut hold = guns_app::duel::Hold::default();
    let five = Circle { half: 8.0, reach: 100.0, holds: 5.0, head_on: 0.0 };
    assert_eq!((1..).find(|_| hold.step(&five, &me, &place)), Some(600));
}

/// Whoever is better wins, from anywhere that is fair, and nobody does what the jet cannot.
#[test]
fn a_better_one_beats_a_worse_one_within_what_the_jet_can_do() {
    let skills: Vec<Level> = [0, 3, 5, 7].map(|i| HALO.rungs[i].skill).to_vec();
    let (mut won, mut lost) = (0, 0);
    let mut worst = [0.0f64; 3];
    for low in 0..4 {
        for high in low + 1..4 {
            for place in [HALO.rungs[1].place, HALO.rungs[2].place] {
                let start = v3(0.0, 3_600.0, 0.0);
                let (pos, way) = place.from(start, V3::FORWARD);
                let mut a = fighter(start, 0.0, skills[high]);
                let mut b = Fighter::bring(&Start { pos, way, cas: 350.0 * KT, level: skills[low], law: Handling::Corrected });
                let round = fight(a.as_mut(), b.as_mut(), &HALO.rules, |both| {
                    for p in both {
                        worst = [worst[0].max(p.frame.g), worst[1].max(p.frame.mach), worst[2].max(p.frame.alpha)];
                        assert!(p.frame.alive && p.spot.pos.is_finite());
                    }
                });
                println!("{high} against {low} from {:.0}: {:?} after {:.0} s", place.turned, round.ended, round.time);
                won += u32::from(round.ended == Some(End::Held(0)));
                lost += u32::from(round.ended == Some(End::Held(1)));
            }
        }
    }
    println!("won {won} lost {lost}; most G, Mach, angle of attack {worst:?}");
    assert!(won >= 6 && lost == 0, "{won} {lost}");
    assert!(worst[0] < 9.3 && worst[1] < 1.6, "{worst:?}");
}

fn app(more: &str) -> App {
    static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
    let ground = GROUND.get_or_init(|| {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/alaska.gwp")).unwrap();
        Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
    });
    let mut app = App::new(Box::new(ground.clone()), format!("begun yes\nview chase\n{more}").as_bytes(), false);
    app.fly_to(Go::Duel, &DeviceInput::default());
    assert!(app.run().is_some_and(|r| r.duel().is_some()));
    app
}

/// Until the result is there, or whoever it is has flown into the ground. Returns how it ended.
fn flown(app: &mut App, time: &mut f64, mut hands: impl FnMut(&App) -> DeviceInput) -> Option<End> {
    let from = *time;
    while app.run().unwrap().stage != Stage::Done {
        *time += 1.0 / 60.0;
        let input = hands(app);
        app.advance(*time, &input);
        assert!(*time - from < 120.0, "under two minutes: {:?}", app.run().unwrap().duel().unwrap().round);
        if !app.frame().player.alive {
            return None;
        }
        let him = app.run().unwrap().duel().unwrap().other().map(|o| o.person(&Plain).frame);
        for jet in him.iter().chain([&app.frame().player]) {
            assert!(jet.g < 9.6 && jet.mach < 1.7, "{} G, Mach {}, {:.0} kt", jet.g, jet.mach, to_kt(jet.cas));
        }
    }
    app.run().unwrap().duel().unwrap().round.ended
}

/// The press after the result.
fn again(app: &mut App, device: Device, time: &mut f64) {
    for i in 0..50 {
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
    let run = app.run().unwrap();
    assert!(run.stage == Stage::Fly && app.page() == Page::Flying, "one press and it is on again");
}

/// Whatever is in his hands, somebody ordinary has the first one by his third try, and the next one is then another.
#[test]
fn an_ordinary_player_wins_the_first_within_three() {
    for (device, easy) in [(Device::Pad, true), (Device::Keyboard, true), (Device::Touch, true), (Device::Remote, true), (Device::Pad, false), (Device::Keyboard, false)] {
        for skill in [Skill::First, Skill::Regular] {
            let mut app = app(if easy { "flying easy" } else { "flying stick" });
            if device == Device::Touch {
                app.set_glass(Some(Glass { tall: 390.0, edges: [47.0, 0.0, 47.0, 21.0] }));
                app.set_shape((844, 390));
            }
            let mut time = 1_000.0;
            let mut ends = Vec::new();
            for _ in 0..6 {
                let mut player = Player::new(device, skill);
                player.easy = easy;
                let end = flown(&mut app, &mut time, |a| player.input(a, 1.0 / 60.0));
                let round = &app.run().unwrap().duel().unwrap().round;
                ends.push((end, round.time as u32));
                if end.is_none() {
                    break;
                }
                again(&mut app, device, &mut time);
            }
            println!("{device:?} easy {easy} {skill:?}: {ends:?}, {} won", app.run().unwrap().duel().unwrap().won);
            let first = ends.iter().position(|(e, _)| *e == Some(End::Held(YOU)));
            assert!(first.is_some_and(|n| n < 3), "{device:?} {skill:?} {ends:?}");
            // And nobody is left at the second.
            assert!(app.run().unwrap().duel().unwrap().won > 2, "{device:?} {skill:?} {ends:?}");
        }
    }
}

/// Once he has touched something it begins, and then he only sits there.
#[test]
fn whoever_does_nothing_loses() {
    for won in 0..3 {
        let mut app = app(&format!("flying easy\nbest halo 0 {won}.0"));
        assert_eq!(app.run().unwrap().duel().unwrap().won, won);
        let mut time = 1_000.0;
        let mut n = 0;
        let end = flown(&mut app, &mut time, |_| {
            n += 1;
            DeviceInput { device: Device::Pad as u32, pads: 1, pressed: if n == 3 { button::Y } else { 0 }, ..Default::default() }
        });
        println!("{won}: {end:?} after {:.0} s", app.run().unwrap().duel().unwrap().round.time);
        assert_eq!(end, Some(End::Held(HIM)));
        again(&mut app, Device::Pad, &mut time);
        assert_eq!(app.run().unwrap().duel().unwrap().won, won, "the same one again");
    }
}

#[test]
fn the_same_hands_fly_the_same_fight() {
    let once = || {
        let mut app = app("flying easy");
        let mut player = Player::new(Device::Pad, Skill::Regular);
        let end = flown(&mut app, &mut 1_000.0, |a| player.input(a, 1.0 / 60.0));
        let him = app.run().unwrap().duel().unwrap().other().unwrap().person(&Plain).spot;
        (end, app.frame().player.pos, him.pos, him.vel)
    };
    assert_eq!(once(), once());
}

/// What is won is kept, and too low or too near is said and is nobody's.
#[test]
fn a_win_is_kept_and_low_is_called() {
    let mut app = app("flying easy");
    let mut time = 1_000.0;
    let end = flown(&mut app, &mut time, |a| DeviceInput {
        device: Device::Keyboard as u32,
        keys: if a.frame().player.vel.elevation() > -0.5 { key::UP } else { 0 },
        ..Default::default()
    });
    assert_eq!(end, Some(End::TooLow(YOU)));
    assert_eq!(app.run().unwrap().duel().unwrap().won, 0);
    let place = Place { ahead: 100.0, right: 50.0, above: 10.0, turned: 90.0, knots: 300.0 };
    let (at, way) = place.from(V3::ZERO, V3::RIGHT);
    assert!((at - v3(100.0, 10.0, -50.0)).length() < 1e-6 && (way - -V3::FORWARD).length() < 1e-6, "{at:?} {way:?}");
}
