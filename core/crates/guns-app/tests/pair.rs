//! Two people in two jets on one screen: every pair of hands, good and bad, and then they change about.

use guns_app::pair::{LEAD, WING};
use guns_app::mission::rejoin::{Part, Verdict, most};
use guns_app::scripted::{Player, Skill};
use guns_app::{App, Go, Page};
use guns_core::units::to_kt;
use guns_core::{Device, DeviceInput, Held, button, key};
use guns_render::guns_world::{Ground, Pack};
use std::sync::{Arc, OnceLock};

struct Person {
    id: u32,
    device: Device,
    skill: Skill,
    easy: bool,
    player: Player,
    connected: bool,
    pressing: u32,
    contrary: bool,
    idle: bool,
    holding: u32,
    enters: bool,
}

impl Person {
    fn new(id: u32, device: Device, skill: Skill, easy: bool) -> Person {
        Person { id, device, skill, easy, player: hands(device, skill, easy), connected: true, pressing: 0, contrary: false, idle: false, holding: 0, enters: false }
    }
}
fn hands(device: Device, skill: Skill, easy: bool) -> Player {
    let mut p = Player::new(device, skill);
    p.easy = easy;
    p
}

struct Sofa {
    app: App,
    time: f64,
    people: Vec<Person>,
}

impl Sofa {
    fn new(people: Vec<Person>) -> Sofa {
        static GROUND: OnceLock<Arc<Ground>> = OnceLock::new();
        let ground = GROUND.get_or_init(|| {
            let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/world/world.gwp")).unwrap();
            Arc::new(Ground::read(&Pack::open(&bytes).unwrap()).unwrap())
        });
        // Those who join have easy flying unless they ask for something else. The first says so in the settings.
        let first = if people[0].easy { "flying easy" } else { "flying stick" };
        let app = App::new(Box::new(ground.clone()), format!("begun yes\nview chase\n{first}").as_bytes(), false);
        let mut s = Sofa { app, time: 1_000.0, people };
        s.pictures(3);
        s.press(0, button::L3 | button::UP);
        s.app.fly_to(Go::Pair, &DeviceInput::default());
        for i in 1..s.people.len() {
            s.press(i, button::A | button::CLICK);
        }
        s
    }
    fn pictures(&mut self, n: u32) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            let mut held = Vec::new();
            for p in self.people.iter_mut().filter(|p| p.connected) {
                let mut input = DeviceInput { device: p.device as u32, pads: 1, ..Default::default() };
                let place = self.app.place_of(p.id);
                if let (Some(pair), Some(place)) = (self.app.pair(), place)
                    && let Some(ship) = pair.ship_of(place)
                    && self.app.page() == Page::Flying
                    && !pair.is_done()
                    && !p.idle
                {
                    input = p.player.of_two(pair, ship, 1.0 / 60.0);
                }
                if p.contrary {
                    input.left = [0.75, 0.0];
                }
                let b = std::mem::take(&mut p.pressing);
                input.buttons |= p.holding;
                if p.enters {
                    (input.keys, input.keys_pressed) = (input.keys | key::ENTER, key::ENTER);
                }
                (input.pressed, input.buttons) = (input.pressed | b, input.buttons | b);
                held.push(Held { id: p.id, model: 3, input });
            }
            self.app.advance_all(self.time, &held);
        }
    }
    fn press(&mut self, who: usize, b: u32) {
        self.people[who].pressing = b;
        self.pictures(2);
    }
    /// Until it is over. Returns how many seconds it took.
    fn round(&mut self) -> f64 {
        for p in &mut self.people {
            p.player = hands(p.device, p.skill, p.easy);
        }
        let from = self.time;
        let p = self.app.pair().unwrap();
        let speaks = p.lead.is_some_and(|i| self.people[i].skill == Skill::Expert);
        while !self.app.pair().unwrap().is_done() {
            self.pictures(1);
            // A leader who has done this before reads the figure on his half and says it. They sit beside each other.
            let p = self.app.pair().unwrap();
            let r = p.rules();
            let faster = p.ships[WING].player().cas - p.ships[LEAD].player().cas;
            let too_fast = r.part == Part::Coming && r.now > 2.0 && p.ships[WING].shown.wing.distance > 250.0 && faster > most(r.off());
            if let Some(i) = p.wing {
                self.people[i].player.told = speaks && (too_fast || self.people[i].player.told && r.part == Part::Coming && faster > 8.0);
            }
            assert_eq!(self.app.note(), None, "nothing over the middle of both halves");
            let p = self.app.pair().unwrap();
            assert!(p.crashed.is_none(), "{:?} after {:.0} s", p.ships.each_ref().map(|s| s.flight.fault), self.time - from);
            assert!(self.time - from < 240.0, "{:?} {:?}", p.rules().part, p.ships[WING].shown.wing);
        }
        self.time - from
    }
}

