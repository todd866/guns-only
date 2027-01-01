//! Two to four people on one couch, each with something in their hands, pick a rescuer up out of the water. They look at the picture and
//! act on it late and roughly, as people do.

use guns_app::crew::guests::{Person, Skill};
use guns_app::crew::{CALLS, Crew, Role, SWING, Step};
use guns_app::runway::Runway;
use guns_app::{Craft, App, Go, Land, Page};
use guns_core::{Device, DeviceInput, Held, V3, button};

struct Field;
impl Land for Field {
    fn height(&self, _: f64, _: f64) -> f64 {
        0.0
    }
    fn ceiling(&self, _: f64, _: f64, _: f64) -> f64 {
        0.0
    }
    fn runways(&self) -> &[Runway] {
        &[Runway { threshold: V3::ZERO, heading: 0.0, length: 2_800.0, width: 45.0, break_left: true, circuit: 457.0 }]
    }
}

struct Sofa {
    app: App,
    time: f64,
    people: Vec<Person>,
}

impl Sofa {
    fn new(people: Vec<Person>) -> Sofa {
        let mut app = App::new(Box::new(Field), b"begun yes", false);
        app.fly_free();
        let mut out = Sofa { app, time: 5.0, people };
        out.pictures(10);
        // Whoever starts the game is the first.
        out.press(0, button::UP);
        out.app.fly_to(Go::Crew, &DeviceInput::default());
        assert_eq!(out.app.wants(), Some(Craft::Heron));
        out.app.arrives(Craft::Heron, true);
        out.pictures(5);
        for i in 1..out.people.len() {
            out.press(i, button::A | button::CLICK);
        }
        out
    }
    fn pictures(&mut self, n: u32) {
        for _ in 0..n {
            self.time += 1.0 / 60.0;
            let app = &self.app;
            let held: Vec<Held> = self.people.iter_mut().filter(|p| p.connected).map(|p| p.held(app)).collect();
            self.app.advance_all(self.time, &held);
        }
    }
    fn press(&mut self, who: usize, b: u32) {
        self.people[who].pressing = b;
        self.pictures(3);
    }
    fn crew(&self) -> &Crew {
        self.app.helicopter().unwrap().crew.as_ref().unwrap()
    }
    /// Until it has come this far. Returns the seconds it took.
    fn until(&mut self, step: Step) -> f64 {
        let from = self.time;
        let (mut said, trace) = (0, std::env::var_os("TRACE").is_some());
        while self.crew().step < step {
            self.pictures(1);
            let play = self.app.helicopter().unwrap();
            if trace && (self.crew().voice.log.len() != said || ((self.time * 60.0) as u32).is_multiple_of(300)) {
                let (c, f, g) = (self.crew(), &play.flight, Crew::gap(&play.flight));
                said = c.voice.log.len();
                println!("{:6.1} {:?} {:5.1} ahead {:5.1} right {:5.1} up, cable {:4.1} swing {:4.1}, {}: {}", self.time - from, c.step, g.ahead, g.right, f.helo.height, f.winch.out, f.winch.swing(&f.helo).to_degrees(), c.door, c.voice.log.last().map_or("", |s| s));
            }
            assert!(play.flight.crashed.is_none(), "{:?} after {:.0} s", play.flight.helo.broken, self.time - from);
            assert!(self.time - from < 300.0, "only at {:?}", self.crew().step);
        }
        self.time - from
    }
}

fn two(a: (Device, Skill), b: (Device, Skill)) -> Sofa {
    Sofa::new(vec![Person::new(11, a.0, a.1), Person::new(12, b.0, b.1)])
}

#[test]
fn two_people_bring_up_all_three_with_anything_in_their_hands() {
    use {Device::*, Skill::*};
    for (a, b) in [
        ((Pad, Careful), (Pad, Careful)),
        ((Pad, Rough), (Pad, Careful)),
        ((Pad, Listens), (Pad, Careful)),
        ((Pad, Careful), (Remote, Careful)),
        ((Remote, Careful), (Pad, Careful)),
        ((Keyboard, Careful), (Pad, Careful)),
    ] {
        let mut s = two(a, b);
        assert_eq!((s.crew().role(0), s.crew().role(1)), (Some(Role::Pilot), Some(Role::Winch)), "{a:?} {b:?}");
        let took = s.until(Step::Done);
        println!("{a:?} flies, {b:?} on the hoist: {took:.0} s, widest swing {:.0} degrees", s.crew().swing);
        assert_eq!(s.crew().made.count_ones(), CALLS.len() as u32, "{:#?}", s.crew().voice.log);
        assert!(!s.crew().hasty && s.crew().swing < SWING[1] + 3.0);
        // The next time they sit in each other's seats.
        s.pictures(90);
        s.press(1, button::A | button::CLICK);
        assert_eq!((s.crew().role(0), s.crew().role(1), s.crew().step), (Some(Role::Winch), Some(Role::Pilot), Step::Final));
    }
}