#[test]
fn two_people_join_and_change_about() {
    use {Device::*, Skill::*};
    let (mut well, mut told, mut silent) = (0, (0, 0), (0, 0));
    for (a, b) in [
        ((Pad, Expert, true), (Pad, Expert, true)),
        ((Pad, First, true), (Pad, First, true)),
        ((Pad, Expert, false), (Pad, First, true)),
        ((Remote, First, true), (Pad, Expert, true)),
        ((Keyboard, Expert, true), (Pad, First, true)),
    ] {
        let mut s = Sofa::new(vec![Person::new(1, a.0, a.1, a.2), Person::new(2, b.0, b.1, b.2)]);
        assert_eq!((s.app.pair().unwrap().lead, s.app.pair().unwrap().wing), (Some(0), Some(1)));
        for go in 0..4 {
            let took = s.round();
            let p = s.app.pair().unwrap();
            let (r, st) = (p.rules(), p.steady);
            println!(
                "{a:?} and {b:?}, {go}, {:?} leads: {:?} in {took:.0} s, {:.0} kt where {:.0} is the most; he held {:.0} to {:.0} degrees, {:.0} to {:.0} knots",
                p.lead, r.verdict(), to_kt(r.closing.speed), to_kt(r.closing.most), st.bank[0], st.bank[1], st.knots[0], st.knots[1]
            );
            // What the end shows of how fast he came, from as far out as he began.
            let marks: Vec<_> = r.marks.iter().filter(|m| m.from > 0.0).map(|m| (m.from as i32, to_kt(m.speed) as i32)).collect();
            assert!(!marks.is_empty() && marks.is_sorted_by(|a, b| a.0 > b.0), "{marks:?}");
            assert!(go % 2 == 0 || marks[0].1 > 50, "every second go comes in too fast: {marks:?}");
            assert!(p.run().speech.showing().is_none(), "two people say it themselves");
            // Too fast, and told so in time or left to find out.
            if go % 2 == 1 {
                let spoken = [a, b][p.lead.unwrap()].1 == Expert;
                let (well, all) = if spoken { &mut told } else { &mut silent };
                (*well, *all) = (*well + u32::from(matches!(r.verdict(), Verdict::WentPast | Verdict::Joined)), *all + 1);
            }
            well += u32::from(matches!(r.verdict(), Verdict::Joined | Verdict::WentPast));
            assert!((20.0..180.0).contains(&took));
            let lead = p.lead;
            s.pictures(80);
            s.press(0, button::A | button::CLICK);
            let p = s.app.pair().unwrap();
            assert!(!p.is_done() && p.wing == lead, "they change about");
        }
    }
    println!("{well} of 20 flown well. Too fast and told so: {} of {}. Not told: {} of {}", told.0, told.1, silent.0, silent.1);
    assert!(told.0 + 1 >= told.1, "it goes well when the leader speaks: {told:?}");
    assert!(well >= 14, "{well}");
}

#[test]
fn both_see_the_same_sky() {
    let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::Expert, true), Person::new(2, Device::Pad, Skill::Expert, true)]);
    s.pictures(600);
    let p = s.app.pair().unwrap();
    let [lead, wing] = [LEAD, WING].map(|i| p.ships[i].frame());
    assert_eq!(p.panes(), [LEAD, WING], "the first has the upper half");
    // Each has the other where he was at the start of the tick.
    for (a, b) in [(lead, wing), (wing, lead)] {
        assert_eq!(a.others.len(), 1);
        assert!((a.others[0].pos - b.player.pos).length() < 2.5, "{:?}", a.others[0].pos - b.player.pos);
    }
}

#[test]
fn a_battery_dies_and_the_computer_flies_on() {
    for who in [0, 1] {
        let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::Expert, true), Person::new(2, Device::Pad, Skill::Expert, true)]);
        s.pictures(60 * 15);
        s.people[who].connected = false;
        s.pictures(60 * 10);
        assert_eq!(s.app.page(), Page::Flying);
        // The turn goes on as it was.
        let bank = s.app.pair().unwrap().ships[LEAD].player().att.heading_pitch_bank().2.abs();
        assert!((bank.to_degrees() - 30.0).abs() < 3.0, "{who}: {bank}");
        s.people[who].connected = true;
        s.round();
    }
}

#[test]
fn one_person_has_the_whole_screen_in_either_jet() {
    let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::Expert, true)]);
    for _ in 0..2 {
        assert_eq!(s.app.panes(), 1);
        let leads = s.app.pair().unwrap().lead;
        println!("alone, leading {leads:?}: {:.0} s", s.round());
        s.pictures(80);
        s.press(0, button::A);
    }
}

#[test]
fn the_same_presses_give_the_same_flight() {
    let fly = || {
        let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::First, true), Person::new(2, Device::Pad, Skill::Expert, false)]);
        s.pictures(60 * 30);
        s.app.pair().unwrap().ships.each_ref().map(|s| [s.flight.jet.pos.x.to_bits(), s.flight.jet.pos.y.to_bits(), s.flight.jet.vel.z.to_bits()])
    };
    assert_eq!(fly(), fly());
}