/// Everything that is said by the book, in the book's order, and every direction closed before the next.
#[test]
fn it_goes_by_the_book() {
    let mut s = two((Device::Pad, Skill::Listens), (Device::Pad, Skill::Careful));
    s.until(Step::Done);
    s.pictures(180);
    let log = &s.crew().voice.log;
    let mut from = 0;
    for words in [
        "PILOT: We are on final approach.",
        "HOIST OPERATOR: Copy final approach. I have the target area in sight.",
        "HOIST OPERATOR: Forward",
        "HOIST OPERATOR: Stop your",
        "HOIST OPERATOR: Hook's on the way down.",
        "HOIST OPERATOR: The hook is in the rescuer's hand.",
        "RESCUER: One hand circling above the head.",
        "HOIST OPERATOR: The load is centered. I am taking tension to the wire.",
        "HOIST OPERATOR: You have the load. How's your power?",
        "PILOT: Power is good.",
        "HOIST OPERATOR: Getting the secondary.",
        "RESCUER: One hand circling above the head.",
        "HOIST OPERATOR: The load is coming up and flying well.",
        "HOIST OPERATOR: The load is at the door.",
        "HOIST OPERATOR: The load is on safety.",
    ] {
        let at = log[from..].iter().position(|l| l.starts_with(words));
        from += at.unwrap_or_else(|| panic!("{words}: {log:#?}")) + 1;
    }
    let mut open: Option<String> = None;
    for line in log.iter().filter_map(|l| l.strip_prefix("HOIST OPERATOR: ")) {
        let way = ["Forward", "Aft", "Left", "Right"].into_iter().find(|w| line.starts_with(&format!("{w} ")));
        if let Some(way) = way {
            assert!(open.is_none() || open.as_deref() == Some(way), "{log:#?}");
            open = Some(way.to_string());
        } else if let Some(way) = line.strip_prefix("Stop your ") {
            assert_eq!(open.take().map(|o| o.to_lowercase() + "."), Some(way.to_string()));
        }
    }
    println!("{log:#?}");
}

/// He is seen on the water until the cable takes him, and is clear of it, by less than ten feet, when the power is asked for.
#[test]
fn he_is_out_of_the_water_when_the_power_is_asked_for() {
    let mut s = two((Device::Pad, Skill::Careful), (Device::Pad, Skill::Careful));
    let strop = |s: &Sofa| {
        let p = s.app.frame().player;
        p.pos.y + p.att.rotate(p.surfaces.rotors.rider.map(|r| V3 { x: r[0].into(), y: r[1].into(), z: r[2].into() }).unwrap()).y
    };
    s.until(Step::Hand);
    while s.crew().step < Step::Asked {
        s.pictures(1);
        assert!(strop(&s) > 1.1, "{:.1} m above the water", strop(&s));
    }
    let up = (strop(&s) - 1.2) / 0.3048;
    assert!((2.0..10.0).contains(&up), "{up:.1} feet");
    s.until(Step::Second);
    let up = (strop(&s) - 1.2) / 0.3048;
    assert!((2.0..10.0).contains(&up), "{up:.1} feet");
}

#[test]
fn one_person_and_the_computer_in_either_seat() {
    for (skill, winch) in [(Skill::Careful, false), (Skill::Rough, false), (Skill::Careful, true)] {
        let mut s = Sofa::new(vec![Person::new(11, Device::Pad, skill)]);
        if winch {
            s.press(0, button::Y);
            assert_eq!(s.crew().role(0), Some(Role::Winch));
        }
        let took = s.until(Step::Done);
        println!("alone, {skill:?}, on the hoist {winch}: {took:.0} s, widest swing {:.0} degrees", s.crew().swing);
        assert_eq!(s.crew().made.count_ones(), CALLS.len() as u32);
    }
}

#[test]
fn an_operator_who_is_asleep_is_helped_and_a_pilot_who_is_asleep_hurts_nobody() {
    let mut s = two((Device::Pad, Skill::Careful), (Device::Pad, Skill::Asleep));
    println!("nobody awake at the hoist: {:.0} s", s.until(Step::Done));
    let mut s = two((Device::Pad, Skill::Asleep), (Device::Pad, Skill::Careful));
    s.pictures(60 * 120);
    assert!(s.app.helicopter().unwrap().flight.crashed.is_none());
}

#[test]
fn a_battery_dies_with_somebody_on_the_cable() {
    for who in [0, 1] {
        let mut s = two((Device::Pad, Skill::Careful), (Device::Pad, Skill::Careful));
        s.until(Step::Lift);
        s.people[who].connected = false;
        s.pictures(30);
        assert_eq!(s.app.page(), Page::Flying, "nobody else has to stop");
        assert_eq!((s.crew().flown_by_computer(), s.crew().winched_by_computer()), (who == 0, who == 1));
        s.until(Step::Up);
        s.people[who].connected = true;
        s.pictures(3);
        assert!(!s.crew().flown_by_computer() && !s.crew().winched_by_computer());
        s.until(Step::Done);
    }
    // When nobody is left it waits.
    let mut s = two((Device::Pad, Skill::Careful), (Device::Pad, Skill::Careful));
    s.people.iter_mut().for_each(|p| p.connected = false);
    s.pictures(2);
    assert_eq!(s.app.page(), Page::Paused);
}

#[test]
fn seats_change_only_when_both_say_so() {
    let mut s = two((Device::Pad, Skill::Asleep), (Device::Remote, Skill::Asleep));
    s.press(0, button::Y);
    assert_eq!(s.crew().role(0), Some(Role::Pilot));
    assert!(s.crew().offer.is_some());
    // With a remote the other finds it in the menu.
    s.press(1, button::MENU);
    choose(&mut s, "seats");
    assert_eq!((s.crew().role(0), s.crew().role(1)), (Some(Role::Winch), Some(Role::Pilot)));
    // One who offers and hears nothing keeps it.
    s.press(0, button::Y);
    s.pictures(60 * 9);
    assert!(s.crew().offer.is_none() && s.crew().role(1) == Some(Role::Pilot));
}

/// The second person goes to a line of the menu.
fn choose(s: &mut Sofa, name: &str) {
    // With the ring and the middle alone: the seats and leaving are one line of settings now.
    for step in s.app.way(name) {
        s.press(1, if step.is_choose() { button::A } else { step.button() });
    }
}

#[test]
fn anybody_opens_the_menu_and_has_their_own_help() {
    use guns_flight::helo::Help;
    let mut s = two((Device::Pad, Skill::Asleep), (Device::Pad, Skill::Asleep));
    s.press(1, button::MENU);
    assert_eq!(s.app.page(), Page::Paused);
    // This line is the help of whoever presses it.
    choose(&mut s, "helicopterhelp");
    assert_eq!((s.crew().hands[0].help, s.crew().hands[1].help), (Help::Easy, Help::Steady));
    // Back out of the part for what is being played is the first page of settings; out of that the pause page; and then on.
    s.press(0, button::B);
    assert_eq!((s.app.page(), s.app.told().iter().any(|t| t.lit && t.name == "in this game")), (Page::Paused, true));
    s.press(0, button::B);
    assert_eq!((s.app.page(), s.app.told().iter().any(|t| t.name == "resume")), (Page::Paused, true));
    s.press(0, button::B);
    assert_eq!(s.app.page(), Page::Flying);
    // And this is a way out for the second.
    s.press(1, button::MENU);
    choose(&mut s, "leave");
    assert_eq!((s.app.page(), s.app.couch().people()), (Page::Flying, 1));
    assert!(s.crew().winched_by_computer());
}