#[test]
fn with_three_the_one_who_waited_gets_in() {
    let person = |id| Person::new(id, Device::Pad, Skill::Expert, true);
    let mut s = Sofa::new(vec![person(1), person(2), person(3)]);
    let mut had = Vec::new();
    for _ in 0..3 {
        let p = s.app.pair().unwrap();
        assert_eq!(s.app.panes(), 2, "two jets, whoever waits");
        had.push((p.lead.unwrap(), p.wing.unwrap()));
        s.round();
        s.pictures(80);
        s.press(2, button::A);
    }
    assert_eq!(had, [(0, 1), (1, 2), (2, 0)]);
}

/// He was told left and goes right, as people do. Then right it is.
#[test]
fn a_leader_may_turn_the_other_way() {
    let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::Expert, true), Person::new(2, Device::Pad, Skill::Expert, true)]);
    let told = s.app.pair().unwrap().rules().turns_right();
    s.people[0].contrary = true;
    s.pictures(60 * 6);
    assert_ne!(s.app.pair().unwrap().rules().turns_right(), told);
    s.people[0].contrary = false;
    s.round();
}

#[test]
fn the_menu_is_about_whoever_opened_it() {
    let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::Expert, true), Person::new(2, Device::Pad, Skill::Expert, true)]);
    s.pictures(60);
    s.press(1, button::MENU);
    assert_eq!((s.app.page(), s.app.chooser()), (Page::Paused, 1));
}

/// Nobody has to press or say anything for it to begin: the leader turns. The one who joins is not shown how fast it looks, and
/// when nobody has told him he finds out late.
#[test]
fn it_begins_when_the_leader_turns() {
    let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::Expert, true), Person::new(2, Device::Pad, Skill::Expert, true)]);
    for p in &mut s.people {
        p.idle = true;
    }
    s.app.fly_to(Go::Pair, &DeviceInput::default());
    s.pictures(60 * 3);
    let rules = |s: &Sofa| (s.app.pair().unwrap().rules().has_begun(), s.app.pair().unwrap().rules().now);
    assert_eq!(rules(&s), (false, 0.0), "they fly straight on");
    s.people[0].idle = false;
    s.pictures(60 * 3);
    assert!(rules(&s).0 && rules(&s).1 > 0.5);
    // And whoever waits for ever is joined as he goes.
    s.people[0].idle = true;
    s.app.fly_to(Go::Pair, &DeviceInput::default());
    s.pictures(60 * 13);
    assert!(rules(&s).0);
}

/// Each has two to four things to try, one at a time, with whatever they hold. Doing them is what ends it, and nobody is
/// asked twice for the same seat.
#[test]
fn each_seat_has_a_few_things_to_try_once() {
    for (a, b) in [(Device::Pad, Device::Remote), (Device::Keyboard, Device::Pad)] {
        let mut s = Sofa::new(vec![Person::new(1, a, Skill::Expert, true), Person::new(2, b, Skill::Expert, true)]);
        s.pictures(1);
        for place in 0..2 {
            assert!((2..=4).contains(&s.app.tries_together(place).unwrap().marks().len()));
        }
        for round in 0..4 {
            // The scripted two never look round, so each of them does it once by hand.
            for p in &mut s.people {
                (p.idle, p.holding) = (true, button::A | button::CLICK);
                p.enters = p.device == Device::Keyboard;
            }
            s.pictures(45);
            for p in &mut s.people {
                (p.idle, p.holding, p.enters) = (false, 0, false);
            }
            s.round();
            for place in 0..2 {
                assert!(s.app.tries_together(place).is_none_or(|p| p.now().is_none()), "{a:?} {b:?} {round} {place}: {:?}", s.app.tries_together(place));
            }
            s.pictures(80);
            s.people[0].pressing = button::A | button::CLICK;
            s.people[0].enters = a == Device::Keyboard;
            s.pictures(2);
            s.people[0].enters = false;
            if round > 0 {
                assert!((0..2).all(|i| s.app.tries_together(i).is_none()), "nobody is asked twice");
            }
        }
        // What the first person has done is kept for the next time.
        let kept = s.app.unsaved().unwrap();
        assert!(kept.contains("lead") && kept.contains("two"), "{kept}");
    }
}

#[test]
fn tv_jets_start_with_matching_stick_settings() {
    for easy in [false, true] {
        let mut s = Sofa::new(vec![Person::new(1, Device::Pad, Skill::Expert, easy), Person::new(2, Device::Pad, Skill::Expert, easy)]);
        s.app.set_far(true);
        s.app.fly_to(Go::Pair, &DeviceInput::default());
        s.pictures(2);
        assert_eq!(&s.app.pair().unwrap().easy[..2], &[easy; 2]);
    }
}