#[test]
fn four_take_turns() {
    let mut s = Sofa::new((0..4).map(|i| Person::new(20 + i, Device::Pad, Skill::Careful)).collect());
    let seats = |s: &Sofa| (s.crew().pilot, s.crew().winch);
    assert_eq!(seats(&s), (Some(0), Some(1)));
    let mut had = vec![seats(&s)];
    for _ in 0..2 {
        s.until(Step::Done);
        s.pictures(90);
        s.press(3, button::A);
        had.push(seats(&s));
    }
    assert_eq!(had, [(Some(0), Some(1)), (Some(1), Some(2)), (Some(2), Some(3))]);
}

#[test]
fn a_second_person_joins_somebody_who_flies_alone() {
    let mut app = App::new(Box::new(Field), b"begun yes", false);
    app.fly_free();
    let mut s = Sofa { app, time: 5.0, people: vec![Person::new(11, Device::Pad, Skill::Asleep), Person::new(12, Device::Pad, Skill::Asleep)] };
    let use_first = |s: &mut Sofa| s.press(0, button::L3);
    use_first(&mut s);
    s.press(1, button::A);
    assert_eq!((s.app.couch().people(), s.app.page()), (2, Page::Flying));
    assert!(s.app.pair().is_none(), "joining changes nothing yet");
    s.press(1, button::A);
    // He is in a jet, and so that is what they do: a jet each, and nothing to wait for.
    let pair = s.app.pair().unwrap();
    assert_eq!((pair.lead, pair.wing, s.app.panes(), s.app.wants().is_some()), (Some(0), Some(1), 2, false));
}

#[test]
fn a_rescue_for_one_becomes_one_for_two() {
    let mut app = App::new(Box::new(Field), b"begun yes", false);
    app.fly_free();
    let mut s = Sofa { app, time: 5.0, people: vec![Person::new(11, Device::Pad, Skill::Asleep), Person::new(12, Device::Pad, Skill::Asleep)] };
    s.pictures(5);
    s.app.fly_to(Go::Rescue, &DeviceInput::default());
    s.app.wants();
    s.app.arrives(Craft::Heron, true);
    s.pictures(200);
    let at = s.app.frame().player.pos;
    s.press(1, button::X);
    assert_eq!(s.crew().role(1), Some(Role::Winch));
    assert!((s.app.frame().player.pos - at).length() < 5.0, "it goes on from where it was");
}

#[test]
fn the_same_presses_give_the_same_flight() {
    let fly = || {
        let mut s = two((Device::Pad, Skill::Rough), (Device::Pad, Skill::Careful));
        s.until(Step::Up);
        let f = &s.app.helicopter().unwrap().flight;
        [f.helo.pos, f.helo.vel, f.winch.hook].map(|v| [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()])
    };
    assert_eq!(fly(), fly());
}

/// Each seat has two to four things to try, by what is in the hands, and they are ticked by flying the hoist.
#[test]
fn each_seat_has_a_few_things_to_try() {
    for (a, b) in [(Device::Pad, Device::Pad), (Device::Remote, Device::Pad), (Device::Pad, Device::Remote), (Device::Keyboard, Device::Pad)] {
        let mut s = two((a, Skill::Careful), (b, Skill::Careful));
        s.pictures(3);
        let many = |s: &Sofa, i: usize| s.app.tries_together(i).map_or(0, |p| p.marks().len());
        assert!((2..=4).contains(&many(&s, 0)) && (3..=4).contains(&many(&s, 1)), "{a:?} {b:?}");
        s.pictures(60 * 60);
        let left = [0, 1].map(|i| s.app.tries_together(i).map(|p| (p.now(), p.marks().to_vec())));
        println!("{a:?} {b:?}: {left:?}");
        for marks in left.iter().flatten() {
            assert!(marks.1.iter().filter(|d| !**d).count() <= 1, "all but what this one never needed: {marks:?}");
        }
    }
}

fn solo(first: Device, flight: Option<Go>) -> Sofa {
    let mut app = App::new(Box::new(Field), b"begun yes", false);
    app.set_far(true);
    app.fly_free();
    let mut s = Sofa { app, time: 5.0, people: vec![Person::new(11, first, Skill::Asleep)] };
    s.press(0, button::L3);
    if let Some(go) = flight {
        s.app.fly_to(go, &DeviceInput::default());
        s.app.wants();
        s.app.arrives(Craft::Heron, true);
        s.pictures(200);
        if go != Go::Rescue { s.press(0, button::L3); }
    }
    s
}

#[test]
fn invitation_matches_the_second_controller_and_the_seats() {
    for (first, second, choose, jets, hoist) in [
        (Device::Remote, Device::Pad, button::A, "PLAYER 2 IS IN. Ⓐ: FLY IN FORMATION", "PLAYER 2 IS IN. Ⓐ: WORK THE HOIST"),
        (Device::Pad, Device::Remote, button::CLICK, "PLAYER 2 IS IN. CLICK TO FLY IN FORMATION", "PLAYER 2 IS IN. CLICK TO WORK THE HOIST"),
    ] {
        for flight in [None, Some(Go::Hover), Some(Go::Rescue)] {
            let mut s = solo(first, flight);
            let at = s.app.frame().player.pos;
            s.people.push(Person::new(12, second, Skill::Asleep));
            s.press(1, choose);
            assert!(s.app.pair().is_none());
            if matches!(flight, Some(Go::Rescue)) {
                assert!((s.app.frame().player.pos - at).length() < 5.0);
                assert_eq!(s.crew().role(1), Some(Role::Winch));
                continue;
            }
            assert!(s.app.helicopter().is_none_or(|h| h.crew.is_none()));
            assert_eq!(s.app.note(), Some(if flight.is_some() { hoist } else { jets }));
            s.press(1, choose);
            if flight.is_some() {
                assert_eq!(s.crew().role(1), Some(Role::Winch));
            } else {
                let pair = s.app.pair().unwrap();
                assert_eq!((pair.lead, pair.wing), (Some(0), Some(1)));
            }
        }
    }
}

#[test]
fn invitation_belongs_only_to_player_two() {
    let mut s = solo(Device::Pad, None);
    s.people.push(Person::new(12, Device::Remote, Skill::Asleep));
    s.press(1, button::CLICK);
    let offer = s.app.note().unwrap();
    s.people.push(Person::new(13, Device::Pad, Skill::Asleep));
    s.press(2, button::A);
    assert_eq!(s.app.note(), Some(offer));
    s.press(2, button::A);
    assert!(s.app.pair().is_none());
    s.people[1].connected = false;
    s.pictures(3);
    assert_ne!(s.app.note(), Some(offer));
}

#[test]
fn an_expired_invitation_cannot_change_the_flight() {
    let mut s = solo(Device::Pad, None);
    s.people.push(Person::new(12, Device::Remote, Skill::Asleep));
    s.press(1, button::CLICK);
    let offer = s.app.note().unwrap();
    s.pictures(60 * 10);
    assert_ne!(s.app.note(), Some(offer));
    s.press(1, button::CLICK);
    assert!(s.app.pair().is_none());
    assert_eq!(s.app.couch().place_of(11), Some(0));
}

#[test]
fn a_reserved_crew_seat_is_not_a_computer_volunteering_to_swap() {
    for absent in 0..2 {
        let mut s = two((Device::Pad, Skill::Asleep), (Device::Pad, Skill::Asleep));
        let other = 1 - absent;
        let roles = |s: &Sofa| [s.crew().role(0), s.crew().role(1)];
        let original = roles(&s);
        s.press(other, button::Y);
        assert!(s.crew().offer.is_some());
        s.people[absent].connected = false;
        s.pictures(3);
        assert!(s.crew().offer.is_none());
        s.press(other, button::Y);
        assert_eq!(roles(&s), original, "reserved seat {absent}");
        assert!(s.crew().offer.is_none());
        s.people[absent].connected = true;
        s.press(other, button::Y);
        assert_eq!(roles(&s), original, "rejoin {absent}");
        assert_eq!(s.crew().offer.map(|o| o.0), Some(other));
        s.press(absent, button::Y);
        assert_eq!(roles(&s), [original[1], original[0]]);
        assert!(s.crew().offer.is_none());
    }
}

#[test]
fn the_pause_menu_requests_the_same_crew_exchange_as_a_pad() {
    let mut s = two((Device::Pad, Skill::Asleep), (Device::Remote, Skill::Asleep));
    s.press(1, button::MENU);
    choose(&mut s, "seats");
    assert_eq!(s.crew().role(0), Some(Role::Pilot));
    assert_eq!(s.crew().offer.map(|o| o.0), Some(1));
    s.press(0, button::Y);
    assert_eq!(s.crew().role(0), Some(Role::Winch));
    assert!(s.crew().offer.is_none());
}
